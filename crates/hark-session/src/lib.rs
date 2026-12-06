//! Hark's dictation session host, shared by the desktop worker and the Android service.
//!
//! [`Pipeline`] is one session's audio path (chunking, engine, vocabulary, fillers, clean-up,
//! live captions). [`Core`] and [`Controller`] add the `hark-core` state machine, model
//! loading and idle unloading, behind the [`Backend`] port.

mod controller;
mod pipeline;
mod ports;

pub use controller::{Controller, Core, Input, Output, UiState};
pub use pipeline::{PARTIAL_EVERY, Pipeline, PipelineParams, Produced};
pub use ports::{Backend, Recognizer, Record, Settings, Tidied, Tidier};
