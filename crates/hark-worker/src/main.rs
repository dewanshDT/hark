//! `hark-worker --socket <path> [--idle-exit-secs N]`: the speech worker process.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use hark_worker::ServeOptions;

fn parse_args() -> Result<(PathBuf, ServeOptions)> {
    let mut socket = None;
    let mut opts = ServeOptions::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => {
                socket = Some(PathBuf::from(args.next().context("--socket needs a path")?))
            }
            "--idle-exit-secs" => {
                let secs: u64 = args
                    .next()
                    .context("--idle-exit-secs needs a number")?
                    .parse()
                    .context("--idle-exit-secs must be a whole number of seconds")?;
                opts.idle_exit = Duration::from_secs(secs);
            }
            other => bail!(
                "unknown argument `{other}` (usage: hark-worker --socket PATH [--idle-exit-secs N])"
            ),
        }
    }
    Ok((socket.context("--socket is required")?, opts))
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing::Level::INFO)
        .init();
    let result = parse_args().and_then(|(socket, opts)| Ok(hark_worker::serve(&socket, &opts)?));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("hark-worker: {err:#}");
            ExitCode::FAILURE
        }
    }
}
