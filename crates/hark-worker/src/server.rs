use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use hark_ipc::socket::Stream;
use hark_ipc::{Frame, Message, Role, WorkerErrorKind, read_frame, socket, write_message};
use hark_session::{Pipeline, PipelineParams, Produced, Recognizer, Tidier};

use crate::SessionParams;
use crate::models::{EngineRec, Failure, LlamaTidy, Models};

/// Errors that end [`serve`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The socket could not be opened.
    #[error("socket: {0}")]
    Io(#[from] io::Error),
    /// The handshake or a write failed.
    #[error("ipc: {0}")]
    Ipc(#[from] hark_ipc::Error),
}

/// Settings for [`serve`].
#[derive(Debug, Clone)]
pub struct ServeOptions {
    /// Exit after this long with no session.
    pub idle_exit: Duration,
}

impl Default for ServeOptions {
    fn default() -> Self {
        Self {
            idle_exit: Duration::from_secs(120),
        }
    }
}

enum Cmd {
    Start(SessionParams),
    Audio(Vec<f32>),
    End,
    Cancel,
    IdleExit(Duration),
    Shutdown,
    Closed,
}

/// Connects to the agent's socket and serves sessions until shutdown, the socket closing or the
/// idle timeout.
pub fn serve(socket_path: &Path, opts: &ServeOptions) -> Result<(), Error> {
    let stream = Arc::new(socket::connect_at(socket_path)?);
    let peer = hark_ipc::handshake(&mut &*stream, &mut &*stream, Role::Worker)?;
    tracing::info!(agent_pid = peer.pid, "connected");
    let (tx, rx) = mpsc::channel();
    let reader = Arc::clone(&stream);
    thread::Builder::new()
        .name("hark-worker-reader".into())
        .spawn(move || read_loop(&reader, &tx))?;
    let mut worker = Worker {
        send: stream,
        models: Models::default(),
        session: None,
        idle_exit: opts.idle_exit,
        idle_since: Instant::now(),
    };
    worker.run(&rx)
}

fn read_loop(stream: &Stream, tx: &Sender<Cmd>) {
    loop {
        let cmd = match read_frame(&mut &*stream) {
            Ok(Frame::Audio(samples)) => Cmd::Audio(samples),
            Ok(Frame::Control(msg)) => match msg {
                Message::StartSession {
                    session_id,
                    engine,
                    model_dir,
                    language,
                    vocabulary_words,
                    replacements,
                    cleanup,
                    remove_fillers,
                    threads,
                    vad,
                } => Cmd::Start(SessionParams {
                    session_id,
                    engine,
                    model_dir,
                    language,
                    vocabulary_words,
                    replacements,
                    cleanup,
                    remove_fillers,
                    threads,
                    vad,
                }),
                Message::SetIdleExit { secs } => Cmd::IdleExit(Duration::from_secs(secs)),
                Message::EndAudio => Cmd::End,
                Message::Cancel => Cmd::Cancel,
                Message::Shutdown => Cmd::Shutdown,
                other => {
                    tracing::warn!(?other, "ignoring unexpected message");
                    continue;
                }
            },
            Err(e) => {
                tracing::info!("reader stopped: {e}");
                Cmd::Closed
            }
        };
        let last = matches!(cmd, Cmd::Shutdown | Cmd::Closed);
        if tx.send(cmd).is_err() || last {
            return;
        }
    }
}

struct Session {
    id: u64,
    pipeline: Pipeline,
}

struct Worker {
    send: Arc<Stream>,
    models: Models,
    session: Option<Session>,
    idle_exit: Duration,
    idle_since: Instant,
}

fn emit(send: &Arc<Stream>, msg: &Message) -> Result<(), hark_ipc::Error> {
    write_message(&mut &**send, msg)
}

fn failure_message(f: Failure) -> Message {
    Message::WorkerError {
        kind: f.kind,
        message: f.message,
    }
}

fn message_of(p: Produced) -> Message {
    match p {
        Produced::Speech(active) => Message::Speech { active },
        Produced::Partial { text, stable_words } => Message::Partial { text, stable_words },
        Produced::Segment(seg) => Message::Segment(seg),
        Produced::Cleaned {
            index,
            clean,
            rejected,
            clean_ms,
        } => Message::Cleaned {
            index,
            clean,
            rejected,
            clean_ms,
        },
        Produced::CleanFailed(message) => Message::WorkerError {
            kind: WorkerErrorKind::Cleanup,
            message,
        },
        Produced::DecodeFailed(message) => Message::WorkerError {
            kind: WorkerErrorKind::Transcription,
            message,
        },
    }
}

type Call<'a> = &'a mut dyn FnMut(
    &mut Pipeline,
    &mut dyn Recognizer,
    Option<&mut dyn Tidier>,
    &mut dyn FnMut(Produced),
);

impl Worker {
    fn run(&mut self, rx: &Receiver<Cmd>) -> Result<(), Error> {
        loop {
            let wait = match &self.session {
                Some(s) => s.pipeline.partial_in(),
                None => Some(self.idle_exit.saturating_sub(self.idle_since.elapsed())),
            };
            let first = match wait {
                Some(d) => match rx.recv_timeout(d) {
                    Ok(cmd) => Some(cmd),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                },
                None => match rx.recv() {
                    Ok(cmd) => Some(cmd),
                    Err(_) => return Ok(()),
                },
            };
            if first.is_none() && self.session.is_none() {
                tracing::info!("idle timeout, exiting");
                return Ok(());
            }
            for cmd in first.into_iter().chain(rx.try_iter()) {
                if !self.handle(cmd)? {
                    return Ok(());
                }
            }
            self.with_pipeline(&mut |p, rec, _, out| p.partial(rec, out))?;
        }
    }

    /// Runs `call` on the current session's pipeline with the loaded engine and clean-up model,
    /// sending everything it produces to the agent.
    fn with_pipeline(&mut self, call: Call<'_>) -> Result<(), Error> {
        let Some(mut session) = self.session.take() else {
            return Ok(());
        };
        let (engine, cleaner) = self.models.parts();
        let mut failed = None;
        if let Some(engine) = engine {
            let mut rec = EngineRec(engine);
            let mut tidy = cleaner.map(LlamaTidy);
            let send = &self.send;
            call(
                &mut session.pipeline,
                &mut rec,
                tidy.as_mut().map(|t| t as &mut dyn Tidier),
                &mut |p| {
                    if failed.is_none()
                        && let Err(e) = emit(send, &message_of(p))
                    {
                        failed = Some(e);
                    }
                },
            );
        }
        self.session = Some(session);
        failed.map_or(Ok(()), |e| Err(e.into()))
    }

    fn handle(&mut self, cmd: Cmd) -> Result<bool, Error> {
        match cmd {
            Cmd::Start(params) => self.start(params)?,
            Cmd::Audio(samples) => {
                if self.session.is_none() {
                    tracing::debug!("audio without a session dropped");
                    return Ok(true);
                }
                self.with_pipeline(&mut |p, rec, tidy, out| p.push(&samples, rec, tidy, out))?;
            }
            Cmd::End => {
                if self.session.is_some() {
                    self.with_pipeline(&mut |p, rec, tidy, out| p.finish(rec, tidy, out))?;
                    if let Some(session) = self.session.take() {
                        emit(&self.send, &Message::SessionDone)?;
                        tracing::info!(session = session.id, "session done");
                    }
                    self.idle_since = Instant::now();
                }
            }
            Cmd::Cancel => {
                if self.session.take().is_some() {
                    tracing::info!("session cancelled");
                }
                self.idle_since = Instant::now();
            }
            Cmd::IdleExit(d) => {
                self.idle_exit = d;
                tracing::info!(secs = d.as_secs(), "idle timeout changed");
            }
            Cmd::Shutdown | Cmd::Closed => return Ok(false),
        }
        Ok(true)
    }

    fn start(&mut self, params: SessionParams) -> Result<(), Error> {
        self.session = None;
        let mut cleanup_error = None;
        let load_ms = match self.models.prepare(&params, &mut cleanup_error) {
            Ok(ms) => ms,
            Err(f) => {
                tracing::warn!("{}", f.message);
                emit(&self.send, &failure_message(f))?;
                self.idle_since = Instant::now();
                return Ok(());
            }
        };
        if let Some(f) = cleanup_error {
            tracing::warn!("{}", f.message);
            emit(&self.send, &failure_message(f))?;
        }
        self.session = Some(Session {
            id: params.session_id,
            pipeline: Pipeline::new(PipelineParams {
                engine: &params.engine,
                replacements: &params.replacements,
                vad: &params.vad,
                fillers: params
                    .remove_fillers
                    .then_some(hark_core::fillers::remove_fillers as fn(&str) -> String),
            }),
        });
        tracing::info!(session = params.session_id, load_ms, "session ready");
        emit(&self.send, &Message::Ready { load_ms })?;
        Ok(())
    }
}
