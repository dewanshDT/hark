//! `hark-agent`: Hark's always-on process (menu bar, fn key, mic, captions, text insertion).
//! `hark-agent --report` summarises the latency and memory budgets from the local log.

mod app;
mod app_server;
mod command;
mod config_watch;
mod controller;
mod history_sink;
mod host;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod icons;
mod launch;
mod level;
mod logging;
mod mem;
mod menu;
mod mic_port;
mod model_files;
mod overlay_sink;
mod ports;
mod report;
mod tray;
mod update_runner;
mod worker_port;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: hark-agent [--report [--log FILE]] [--register-login-item | --unregister-login-item] [--version]";

fn report(log: Option<PathBuf>) -> ExitCode {
    let files = match log {
        Some(path) => vec![path],
        None => logging::log_files(&logging::log_dir()),
    };
    if files.is_empty() {
        eprintln!("no log found in {}", logging::log_dir().display());
        return ExitCode::FAILURE;
    }
    let mut text = String::new();
    for file in &files {
        match std::fs::read_to_string(file) {
            Ok(t) => text.push_str(&t),
            Err(e) => eprintln!("cannot read {}: {e}", file.display()),
        }
    }
    let source = files
        .iter()
        .map(|f| f.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    print!("{}", report::render(&report::parse(&text), &source));
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--report") => {
            let log = match (args.next().as_deref(), args.next()) {
                (Some("--log"), Some(path)) => Some(PathBuf::from(path)),
                (None, _) => None,
                _ => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            };
            report(log)
        }
        Some(flag @ ("--register-login-item" | "--unregister-login-item")) => {
            match hark_platform::set_login_item(flag == "--register-login-item") {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("hark-agent: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--version") => {
            println!("hark-agent {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(_) => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        None => {
            if cfg!(not(any(target_os = "macos", windows))) {
                eprintln!(
                    "hark-agent is built for macOS and Windows: this build has no hotkey or tray"
                );
            }
            match app::run() {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("hark-agent: {e:#}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
