//! `hark-rs transcribe`: a WAV through VAD, engine, vocabulary replacement and the history store.

use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use hark_audio::{FRAME_DURATION, FileSource, Pace};
use hark_config::Config;
use hark_core::Segment;
use hark_core::vad::{Chunk, Segmenter};
use hark_engines::{ENGINE_IDS, SpeechEngine};
use hark_store::{NewDictation, Store, now_ms};

use crate::common;

struct Job {
    chunk: Chunk,
    queued: Instant,
}

struct Outcome {
    segments: Vec<Segment>,
    proc_s: f64,
    speech_s: f64,
    last_latency_s: f64,
}

/// Transcribes `wav`, printing each segment as it is ready and a summary at the end.
pub fn run(
    cfg: &Config,
    wav: &Path,
    engine: Option<String>,
    realtime: bool,
    store: bool,
) -> Result<()> {
    let engine_id = engine.unwrap_or_else(|| cfg.engine.name.clone());
    if !ENGINE_IDS.contains(&engine_id.as_str()) {
        bail!(
            "unknown engine `{engine_id}` (one of: {})",
            ENGINE_IDS.join(", ")
        );
    }
    let engine = common::load_engine(
        &engine_id,
        common::resolve_threads(cfg.engine.threads),
        &cfg.vocabulary.words,
        &cfg.engine.language,
    )?;
    let pace = if realtime { Pace::Realtime } else { Pace::Fast };
    let source =
        FileSource::open(wav, pace).with_context(|| format!("cannot read {}", wav.display()))?;
    let keep_samples = (store && cfg.storage.keep_audio).then(|| source.samples().to_vec());

    let (tx, rx) = mpsc::channel::<Job>();
    let worker = {
        let replacer = cfg.replacer();
        let id = engine_id.clone();
        thread::spawn(move || transcriber(engine, &id, &replacer, &rx))
    };

    let started_at = now_ms();
    let t0 = Instant::now();
    let mut segmenter = Segmenter::new(&cfg.vad);
    let mut frames = 0u32;
    let send = |chunk: Chunk| {
        let _ = tx.send(Job {
            chunk,
            queued: Instant::now(),
        });
    };
    for frame in source {
        frames += 1;
        segmenter.push(&frame).into_iter().for_each(&send);
    }
    segmenter.flush().into_iter().for_each(&send);
    drop(tx);
    let out = worker
        .join()
        .map_err(|_| anyhow::anyhow!("transcriber thread panicked"))?;
    let wall = t0.elapsed().as_secs_f64();

    let audio_s = (FRAME_DURATION * frames).as_secs_f64();
    let rtf = if out.speech_s > 0.0 {
        out.proc_s / out.speech_s
    } else {
        0.0
    };
    eprintln!(
        "\nengine {engine_id}  audio {audio_s:.1}s  speech {:.1}s  chunks {}  engine time {:.1}s  \
         RTF {rtf:.3} ({:.1}x realtime)  wall {wall:.1}s  last latency {:.2}s  rss {:.0} MB",
        out.speech_s,
        out.segments.len(),
        out.proc_s,
        if rtf > 0.0 { 1.0 / rtf } else { 0.0 },
        out.last_latency_s,
        common::rss_mb(),
    );

    if store {
        let db = Store::open_for(cfg).context("could not open the history database")?;
        let id = db.begin_dictation(&NewDictation {
            started_at,
            app: None,
            engine: engine_id,
        })?;
        for seg in &out.segments {
            db.add_segment(id, seg)?;
        }
        if let Some(samples) = keep_samples {
            db.save_audio(id, &samples)?;
        }
        db.finish_dictation(id, now_ms(), audio_s, false)?;
        eprintln!("saved: dictation {} in {}", id.0, db.root().display());
    }
    Ok(())
}

fn transcriber(
    mut engine: Box<dyn SpeechEngine>,
    engine_id: &str,
    replacer: &hark_core::vocab::Replacer,
    jobs: &mpsc::Receiver<Job>,
) -> Outcome {
    let mut out = Outcome {
        segments: Vec::new(),
        proc_s: 0.0,
        speech_s: 0.0,
        last_latency_s: 0.0,
    };
    for Job { chunk, queued } in jobs {
        let t = Instant::now();
        let raw = match engine.transcribe(&chunk.samples) {
            Ok(raw) => raw,
            Err(e) => {
                eprintln!("error: transcribe failed: {e}");
                continue;
            }
        };
        let proc_s = t.elapsed().as_secs_f64();
        let text = replacer.apply(&raw);
        let mut seg = Segment::new(chunk.start, chunk.end, raw, engine_id).with_replaced(text);
        seg.proc_s = proc_s;
        seg.latency_s = queued.elapsed().as_secs_f64();
        println!(
            "[{:7.2}-{:7.2}] (engine {:.2}s, latency {:.2}s) {}",
            seg.start, seg.end, seg.proc_s, seg.latency_s, seg.text
        );
        out.proc_s += proc_s;
        out.speech_s += chunk.duration();
        out.last_latency_s = seg.latency_s;
        out.segments.push(seg);
    }
    out
}
