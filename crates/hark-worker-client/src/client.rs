use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hark_core::Segment;
use hark_ipc::socket::Stream;
use hark_ipc::{
    Frame, Message, Role, WorkerErrorKind, read_frame, socket, write_audio, write_message,
};

use crate::SessionParams;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Errors from starting or driving a worker.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// Spawning the process or the socket failed.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// The protocol failed (handshake mismatch, closed stream, bad frame).
    #[error("ipc: {0}")]
    Ipc(#[from] hark_ipc::Error),
    /// The worker did not connect in time.
    #[error("worker did not connect within {0:?}")]
    ConnectTimeout(Duration),
    /// The worker exited before connecting.
    #[error("worker exited before connecting ({0})")]
    ExitedEarly(ExitStatus),
    /// The peer is not a worker.
    #[error("peer announced role {0:?}, expected a worker")]
    WrongRole(Role),
    /// The worker has exited; start a new one.
    #[error("worker is not running")]
    NotRunning,
}

/// What the worker reports back.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkerEvent {
    /// Models are loaded; the session is running.
    Ready {
        /// Time spent loading (0 when the models were already loaded).
        load_ms: u64,
    },
    /// Live caption text.
    Partial {
        /// The full text so far.
        text: String,
        /// How many leading words will not change.
        stable_words: usize,
    },
    /// The voice detector started or stopped hearing speech.
    Speech {
        /// True while speech is in progress.
        active: bool,
    },
    /// A finished chunk.
    Segment(Segment),
    /// Clean-up result for segment `index`.
    Cleaned {
        /// Index of the segment, in the order the worker sent them.
        index: usize,
        /// Accepted rewrite.
        clean: Option<String>,
        /// Rewrite that failed the guard.
        rejected: Option<String>,
        /// Clean-up time.
        clean_ms: u64,
    },
    /// Everything for the session has been sent.
    SessionDone,
    /// Something failed in the worker.
    Error {
        /// What failed.
        kind: WorkerErrorKind,
        /// Detail.
        message: String,
    },
    /// The connection to the worker ended (the process exited). Always the last event.
    Exited,
}

/// The agent's handle on a running worker process.
///
/// Dropping it asks the worker to shut down and kills it if it does not.
pub struct WorkerClient {
    stream: Arc<Stream>,
    writer: Mutex<()>,
    events: Receiver<WorkerEvent>,
    child: Mutex<Child>,
    alive: Arc<AtomicBool>,
    socket_path: PathBuf,
}

impl WorkerClient {
    /// Listens on a fresh socket in `socket_dir`, starts `worker_exe` with it, accepts its
    /// connection and does the handshake.
    pub fn spawn(
        worker_exe: &Path,
        socket_dir: &Path,
        idle_exit_secs: u64,
    ) -> Result<Self, ClientError> {
        let (tx, events) = mpsc::channel();
        let mut client = Self::spawn_with(worker_exe, socket_dir, idle_exit_secs, move |event| {
            tx.send(event).is_ok()
        })?;
        client.events = events;
        Ok(client)
    }

    /// Like [`WorkerClient::spawn`], but every event goes to `sink` on the reader thread instead
    /// of [`WorkerClient::events`]. The sink returns false to stop reading.
    pub fn spawn_with(
        worker_exe: &Path,
        socket_dir: &Path,
        idle_exit_secs: u64,
        sink: impl FnMut(WorkerEvent) -> bool + Send + 'static,
    ) -> Result<Self, ClientError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let socket_path = socket_dir.join(format!("worker-{}-{nanos}.sock", std::process::id()));
        let listener = socket::listen_at(&socket_path)?;
        let mut command = Command::new(worker_exe);
        command
            .arg("--socket")
            .arg(&socket_path)
            .arg("--idle-exit-secs")
            .arg(idle_exit_secs.to_string())
            .stdin(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let mut child = command.spawn()?;
        let mut exited = None;
        let accepted = socket::accept_within(&listener, CONNECT_TIMEOUT, || {
            exited = child.try_wait().ok().flatten();
            exited.is_some()
        });
        let stream = match accepted {
            Ok(Some(stream)) => stream,
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&socket_path);
                return Err(
                    exited.map_or(ClientError::ConnectTimeout(CONNECT_TIMEOUT), |s| {
                        ClientError::ExitedEarly(s)
                    }),
                );
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.into());
            }
        };
        let _ = std::fs::remove_file(&socket_path);
        let stream = Arc::new(stream);
        let peer = match hark_ipc::handshake(&mut &*stream, &mut &*stream, Role::Agent) {
            Ok(peer) => peer,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.into());
            }
        };
        if peer.role != Role::Worker {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ClientError::WrongRole(peer.role));
        }
        let alive = Arc::new(AtomicBool::new(true));
        let flag = Arc::clone(&alive);
        let reader = Arc::clone(&stream);
        thread::Builder::new()
            .name("hark-worker-client".into())
            .spawn(move || read_loop(&reader, sink, &flag))?;
        Ok(Self {
            stream,
            writer: Mutex::new(()),
            events: mpsc::channel().1,
            child: Mutex::new(child),
            alive,
            socket_path,
        })
    }

    /// The stream of worker events. The last one is [`WorkerEvent::Exited`].
    pub fn events(&self) -> &Receiver<WorkerEvent> {
        &self.events
    }

    /// Whether the worker is still connected. When false, spawn a new one.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    /// The worker's process id.
    pub fn pid(&self) -> u32 {
        self.child.lock().map_or(0, |c| c.id())
    }

    /// Waits up to `timeout` for the process to exit.
    pub fn wait_exit(&self, timeout: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Ok(mut child) = self.child.lock()
                && let Ok(Some(status)) = child.try_wait()
            {
                return Some(status);
            }
            if Instant::now() >= deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Begins a session. Audio may be sent right away; it is buffered until the worker is ready.
    pub fn start_session(&self, params: SessionParams) -> Result<(), ClientError> {
        self.write(&params.into_message())
    }

    /// Sends 16 kHz mono samples.
    pub fn send_audio(&self, samples: &[f32]) -> Result<(), ClientError> {
        if !self.is_alive() {
            return Err(ClientError::NotRunning);
        }
        let _guard = self.writer.lock().map_err(|_| ClientError::NotRunning)?;
        write_audio(&mut &*self.stream, samples)?;
        Ok(())
    }

    /// Says no more audio is coming; the worker finishes and sends `SessionDone`.
    pub fn end_audio(&self) -> Result<(), ClientError> {
        self.write(&Message::EndAudio)
    }

    /// Drops the current session; the worker replies with nothing.
    pub fn cancel(&self) -> Result<(), ClientError> {
        self.write(&Message::Cancel)
    }

    /// Changes how long the worker may idle before it exits. Counted from its last activity.
    pub fn set_idle_exit(&self, secs: u64) -> Result<(), ClientError> {
        self.write(&Message::SetIdleExit { secs })
    }

    /// Asks the worker to exit.
    pub fn shutdown(&self) -> Result<(), ClientError> {
        self.write(&Message::Shutdown)
    }

    fn write(&self, msg: &Message) -> Result<(), ClientError> {
        if !self.is_alive() {
            return Err(ClientError::NotRunning);
        }
        let _guard = self.writer.lock().map_err(|_| ClientError::NotRunning)?;
        write_message(&mut &*self.stream, msg)?;
        Ok(())
    }
}

impl Drop for WorkerClient {
    fn drop(&mut self) {
        let _ = self.shutdown();
        if self.wait_exit(Duration::from_secs(2)).is_none()
            && let Ok(mut child) = self.child.lock()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

fn read_loop(stream: &Stream, mut sink: impl FnMut(WorkerEvent) -> bool, alive: &AtomicBool) {
    loop {
        let event = match read_frame(&mut &*stream) {
            Ok(Frame::Control(msg)) => match msg {
                Message::Ready { load_ms } => WorkerEvent::Ready { load_ms },
                Message::Partial { text, stable_words } => {
                    WorkerEvent::Partial { text, stable_words }
                }
                Message::Speech { active } => WorkerEvent::Speech { active },
                Message::Segment(seg) => WorkerEvent::Segment(seg),
                Message::Cleaned {
                    index,
                    clean,
                    rejected,
                    clean_ms,
                } => WorkerEvent::Cleaned {
                    index,
                    clean,
                    rejected,
                    clean_ms,
                },
                Message::SessionDone => WorkerEvent::SessionDone,
                Message::WorkerError { kind, message } => WorkerEvent::Error { kind, message },
                _ => continue,
            },
            Ok(Frame::Audio(_)) => continue,
            Err(_) => {
                alive.store(false, Ordering::SeqCst);
                sink(WorkerEvent::Exited);
                return;
            }
        };
        if !sink(event) {
            return;
        }
    }
}
