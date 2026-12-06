//! `hark-agent`: Hark's always-on process (menu bar, fn key, mic, captions, text insertion).
//! `hark-agent --report` summarises the latency and memory budgets from the local log.
#![cfg_attr(windows, windows_subsystem = "windows")]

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

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: hark-agent [--report [--log FILE]] [--register-login-item | --unregister-login-item] [--login] [--version]";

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
    let _ = write!(
        std::io::stdout(),
        "{}",
        report::render(&report::parse(&text), &source)
    );
    ExitCode::SUCCESS
}

/// A Windows GUI process has no console of its own; the flags that print borrow the parent's,
/// unless stdout is already redirected to a pipe or file.
#[cfg(windows)]
fn attach_parent_console() {
    use windows::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    // SAFETY: GetStdHandle only reads the process's standard handle table.
    if matches!(unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }, Ok(h) if !h.is_invalid() && !h.0.is_null())
    {
        return;
    }
    // SAFETY: attaching to the parent's console has no preconditions; failure just means no console.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    #[cfg(windows)]
    if std::env::args().nth(1).is_some_and(|a| a != "--login") {
        attach_parent_console();
    }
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
            let _ = writeln!(
                std::io::stdout(),
                "hark-agent {}",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::SUCCESS
        }
        Some("--login") if args.next().is_none() => run(true),
        Some(_) => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        None => run(false),
    }
}

fn run(login: bool) -> ExitCode {
    if cfg!(not(any(target_os = "macos", windows))) {
        eprintln!("hark-agent is built for macOS and Windows: this build has no hotkey or tray");
    }
    match app::run(login) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hark-agent: {e:#}");
            ExitCode::FAILURE
        }
    }
}
