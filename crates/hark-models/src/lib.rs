//! Model manifest, on-disk cache and verified downloader.
//!
//! This is the only Hark crate that performs network I/O, and only inside
//! [`ModelStore::download`], which the user starts explicitly. Loading a model
//! ([`ModelStore::status`], [`ModelStore::path`]) never touches the network.
//!
//! # Network behaviour
//!
//! HTTPS via `ureq` with rustls. Proxy environment variables are **not**
//! consulted. Connect timeout 15 s, per-read timeout 30 s, no overall timeout
//! (the files are large). Redirects (GitHub releases, Hugging Face) are
//! followed. Interrupted downloads resume with HTTP `Range`.
//!
//! # Cache layout
//!
//! ```text
//! <root>/<id>/...        installed model (contains `.complete` when ready)
//! <root>/.partial/*.part in-flight downloads, keyed by sha256
//! ```

mod caps;
mod download;
mod error;
mod extract;
mod manifest;
mod store;

pub use caps::{
    Caps, Platform, Tier, fits_ram, is_experimental_language, primary_language, recommend,
};
pub use error::{Error, Result};
pub use manifest::{Archive, FileSpec, Kind, Manifest, Model};
pub use store::{CancelToken, ModelStore, Progress, Status, default_root};
