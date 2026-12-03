//! The small subcommands: models, devices, config and history.

use std::path::Path;

use anyhow::{Context, Result};
use clap::Subcommand;
use hark_config::Config;
use hark_models::{ModelStore, Status};
use hark_store::{Query, Store};
use time::macros::format_description;

use crate::common;

/// `hark-rs models` actions.
#[derive(Subcommand)]
pub enum ModelsAction {
    /// List models and whether they are installed.
    List,
    /// Download and verify a model.
    Download { id: String },
    /// Print where an installed model lives.
    Path { id: String },
}

/// `hark-rs config` actions.
#[derive(Subcommand)]
pub enum ConfigAction {
    /// Print the config path (the default).
    Path,
    /// Add new defaults to an existing config without touching user values.
    Migrate {
        /// Show the changes without writing them.
        #[arg(long)]
        dry_run: bool,
    },
}

/// `hark-rs history` actions.
#[derive(Subcommand)]
pub enum HistoryAction {
    /// Full-text search.
    Search { text: String },
}

/// Lists, downloads or locates models.
pub fn models(action: Option<ModelsAction>) -> Result<()> {
    let store = ModelStore::open_default();
    match action.unwrap_or(ModelsAction::List) {
        ModelsAction::List => {
            println!("models in {}", store.root().display());
            for m in store.models() {
                let status = match store.status(&m.id)? {
                    Status::Ready { .. } => "installed".to_owned(),
                    Status::Partial { bytes } => format!("partial ({:.0} MB)", common::mb(bytes)),
                    Status::Missing => "not installed".to_owned(),
                };
                println!(
                    "{:20} {:5?} {:8.0} MB  {status}  {}",
                    m.id,
                    m.kind,
                    common::mb(m.total_size()),
                    m.name
                );
            }
        }
        ModelsAction::Download { id } => {
            println!("{}", common::ensure_model(&store, &id)?.display())
        }
        ModelsAction::Path { id } => println!("{}", store.path(&id)?.display()),
    }
    Ok(())
}

/// Lists microphones.
pub fn devices() -> Result<()> {
    let devices = hark_audio::MicSource::list_devices().context("cannot list input devices")?;
    for d in &devices {
        println!(
            "{:>3}  {}{}",
            d.index,
            d.name,
            if d.is_default { "  [default]" } else { "" }
        );
    }
    if devices.is_empty() {
        println!("no input devices found");
    }
    Ok(())
}

/// Prints the config path or migrates the file.
pub fn config(explicit: Option<&Path>, action: Option<ConfigAction>) -> Result<()> {
    let path = common::config_file(explicit)?;
    match action.unwrap_or(ConfigAction::Path) {
        ConfigAction::Path => println!("{}", path.display()),
        ConfigAction::Migrate { dry_run } => {
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            let migration = hark_config::migrate(&text)?;
            if migration.changes.is_empty() {
                println!("{} is up to date", path.display());
                return Ok(());
            }
            for change in &migration.changes {
                println!("{change}");
            }
            if dry_run {
                println!("dry run: {} not changed", path.display());
            } else {
                std::fs::write(&path, migration.text)?;
                println!("updated {}", path.display());
            }
        }
    }
    Ok(())
}

/// Lists recent dictations or searches them (times are UTC).
pub fn history(cfg: &Config, limit: usize, action: Option<HistoryAction>) -> Result<()> {
    let store = Store::open_for(cfg).context("could not open the history database")?;
    let text = action.map(|HistoryAction::Search { text }| text);
    let page = store.list(&Query {
        text,
        limit,
        ..Query::default()
    })?;
    let fmt = format_description!("[year]-[month]-[day] [hour]:[minute]");
    for d in &page.items {
        let when = time::OffsetDateTime::from_unix_timestamp(d.started_at / 1000)
            .map_err(|e| anyhow::anyhow!("bad timestamp: {e}"))?
            .format(&fmt)?;
        let preview: String = d.text().chars().take(60).collect();
        println!(
            "{:>5}  {when}  {:7.1}s  {:15}  {preview}",
            d.id.0, d.duration_s, d.engine
        );
    }
    if page.items.is_empty() {
        println!("no dictations");
    }
    Ok(())
}
