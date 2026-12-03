//! Local LLM cleanup of dictated segments.
//!
//! A [`CleanupBackend`] runs a chat model; [`Cleaner`] adds the rolling context, the prompt from
//! [`hark_core::cleanup`] and its output guards. [`LlamaBackend`] runs a GGUF model in-process
//! through llama.cpp. [`bench`](bench::bench) reproduces the reference benchmark.
//!
//! This crate does no network I/O; models are fetched by `hark-models`.

mod backend;
pub mod bench;
mod cleaner;
mod llama;
pub mod wer;

pub use backend::{CleanupBackend, Error, Locality, Result};
pub use cleaner::{CleanOutcome, Cleaned, Cleaner};
pub use hark_core::cleanup::ChatMessage;
pub use llama::LlamaBackend;
