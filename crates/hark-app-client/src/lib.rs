//! Hark Settings' side of the agent connection.
//!
//! [`AgentClient`] keeps one connection to the agent's socket on a background thread. It
//! reconnects with a growing delay when the agent goes away and comes back, and after every
//! (re)connect it subscribes again, so the callback given to [`AgentClient::subscribe`] sees a
//! fresh [`Status`] each time. Commands are fire-and-forget: their effect shows up as a
//! [`Status`] or [`AppEvent`].
//!
//! The callback runs on the connection's thread; keep it short and hand work to another thread.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use hark_ipc::socket::{self, Stream};
use hark_ipc::{Frame, Message, Role, read_frame, write_message};

pub use hark_core::session::{ErrorKind, StateKind};
pub use hark_ipc::{
    AppEvent, AppPage, MemoryInfo, PermissionKind, PermissionState, PermissionsInfo, RecordOutcome,
    SettingsPane, Status, TestAction, UpdateInfo, UpdateState,
};

/// What the agent connection reports to the subscriber.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    /// Connected to the agent (also after a reconnect). A [`ClientEvent::Status`] follows.
    Connected,
    /// The connection was lost; the client keeps trying.
    Disconnected,
    /// The agent's status, on connect and whenever a field changes.
    Status(Status),
    /// A live event.
    Event(AppEvent),
    /// Where the update check, download and install stand.
    Update(UpdateInfo),
    /// The agent asks the app to show a page.
    Navigate(AppPage),
    /// The history changed; lists should refresh.
    HistoryChanged,
    /// An agent is running but speaks another protocol version than this app, usually after an
    /// update. Sent once per pair of versions; the client keeps retrying.
    VersionMismatch {
        /// This app's protocol version.
        app: u32,
        /// The agent's protocol version.
        agent: u32,
    },
    /// How a [`AgentClient::record_shortcut`] request ended.
    ShortcutRecorded(RecordOutcome),
}

/// Why a command could not be sent.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// There is no connection right now; the client is retrying.
    #[error("not connected to the Hark agent")]
    NotConnected,
    /// The write failed.
    #[error("connection failed: {0}")]
    Io(#[from] hark_ipc::Error),
}

type Callback = Box<dyn FnMut(ClientEvent) + Send>;

struct Shared {
    path: PathBuf,
    stream: Mutex<Option<Arc<Stream>>>,
    callback: Mutex<Option<Callback>>,
    stop: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

const FIRST_DELAY: Duration = Duration::from_millis(100);
const MAX_DELAY: Duration = Duration::from_secs(2);

/// A connection to the agent. Dropping it stops reconnecting; the background thread exits when
/// the current connection next closes.
pub struct AgentClient {
    shared: Arc<Shared>,
}

impl AgentClient {
    /// Connects to the agent's well-known socket. Returns at once: when the agent is not
    /// running the client keeps trying in the background.
    pub fn connect() -> io::Result<Self> {
        Ok(Self::connect_at(socket::socket_path(Role::Agent)?))
    }

    /// Like [`AgentClient::connect`], on an explicit socket path.
    pub fn connect_at(path: impl Into<PathBuf>) -> Self {
        let shared = Arc::new(Shared {
            path: path.into(),
            stream: Mutex::new(None),
            callback: Mutex::new(None),
            stop: AtomicBool::new(false),
        });
        let worker = Arc::clone(&shared);
        let spawned = thread::Builder::new()
            .name("hark-agent-client".into())
            .spawn(move || run(&worker));
        if let Err(e) = spawned {
            tracing::warn!("cannot start the agent connection: {e}");
        }
        Self { shared }
    }

    /// Sets the callback for agent messages, replacing any earlier one, and asks the agent for
    /// status and events (now if connected, and after every reconnect).
    pub fn subscribe(&self, callback: impl FnMut(ClientEvent) + Send + 'static) {
        *lock(&self.shared.callback) = Some(Box::new(callback));
        let _ = self.send(&Message::Subscribe);
    }

    /// Whether a connection is up right now.
    pub fn is_connected(&self) -> bool {
        lock(&self.shared.stream).is_some()
    }

    /// Asks for a [`ClientEvent::Status`].
    pub fn get_status(&self) -> Result<(), ClientError> {
        self.send(&Message::GetStatus)
    }

    /// Tells the agent `config.toml` changed, so it applies it now.
    pub fn reload_config(&self) -> Result<(), ClientError> {
        self.send(&Message::ReloadConfig)
    }

    /// Triggers a permission prompt from the agent.
    pub fn request_permission(&self, kind: PermissionKind) -> Result<(), ClientError> {
        self.send(&Message::RequestPermission { kind })
    }

    /// Opens a System Settings pane.
    pub fn open_system_settings(&self, pane: SettingsPane) -> Result<(), ClientError> {
        self.send(&Message::OpenSystemSettings { pane })
    }

    /// Starts or stops a dictation as if fn were pressed.
    pub fn test_dictation(&self, action: TestAction) -> Result<(), ClientError> {
        self.send(&Message::TestDictation { action })
    }

    /// Asks the agent to capture the next shortcut the user presses; the answer arrives as
    /// [`ClientEvent::ShortcutRecorded`].
    pub fn record_shortcut(&self) -> Result<(), ClientError> {
        self.send(&Message::RecordShortcut)
    }

    /// Stops a pending [`AgentClient::record_shortcut`].
    pub fn cancel_record_shortcut(&self) -> Result<(), ClientError> {
        self.send(&Message::CancelRecordShortcut)
    }

    /// Asks the agent to look for a newer release; progress arrives as [`ClientEvent::Update`].
    pub fn check_for_updates(&self) -> Result<(), ClientError> {
        self.send(&Message::CheckForUpdates)
    }

    /// Asks the agent to download the available update.
    pub fn download_update(&self) -> Result<(), ClientError> {
        self.send(&Message::DownloadUpdate)
    }

    /// Asks the agent to install the downloaded update; it quits and reopens.
    pub fn install_update(&self) -> Result<(), ClientError> {
        self.send(&Message::InstallUpdate)
    }

    /// Stops an update download.
    pub fn cancel_update(&self) -> Result<(), ClientError> {
        self.send(&Message::CancelUpdate)
    }

    /// Inserts `text` into the app that was in front before Hark Settings.
    pub fn insert_text(&self, text: impl Into<String>) -> Result<(), ClientError> {
        self.send(&Message::InsertText { text: text.into() })
    }

    fn send(&self, msg: &Message) -> Result<(), ClientError> {
        let stream = lock(&self.shared.stream)
            .clone()
            .ok_or(ClientError::NotConnected)?;
        write_message(&mut &*stream, msg)?;
        Ok(())
    }
}

impl Drop for AgentClient {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
    }
}

/// Whether an agent is listening on the well-known socket.
pub fn is_agent_running() -> bool {
    socket::socket_path(Role::Agent).is_ok_and(|p| is_agent_running_at(&p))
}

/// Whether an agent is listening on `path`.
pub fn is_agent_running_at(path: &Path) -> bool {
    socket::connect_at(path).is_ok()
}

fn emit(shared: &Shared, event: ClientEvent) {
    if let Some(cb) = lock(&shared.callback).as_mut() {
        cb(event);
    }
}

fn run(shared: &Shared) {
    let mut delay = FIRST_DELAY;
    let mut reported = None;
    while !shared.stop.load(Ordering::SeqCst) {
        match session(shared) {
            Ok(()) => {
                delay = FIRST_DELAY;
                reported = None;
            }
            Err(hark_ipc::Error::VersionMismatch { ours, theirs }) => {
                if reported != Some((ours, theirs)) {
                    reported = Some((ours, theirs));
                    tracing::warn!("agent speaks protocol {theirs}, this app {ours}");
                    emit(
                        shared,
                        ClientEvent::VersionMismatch {
                            app: ours,
                            agent: theirs,
                        },
                    );
                }
            }
            Err(e) => tracing::debug!("agent connection: {e}"),
        }
        let mut waited = Duration::ZERO;
        while waited < delay && !shared.stop.load(Ordering::SeqCst) {
            let step = Duration::from_millis(50).min(delay - waited);
            thread::sleep(step);
            waited += step;
        }
        delay = (delay * 2).min(MAX_DELAY);
    }
}

fn session(shared: &Shared) -> Result<(), hark_ipc::Error> {
    let stream = Arc::new(socket::connect_at(&shared.path)?);
    hark_ipc::handshake(&mut &*stream, &mut &*stream, Role::App)?;
    *lock(&shared.stream) = Some(Arc::clone(&stream));
    if lock(&shared.callback).is_some() {
        write_message(&mut &*stream, &Message::Subscribe)?;
    }
    emit(shared, ClientEvent::Connected);
    let result: Result<(), hark_ipc::Error> = loop {
        match read_frame(&mut &*stream) {
            Ok(Frame::Control(Message::Status(s))) => emit(shared, ClientEvent::Status(s)),
            Ok(Frame::Control(Message::Event(e))) => emit(shared, ClientEvent::Event(e)),
            Ok(Frame::Control(Message::UpdateStatus(u))) => emit(shared, ClientEvent::Update(u)),
            Ok(Frame::Control(Message::Navigate { page })) => {
                emit(shared, ClientEvent::Navigate(page));
            }
            Ok(Frame::Control(Message::ShortcutRecorded { outcome })) => {
                emit(shared, ClientEvent::ShortcutRecorded(outcome));
            }
            Ok(Frame::Control(Message::HistoryChanged)) => {
                emit(shared, ClientEvent::HistoryChanged);
            }
            Ok(_) => {}
            Err(e) => break Err(e),
        }
    };
    *lock(&shared.stream) = None;
    emit(shared, ClientEvent::Disconnected);
    let _ = result;
    Ok(())
}
