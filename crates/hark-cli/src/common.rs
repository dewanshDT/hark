//! Helpers shared by the subcommands: config, engine loading and memory figures.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use hark_config::Config;
use hark_engines::SpeechEngine;
use hark_models::{CancelToken, ModelStore};

/// Resolves the config path (`--config`, `HARK_CONFIG`, then the platform default).
pub fn config_file(explicit: Option<&Path>) -> Result<PathBuf> {
    match explicit {
        Some(path) => Ok(path.to_owned()),
        None => Ok(hark_config::config_path()?),
    }
}

/// Loads the config, creating the default file on first run.
pub fn load_config(explicit: Option<&Path>) -> Result<Config> {
    let path = config_file(explicit)?;
    Ok(Config::load_or_create(&path)?)
}

/// Turns the config's "0 means automatic" into a thread count.
pub fn resolve_threads(requested: u32) -> usize {
    if requested > 0 {
        return requested as usize;
    }
    std::thread::available_parallelism().map_or(4, |n| n.get().min(4))
}

/// Downloads the model for `id` when it is missing (with a progress line) and returns its path.
pub fn ensure_model(store: &ModelStore, id: &str) -> Result<PathBuf> {
    let mut last = 0;
    let path = store
        .download(
            id,
            |p| {
                let pct = p.downloaded * 100 / p.total.max(1);
                if pct != last {
                    last = pct;
                    eprint!(
                        "\rdownloading {id}: {:.1}/{:.1} MB ({pct}%)",
                        mb(p.downloaded),
                        mb(p.total)
                    );
                    let _ = std::io::stderr().flush();
                }
            },
            &CancelToken::new(),
        )
        .with_context(|| format!("could not install model `{id}`"))?;
    if last > 0 {
        eprintln!();
    }
    Ok(path)
}

/// Loads an engine, downloading its model first if needed.
pub fn load_engine(
    id: &str,
    threads: usize,
    hotwords: &[String],
    language: &str,
) -> Result<Box<dyn SpeechEngine>> {
    let dir = ensure_model(&ModelStore::open_default(), id)?;
    hark_engines::load_with_language(id, &dir, threads, hotwords, Some(language))
        .with_context(|| format!("could not load engine `{id}`"))
}

/// Bytes as mebibytes.
pub fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// Resident set size in MB.
pub fn rss_mb() -> f64 {
    #[cfg(target_os = "linux")]
    if let Some(mb) = proc_kb("/proc/self/status", "VmRSS:") {
        return mb;
    }
    peak_rss_mb()
}

/// Peak resident set size in MB.
pub fn peak_rss_mb() -> f64 {
    #[cfg(target_os = "linux")]
    if let Some(mb) = proc_kb("/proc/self/status", "VmHWM:") {
        return mb;
    }
    rusage_peak_mb()
}

#[cfg(target_os = "linux")]
fn proc_kb(file: &str, key: &str) -> Option<f64> {
    let text = std::fs::read_to_string(file).ok()?;
    let kb: f64 = text
        .lines()
        .find_map(|l| l.strip_prefix(key))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    Some(kb / 1024.0)
}

#[cfg(unix)]
fn rusage_peak_mb() -> f64 {
    // SAFETY: getrusage fills the zeroed struct we hand it.
    let max = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut usage);
        usage.ru_maxrss as f64
    };
    if cfg!(target_os = "macos") {
        max / (1024.0 * 1024.0)
    } else {
        max / 1024.0
    }
}

#[cfg(not(unix))]
fn rusage_peak_mb() -> f64 {
    0.0
}
