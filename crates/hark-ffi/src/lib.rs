//! The Rust half of Hark Settings, exposed to Dart with flutter_rust_bridge.
//!
//! Thin wrappers over `hark-config`, `hark-store` and `hark-models`; the only thing that
//! talks to the network is a model download. No inference engine is linked: measuring speed
//! shells out to `hark-rs`.

#[cfg(any(target_os = "android", feature = "android-host"))]
pub mod android;
pub mod api;
mod frb_generated;
mod models_table;
pub mod paths;
