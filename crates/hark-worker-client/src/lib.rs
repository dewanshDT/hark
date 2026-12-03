//! Starts and drives a `hark-worker` process over `hark-ipc`.
//!
//! This is the agent's half of the worker conversation, split from `hark-worker` so the agent
//! can use it without linking the speech engines or the clean-up model. See `hark-worker` for
//! the conversation itself.

mod client;
mod params;

pub use client::{ClientError, WorkerClient, WorkerEvent};
pub use params::SessionParams;
