//! Hark's speech worker.
//!
//! The worker is a short-lived process the agent starts on demand. It runs the speech engine
//! and the clean-up model for dictation sessions and exits when idle, which is how the memory
//! returns to the OS. [`serve`] is the worker side; [`WorkerClient`] is what the agent uses to
//! start a worker and drive it over `hark-ipc`.
//!
//! The conversation for one session is: the agent sends [`hark_ipc::Message::StartSession`],
//! then audio frames; the worker answers `Ready` once its models are loaded (audio that arrives
//! earlier is buffered), streams `Partial` captions while speech is ongoing and, per finished
//! chunk, `Segment` and (with clean-up) `Cleaned`; after `EndAudio` it sends `SessionDone`.
//! `Cancel` drops the session without any reply.

mod client;
mod models;
mod params;
mod server;

pub use client::{ClientError, WorkerClient, WorkerEvent};
pub use params::SessionParams;
pub use server::{Error, ServeOptions, serve};
