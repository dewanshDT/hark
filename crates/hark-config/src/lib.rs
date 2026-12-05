//! Hark's `config.toml`: typed loading with named validation errors, comment-preserving edits
//! and the `migrate` step that brings an older file up to date without touching user values.
//!
//! The file stays compatible with the Python reference (`[engine]`, `[audio]`, `[vad]`,
//! `[storage]`, `[vocabulary]`, `[cleanup]`) and adds the v1 sections (`[shortcut]`,
//! `[behaviour]`, `[captions]`, `[memory]`, `[history]`).

mod defaults;
mod edit;
mod error;
mod migrate;
mod model;
mod paths;
mod reader;

pub use defaults::{
    DEFAULT_CLEANUP_MODEL, DEFAULT_ENGINE, DEFAULT_REPLACE, DEFAULT_WORDS, FAST_CLEANUP_MODEL,
    default_toml,
};
pub use edit::{set_string_table, set_value};
pub use error::ConfigError;
pub use migrate::{Migration, migrate};
pub use model::{
    AppConfig, AudioConfig, Behaviour, CaptionAlign, CaptionCorner, CaptionPosition, Captions,
    CleanupBackend, CleanupConfig, Config, EngineConfig, History, MemoryConfig, MemoryLoad,
    ShortcutConfig, StorageConfig, UpdatesConfig, Vocabulary, parse_hex_color,
};
pub use paths::{config_path, data_dir, default_config_path, resolve_config_path};
