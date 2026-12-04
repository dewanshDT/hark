//! The agent's side of the Hark Settings connection: a listener thread that accepts any number
//! of app clients, each with its own reader and writer thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use hark_config::Config;
use hark_ipc::socket::{self, Listener, Stream};
use hark_ipc::{AppPage, Frame, Message, Role, read_frame, write_message};

use crate::ports::{AppBus, Input};

struct Client {
    out: Sender<Message>,
    subscribed: bool,
}

#[derive(Default)]
struct Clients {
    next: u64,
    map: HashMap<u64, Client>,
}

type Shared = Arc<Mutex<Clients>>;

fn lock(shared: &Shared) -> MutexGuard<'_, Clients> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// [`AppBus`] over the agent's local socket.
#[derive(Clone)]
pub struct SocketBus {
    shared: Shared,
}

impl SocketBus {
    /// Listens on the agent's well-known socket. Fails when another agent is already there.
    pub fn start(config_path: PathBuf, inputs: Sender<Input>) -> std::io::Result<Self> {
        let path = socket::socket_path(Role::Agent)?;
        if socket::connect_at(&path).is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "another Hark agent is already running",
            ));
        }
        Self::start_at(&path, config_path, inputs)
    }

    /// Like [`SocketBus::start`], on an explicit socket path.
    pub fn start_at(
        path: &Path,
        config_path: PathBuf,
        inputs: Sender<Input>,
    ) -> std::io::Result<Self> {
        let listener = socket::listen_at(path)?;
        let shared = Shared::default();
        let accept_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("hark-app-listener".into())
            .spawn(move || accept_loop(&listener, &accept_shared, &config_path, &inputs))?;
        Ok(Self { shared })
    }
}

fn accept_loop(listener: &Listener, shared: &Shared, config_path: &Path, inputs: &Sender<Input>) {
    loop {
        let stream = match socket::accept(listener) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("app socket accept failed: {e}");
                return;
            }
        };
        let id = {
            let mut c = lock(shared);
            c.next += 1;
            c.next
        };
        let shared = Arc::clone(shared);
        let inputs = inputs.clone();
        let config_path = config_path.to_owned();
        let spawned = thread::Builder::new()
            .name(format!("hark-app-{id}"))
            .spawn(move || serve(id, stream, &shared, &config_path, &inputs));
        if let Err(e) = spawned {
            tracing::warn!("cannot serve app client: {e}");
        }
    }
}

fn serve(id: u64, stream: Stream, shared: &Shared, config_path: &Path, inputs: &Sender<Input>) {
    let stream = Arc::new(stream);
    match hark_ipc::handshake(&mut &*stream, &mut &*stream, Role::Agent) {
        Ok(peer) if peer.role == Role::App => {}
        Ok(peer) => {
            tracing::warn!(?peer.role, "unexpected peer on the app socket");
            return;
        }
        Err(e) => {
            tracing::warn!("app handshake failed: {e}");
            return;
        }
    }
    let (out, rx) = mpsc::channel::<Message>();
    lock(shared).map.insert(
        id,
        Client {
            out,
            subscribed: false,
        },
    );
    let writer = Arc::clone(&stream);
    let writing = thread::Builder::new()
        .name(format!("hark-app-{id}-w"))
        .spawn(move || {
            for msg in rx {
                if write_message(&mut &*writer, &msg).is_err() {
                    return;
                }
            }
        });
    if writing.is_ok() {
        tracing::info!(client = id, "app connected");
        loop {
            match read_frame(&mut &*stream) {
                Ok(Frame::Control(Message::ReloadConfig)) => {
                    let result = std::fs::read_to_string(config_path)
                        .map_err(|e| e.to_string())
                        .and_then(|text| Config::parse(&text).map_err(|e| e.to_string()))
                        .map(Box::new);
                    if inputs.send(Input::Config(result)).is_err() {
                        break;
                    }
                }
                Ok(Frame::Control(msg)) => {
                    if inputs.send(Input::App { client: id, msg }).is_err() {
                        break;
                    }
                }
                Ok(Frame::Audio(_)) => {}
                Err(_) => break,
            }
        }
    }
    lock(shared).map.remove(&id);
    tracing::info!(client = id, "app disconnected");
}

impl AppBus for SocketBus {
    fn subscribe(&mut self, client: u64) {
        if let Some(c) = lock(&self.shared).map.get_mut(&client) {
            c.subscribed = true;
        }
    }

    fn send_to(&mut self, client: u64, msg: Message) {
        if let Some(c) = lock(&self.shared).map.get(&client) {
            let _ = c.out.send(msg);
        }
    }

    fn broadcast(&mut self, msg: Message) {
        let mut clients = lock(&self.shared);
        clients
            .map
            .retain(|_, c| !c.subscribed || c.out.send(msg.clone()).is_ok());
    }

    fn navigate(&mut self, page: AppPage) -> bool {
        let mut clients = lock(&self.shared);
        let mut delivered = false;
        clients.map.retain(|_, c| {
            let ok = c.out.send(Message::Navigate { page }).is_ok();
            delivered |= ok;
            ok
        });
        delivered
    }
}

/// An [`AppBus`] with no clients, for when the socket cannot be opened.
pub struct NullBus;

impl AppBus for NullBus {
    fn subscribe(&mut self, _: u64) {}
    fn send_to(&mut self, _: u64, _: Message) {}
    fn broadcast(&mut self, _: Message) {}
    fn navigate(&mut self, _: AppPage) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::time::Duration;

    use hark_app_client::{AgentClient, ClientEvent};

    use super::*;

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn real_client_subscribes_commands_and_navigates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent.sock");
        let (tx, rx) = mpsc::channel();
        let mut bus = SocketBus::start_at(&path, dir.path().join("config.toml"), tx).unwrap();

        let client = AgentClient::connect_at(&path);
        let (ev_tx, ev_rx) = mpsc::channel();
        client.subscribe(move |e| {
            let _ = ev_tx.send(e);
        });

        let Input::App { client: id, msg } = rx.recv_timeout(WAIT).unwrap() else {
            panic!("not an app input")
        };
        assert_eq!(msg, Message::Subscribe);
        bus.subscribe(id);
        assert!(bus.navigate(AppPage::Welcome));
        let page = loop {
            if let ClientEvent::Navigate(p) = ev_rx.recv_timeout(WAIT).unwrap() {
                break p;
            }
        };
        assert_eq!(page, AppPage::Welcome);

        client.insert_text("hi").unwrap();
        let Input::App { msg, .. } = rx.recv_timeout(WAIT).unwrap() else {
            panic!("not an app input")
        };
        assert_eq!(msg, Message::InsertText { text: "hi".into() });
    }

    #[test]
    fn reload_config_reads_the_file_without_the_controller() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent.sock");
        let cfg = dir.path().join("config.toml");
        std::fs::write(&cfg, "[memory]\nunload_after_s = 30\n").unwrap();
        let (tx, rx) = mpsc::channel();
        let _bus = SocketBus::start_at(&path, cfg, tx).unwrap();
        let client = AgentClient::connect_at(&path);
        while client.reload_config().is_err() {
            std::thread::sleep(Duration::from_millis(20));
        }
        match rx.recv_timeout(WAIT) {
            Ok(Input::Config(Ok(c))) => assert_eq!(c.memory.unload_after_s, 30),
            Ok(_) => panic!("unexpected input"),
            Err(RecvTimeoutError::Timeout) => panic!("no config input"),
            Err(e) => panic!("{e}"),
        }
    }
}
