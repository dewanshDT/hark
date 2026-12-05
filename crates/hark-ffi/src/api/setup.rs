use std::path::PathBuf;

use crate::paths::{self, Overrides};

/// Where to find things. Every field left empty falls back to the platform default
/// (`HARK_CONFIG`, `[storage] dir` and `HARK_MODELS_DIR` are honoured as usual).
pub struct FfiPaths {
    /// The `config.toml` to read and edit.
    pub config_path: Option<String>,
    /// The data directory holding `history.db` and measurements.
    pub data_dir: Option<String>,
    /// The model cache.
    pub models_dir: Option<String>,
    /// The `hark-rs` binary used to measure speed.
    pub hark_rs: Option<String>,
}

/// Sets the path overrides for this process. Call it before the first API call.
pub fn init_paths(paths: FfiPaths) {
    let p = |s: Option<String>| s.filter(|s| !s.is_empty()).map(PathBuf::from);
    paths::set_overrides(Overrides {
        config_path: p(paths.config_path),
        data_dir: p(paths.data_dir),
        models_dir: p(paths.models_dir),
        hark_rs: p(paths.hark_rs),
    });
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// The version of Hark this library was built from.
#[flutter_rust_bridge::frb(sync)]
pub fn hark_version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

/// Folders the About page can reveal.
pub struct FfiAboutPaths {
    /// Config, history and measurements.
    pub data_dir: String,
    /// The agent's and the updater's logs.
    pub log_dir: String,
}

/// Where Hark keeps its data and logs.
pub fn about_paths() -> anyhow::Result<FfiAboutPaths> {
    let log_dir = directories::BaseDirs::new().map_or_else(
        || PathBuf::from("."),
        |d| {
            if cfg!(target_os = "macos") {
                d.home_dir().join("Library/Logs/Hark")
            } else {
                d.data_local_dir().join("hark/logs")
            }
        },
    );
    Ok(FfiAboutPaths {
        data_dir: paths::data_dir()?.display().to_string(),
        log_dir: log_dir.display().to_string(),
    })
}

/// What the fn key does on its own in macOS.
pub enum FfiFnKey {
    /// "Do Nothing": fn is free for Hark.
    DoNothing,
    /// Something else (emoji picker, dictation, input source) or never set.
    Other,
    /// Not macOS.
    Unsupported,
}

fn fn_key_of(action: hark_platform::FnKeyAction) -> FfiFnKey {
    match action {
        hark_platform::FnKeyAction::DoNothing => FfiFnKey::DoNothing,
        _ => FfiFnKey::Other,
    }
}

/// Reads "Press fn key to" for the current user.
pub fn fn_key_state() -> FfiFnKey {
    hark_platform::fn_key_action().map_or(FfiFnKey::Unsupported, fn_key_of)
}

/// Sets "Press fn key to" to "Do Nothing", reads it back, and errors if it did not stick.
pub fn fn_key_set_do_nothing() -> anyhow::Result<FfiFnKey> {
    Ok(fn_key_of(hark_platform::set_fn_key_do_nothing()?))
}
