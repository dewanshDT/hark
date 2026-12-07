//! `hark-rs worker-demo`: drives a real `hark-worker` from a WAV over IPC, for eyeballing live
//! caption latency.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use hark_audio::{FRAME_DURATION, FileSource, Pace};
use hark_config::Config;
use hark_engines::ENGINE_IDS;
use hark_ipc::CleanupSpec;
use hark_models::ModelStore;
use hark_worker::{SessionParams, WorkerClient, WorkerEvent};

use crate::common;

pub fn run(
    cfg: &Config,
    wav: &Path,
    engine: Option<String>,
    cleanup: Option<String>,
    worker: Option<PathBuf>,
    fast: bool,
) -> Result<()> {
    let engine = engine.unwrap_or_else(|| cfg.engine.name.clone());
    if !ENGINE_IDS.contains(&engine.as_str()) {
        bail!(
            "unknown engine `{engine}` (one of: {})",
            ENGINE_IDS.join(", ")
        );
    }
    let store = ModelStore::open_default();
    let model_dir = common::ensure_model(&store, &engine)?;
    let cleanup = cleanup
        .map(|id| {
            Ok::<_, anyhow::Error>(CleanupSpec {
                model_path: common::ensure_model(&store, &id)?,
                threads: 0,
            })
        })
        .transpose()?;
    let worker = match worker {
        Some(path) => path,
        None => std::env::current_exe()?.with_file_name("hark-worker"),
    };
    let frames = FileSource::open(wav, Pace::Fast)
        .with_context(|| format!("cannot read {}", wav.display()))?;

    let sockets = std::env::temp_dir();
    let client = WorkerClient::spawn(&worker, &sockets, 30)
        .with_context(|| format!("could not start {}", worker.display()))?;
    let t0 = Instant::now();
    let stamp = move || t0.elapsed().as_secs_f64();
    client.start_session(SessionParams {
        session_id: 1,
        engine,
        model_dir,
        language: cfg.engine.language.clone(),
        vocabulary_words: cfg.vocabulary.words.clone(),
        replacements: cfg
            .vocabulary
            .replace
            .iter()
            .map(|(h, m)| (h.clone(), m.clone()))
            .collect(),
        cleanup,
        remove_fillers: cfg.cleanup.remove_fillers,
        threads: common::resolve_threads(cfg.engine.threads) as u32,
        vad: cfg.vad,
    })?;

    let print = |ev: WorkerEvent, t: f64| -> bool {
        match ev {
            WorkerEvent::Ready { load_ms } => println!("[{t:7.2}s] ready (load {load_ms} ms)"),
            WorkerEvent::Partial { text, stable_words } => {
                println!("[{t:7.2}s] partial ({stable_words} stable) {text}");
            }
            WorkerEvent::Speech { active } => println!("[{t:7.2}s] speech {active}"),
            WorkerEvent::Segment(s) => println!(
                "[{t:7.2}s] segment {:.2}-{:.2}s (engine {:.2}s, latency {:.2}s) {}",
                s.start, s.end, s.proc_s, s.latency_s, s.text
            ),
            WorkerEvent::Cleaned {
                index,
                clean,
                rejected,
                clean_ms,
            } => println!(
                "[{t:7.2}s] cleaned #{index} ({clean_ms} ms) {}",
                clean
                    .or(rejected.map(|r| format!("(rejected) {r}")))
                    .unwrap_or_default()
            ),
            WorkerEvent::SessionDone => {
                println!("[{t:7.2}s] done");
                return true;
            }
            WorkerEvent::Error { kind, message } => {
                println!("[{t:7.2}s] error {kind:?}: {message}")
            }
            WorkerEvent::Exited => {
                println!("[{t:7.2}s] worker exited");
                return true;
            }
        }
        false
    };

    let mut next_frame = Instant::now();
    for frame in frames {
        client.send_audio(&frame)?;
        while let Ok(ev) = client.events().try_recv() {
            print(ev, stamp());
        }
        if !fast {
            next_frame += FRAME_DURATION;
            std::thread::sleep(next_frame.saturating_duration_since(Instant::now()));
        }
    }
    println!("[{:7.2}s] end of audio", stamp());
    client.end_audio()?;
    loop {
        let ev = client
            .events()
            .recv_timeout(Duration::from_secs(120))
            .context("worker went quiet")?;
        if print(ev, stamp()) {
            break;
        }
    }
    println!(
        "worker pid {} stays up until idle; shutting down",
        client.pid()
    );
    Ok(())
}
