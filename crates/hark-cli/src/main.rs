//! `hark-rs`: the command-line front end of Hark.
//!
//! Headless transcription, the engine benchmark, model management and history search.

mod bench;
mod bench_cleanup;
mod common;
mod dictate;
mod misc;
mod transcribe;
mod wer;
mod worker_demo;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use hark_engines::ENGINE_IDS;

#[derive(Parser)]
#[command(name = "hark-rs", version, about = "Local speech-to-text.")]
struct Cli {
    /// Config file (default: HARK_CONFIG or the platform config directory).
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a WAV through the full pipeline and print the segments as they arrive.
    Transcribe {
        wav: PathBuf,
        /// Engine id (default: the configured engine).
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(ENGINE_IDS))]
        engine: Option<String>,
        /// Feed the file at real-time pace, as a microphone would.
        #[arg(long)]
        realtime: bool,
        /// Do not write the dictation to the history database.
        #[arg(long)]
        no_store: bool,
    },
    /// Compare engines on a refs.json, a directory of wav+txt, or WAV files.
    Bench {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Comma-separated engine ids (default: all).
        #[arg(long, value_delimiter = ',')]
        engines: Option<Vec<String>>,
        /// CPU threads (default: the configured value; 0 is automatic).
        #[arg(long)]
        threads: Option<u32>,
        /// Also write the results to this file.
        #[arg(long, value_name = "FILE")]
        json: Option<PathBuf>,
    },
    #[command(hide = true)]
    BenchChild {
        engine: String,
        items: PathBuf,
        threads: u32,
    },
    /// List, download or locate speech models.
    Models {
        #[command(subcommand)]
        action: Option<misc::ModelsAction>,
    },
    /// List input devices.
    Devices,
    /// Show the config path or bring the config file up to date.
    Config {
        #[command(subcommand)]
        action: Option<misc::ConfigAction>,
    },
    /// List or search saved dictations.
    History {
        /// Maximum number of dictations to show.
        #[arg(long, global = true, default_value_t = 20)]
        limit: usize,
        #[command(subcommand)]
        action: Option<misc::HistoryAction>,
    },
    /// Compare clean-up language models (speed, memory, accuracy on dictation samples).
    BenchCleanup {
        /// Model ids (default: every clean-up model in the manifest).
        models: Vec<String>,
        /// Threads (0 = automatic).
        #[arg(long, default_value_t = 0)]
        threads: u32,
        /// Print every model output.
        #[arg(short, long)]
        verbose: bool,
    },
    /// Dev: stream a WAV to a `hark-worker` over IPC and print partials with timestamps.
    #[command(hide = true)]
    WorkerDemo {
        wav: PathBuf,
        /// Engine id (default: the configured engine).
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(ENGINE_IDS))]
        engine: Option<String>,
        /// Also run this clean-up model (an id from the model manifest).
        #[arg(long)]
        cleanup: Option<String>,
        /// The worker binary (default: `hark-worker` next to this executable).
        #[arg(long)]
        worker: Option<PathBuf>,
        /// Send audio as fast as possible instead of at real-time pace.
        #[arg(long)]
        fast: bool,
    },
    /// Drive the running agent's dictation from a compositor key binding (Wayland has no global
    /// key grab): `press` on key down, `release` on key up, or `toggle` on a single bind.
    Dictate {
        #[arg(value_enum)]
        action: dictate::Action,
    },
    #[command(hide = true)]
    BenchCleanupChild {
        model: String,
        threads: u32,
        #[arg(long)]
        verbose: bool,
        /// Print `{"mean_s", "keep_wer"}` instead of the table row.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            if err.chain().any(|e| e.is::<hark_config::ConfigError>()) {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<()> {
    let config = cli.config;
    match cli.command {
        Command::Transcribe {
            wav,
            engine,
            realtime,
            no_store,
        } => transcribe::run(
            &common::load_config(config.as_deref())?,
            &wav,
            engine,
            realtime,
            !no_store,
        ),
        Command::Bench {
            inputs,
            engines,
            threads,
            json,
        } => {
            let cfg = common::load_config(config.as_deref())?;
            let engines =
                engines.unwrap_or_else(|| ENGINE_IDS.iter().map(|s| (*s).to_owned()).collect());
            bench::run(
                &engines,
                &inputs,
                threads.unwrap_or(cfg.engine.threads),
                json.as_deref(),
            )
        }
        Command::BenchChild {
            engine,
            items,
            threads,
        } => bench::child(&engine, &items, threads),
        Command::Models { action } => misc::models(action),
        Command::Devices => misc::devices(),
        Command::Dictate { action } => dictate::run(action),
        Command::Config { action } => misc::config(config.as_deref(), action),
        Command::History { limit, action } => {
            misc::history(&common::load_config(config.as_deref())?, limit, action)
        }
        Command::BenchCleanup {
            models,
            threads,
            verbose,
        } => bench_cleanup::run(&models, threads, verbose),
        Command::WorkerDemo {
            wav,
            engine,
            cleanup,
            worker,
            fast,
        } => worker_demo::run(
            &common::load_config(config.as_deref())?,
            &wav,
            engine,
            cleanup,
            worker,
            fast,
        ),
        Command::BenchCleanupChild {
            model,
            threads,
            verbose,
            json,
        } => bench_cleanup::child(&model, threads, verbose, json),
    }
}
