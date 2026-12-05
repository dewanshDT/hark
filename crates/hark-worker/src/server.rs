use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use hark_core::Segment;
use hark_core::vad::{Chunk, Segmenter};
use hark_core::vocab::Replacer;
use hark_ipc::socket::Stream;
use hark_ipc::{Frame, Message, Role, WorkerErrorKind, read_frame, socket, write_message};

use crate::SessionParams;
use crate::models::{Failure, Models};

/// How often the open chunk is re-decoded for a live partial caption.
const PARTIAL_EVERY: Duration = Duration::from_millis(250);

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
    engine_id: String,
    replacer: Replacer,
    remove_fillers: bool,
    segmenter: Segmenter,
    closed: Vec<String>,
    segments_sent: usize,
    last_partial: String,
    last_partial_at: Option<Instant>,
    last_open_samples: usize,
    speaking: bool,
}

impl Session {
    fn normalise(&self, raw: &str) -> String {
        let text = self.replacer.apply(raw);
        if self.remove_fillers {
            hark_core::fillers::remove_fillers(&text)
        } else {
            text
        }
    }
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

impl Worker {
    fn run(&mut self, rx: &Receiver<Cmd>) -> Result<(), Error> {
        loop {
            let wait = match &self.session {
                Some(s) if s.segmenter.in_speech() => {
                    let since = s.last_partial_at.map_or(PARTIAL_EVERY, |t| t.elapsed());
                    Some(PARTIAL_EVERY.saturating_sub(since))
                }
                Some(_) => None,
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
            self.maybe_partial()?;
        }
    }

    fn handle(&mut self, cmd: Cmd) -> Result<bool, Error> {
        match cmd {
            Cmd::Start(params) => self.start(params)?,
            Cmd::Audio(samples) => {
                let Some(mut session) = self.session.take() else {
                    tracing::debug!("audio without a session dropped");
                    return Ok(true);
                };
                let result = self.audio(&mut session, &samples);
                self.session = Some(session);
                result?;
            }
            Cmd::End => {
                if let Some(mut session) = self.session.take() {
                    let flushed = session.segmenter.flush();
                    if let Some(chunk) = flushed {
                        self.process_chunk(&mut session, chunk, Instant::now())?;
                    }
                    emit(&self.send, &Message::SessionDone)?;
                    tracing::info!(session = session.id, "session done");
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
            engine_id: params.engine,
            replacer: Replacer::new(
                params
                    .replacements
                    .iter()
                    .map(|(h, m)| (h.as_str(), m.as_str())),
            ),
            remove_fillers: params.remove_fillers,
            segmenter: Segmenter::new(&params.vad),
            closed: Vec::new(),
            segments_sent: 0,
            last_partial: String::new(),
            last_partial_at: None,
            last_open_samples: 0,
            speaking: false,
        });
        tracing::info!(session = params.session_id, load_ms, "session ready");
        emit(&self.send, &Message::Ready { load_ms })?;
        Ok(())
    }

    fn audio(&mut self, session: &mut Session, samples: &[f32]) -> Result<(), Error> {
        let queued = Instant::now();
        let chunks = session.segmenter.push(samples);
        let now = session.segmenter.in_speech();
        if !chunks.is_empty() && !now && !session.speaking {
            emit(&self.send, &Message::Speech { active: true })?;
            session.speaking = true;
        }
        if now != session.speaking {
            session.speaking = now;
            emit(&self.send, &Message::Speech { active: now })?;
        }
        for chunk in chunks {
            self.process_chunk(session, chunk, queued)?;
        }
        Ok(())
    }

    fn process_chunk(
        &mut self,
        s: &mut Session,
        chunk: Chunk,
        queued: Instant,
    ) -> Result<(), Error> {
        s.last_open_samples = 0;
        let (engine, cleaner) = self.models.parts();
        let Some(engine) = engine else {
            return Ok(());
        };
        let started = Instant::now();
        let raw = match engine.transcribe(&chunk.samples) {
            Ok(raw) => raw,
            Err(e) => {
                let msg = Message::WorkerError {
                    kind: WorkerErrorKind::Transcription,
                    message: e.to_string(),
                };
                emit(&self.send, &msg)?;
                return Ok(());
            }
        };
        let proc_s = started.elapsed().as_secs_f64();
        let text = s.normalise(&raw);
        if text.trim().is_empty() {
            return Ok(());
        }
        let mut seg = Segment::new(chunk.start, chunk.end, raw, &s.engine_id).with_replaced(text);
        seg.proc_s = proc_s;
        seg.latency_s = queued.elapsed().as_secs_f64();
        let index = s.segments_sent;
        s.segments_sent += 1;
        s.closed.push(seg.text.clone());
        let to_clean = seg.text.clone();
        emit(&self.send, &Message::Segment(seg))?;

        if let Some(cleaner) = cleaner {
            let msg = match cleaner.clean(&to_clean) {
                Ok(done) => {
                    let (clean, rejected) = match done.outcome {
                        hark_cleanup::CleanOutcome::Accepted(t) => (Some(t), None),
                        hark_cleanup::CleanOutcome::Rejected(t) => (None, Some(t)),
                    };
                    Message::Cleaned {
                        index,
                        clean,
                        rejected,
                        clean_ms: done.elapsed_ms,
                    }
                }
                Err(e) => Message::WorkerError {
                    kind: WorkerErrorKind::Cleanup,
                    message: e.to_string(),
                },
            };
            emit(&self.send, &msg)?;
        }
        Ok(())
    }

    fn maybe_partial(&mut self) -> Result<(), Error> {
        let Some(mut session) = self.session.take() else {
            return Ok(());
        };
        let result = self.partial(&mut session);
        self.session = Some(session);
        result
    }

    fn partial(&mut self, s: &mut Session) -> Result<(), Error> {
        if s.last_partial_at
            .is_some_and(|t| t.elapsed() < PARTIAL_EVERY)
        {
            return Ok(());
        }
        let Some(open) = s.segmenter.open_chunk() else {
            return Ok(());
        };
        s.last_partial_at = Some(Instant::now());
        if open.samples.len() <= s.last_open_samples {
            return Ok(());
        }
        let Some(engine) = self.models.parts().0 else {
            return Ok(());
        };
        let raw = match engine.transcribe(&open.samples) {
            Ok(raw) => raw,
            Err(e) => {
                tracing::debug!("partial decode failed: {e}");
                return Ok(());
            }
        };
        s.last_open_samples = open.samples.len();
        s.last_partial_at = Some(Instant::now());
        let open_text = s.normalise(&raw);
        let stable_words = s.closed.iter().map(|t| t.split_whitespace().count()).sum();
        let text = s
            .closed
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(open_text.trim()))
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if text.is_empty() || text == s.last_partial {
            return Ok(());
        }
        s.last_partial.clone_from(&text);
        emit(&self.send, &Message::Partial { text, stable_words })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(replacements: &[(&str, &str)], remove_fillers: bool) -> Session {
        Session {
            id: 1,
            engine_id: "e".into(),
            replacer: Replacer::new(replacements.iter().copied()),
            remove_fillers,
            segmenter: Segmenter::new(&Default::default()),
            closed: Vec::new(),
            segments_sent: 0,
            last_partial: String::new(),
            last_partial_at: None,
            last_open_samples: 0,
            speaking: false,
        }
    }

    #[test]
    fn fillers_go_after_replacements() {
        let s = session(&[("divange", "Dewansh")], true);
        assert_eq!(
            s.normalise("Uh, tell divange I'll be, um, late"),
            "Tell Dewansh I'll be late"
        );
    }

    #[test]
    fn fillers_stay_when_switched_off() {
        let s = session(&[], false);
        assert_eq!(s.normalise("Uh, hello"), "Uh, hello");
    }
}
