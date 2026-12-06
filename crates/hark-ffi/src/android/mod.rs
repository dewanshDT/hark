//! The Android dictation host: the one place a speech model is loaded in the app process.
//!
//! The Kotlin service drives it through JNI ([`jni_api`]); frb functions that need the engine
//! go through [`host`] too, so there is never a second model in memory.

mod backend;
pub mod host;
mod jni_api;
