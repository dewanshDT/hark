//! `hark-rs bench`: engines over a set of WAVs, one child process per engine so that peak
//! memory is per engine.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use hark_audio::{FileSource, Pace, SAMPLE_RATE};
use hark_models::ModelStore;
use serde::{Deserialize, Serialize};

use crate::common;
use crate::wer::{is_char_language, normalize, normalize_lang, word_errors};

#[derive(Serialize, Deserialize)]
struct Item {
    path: PathBuf,
    text: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Outcome {
    engine: String,
    items: usize,
    load_s: f64,
    audio_s: f64,
    proc_s: f64,
    rtf: f64,
    wer: Option<f64>,
    peak_rss_mb: f64,
}

#[derive(Deserialize)]
struct Row {
    path: PathBuf,
    text: Option<String>,
}

/// WAV files, directories of WAVs (a sibling `.txt` is the reference) or a JSON list of
/// `{"path", "text"}` rows resolved next to the JSON file.
fn load_items(inputs: &[PathBuf]) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    for p in inputs {
        if p.extension().is_some_and(|e| e == "json") {
            let rows: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(p)?)
                .with_context(|| format!("bad references file {}", p.display()))?;
            let base = p.parent().unwrap_or(Path::new("."));
            for row in rows {
                let path = if row.path.is_absolute() {
                    row.path
                } else {
                    base.join(row.path.file_name().unwrap_or_default())
                };
                items.push(Item {
                    path,
                    text: row.text,
                });
            }
        } else if p.is_dir() {
            let mut wavs: Vec<PathBuf> = std::fs::read_dir(p)?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|f| f.extension().is_some_and(|e| e == "wav"))
                .collect();
            wavs.sort();
            items.extend(load_items(&wavs)?);
        } else {
            let text = std::fs::read_to_string(p.with_extension("txt")).ok();
            items.push(Item {
                path: p.clone(),
                text,
            });
        }
    }
    Ok(items)
}

/// Runs every engine in its own process and prints the results table.
pub fn run(
    engines: &[String],
    inputs: &[PathBuf],
    threads: u32,
    language: Option<&str>,
    out: Option<&Path>,
) -> Result<()> {
    let items = load_items(inputs)?;
    if items.is_empty() {
        bail!("no WAV files found");
    }
    let items_file = std::env::temp_dir().join(format!("hark-bench-{}.json", std::process::id()));
    std::fs::write(&items_file, serde_json::to_vec(&items)?)?;
    let exe = std::env::current_exe()?;

    println!(
        "{} files; each engine runs in its own process (first run downloads the model)\n",
        items.len()
    );
    println!(
        "{:16} {:>7} {:>8} {:>7} {:>6} {:>6} {:>6} {:>8}",
        "engine", "load s", "audio s", "proc s", "RTF", "x RT", "WER", "peak MB"
    );
    let mut results = Vec::new();
    for name in engines {
        let output = Command::new(&exe)
            .args(["bench-child", name])
            .arg(&items_file)
            .arg(threads.to_string())
            .arg(language.unwrap_or_default())
            .stderr(Stdio::inherit())
            .output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let line = stdout.lines().rev().find(|l| l.starts_with('{'));
        let Some(r) = line
            .filter(|_| output.status.success())
            .and_then(|l| serde_json::from_str::<Outcome>(l).ok())
        else {
            println!("{name:16} FAILED: {}", output.status);
            continue;
        };
        let wer = r
            .wer
            .map_or("n/a".to_owned(), |w| format!("{:5.1}%", w * 100.0));
        println!(
            "{:16} {:7.2} {:8.1} {:7.1} {:6.3} {:6.1} {:>6} {:8.0}",
            r.engine,
            r.load_s,
            r.audio_s,
            r.proc_s,
            r.rtf,
            1.0 / r.rtf,
            wer,
            r.peak_rss_mb
        );
        results.push(r);
    }
    let _ = std::fs::remove_file(&items_file);
    if let Some(out) = out {
        std::fs::write(out, serde_json::to_string_pretty(&results)?)?;
    }
    Ok(())
}

/// Child process: load one engine, transcribe every item, print one JSON result line.
pub fn child(engine_id: &str, items_file: &Path, threads: u32, language: &str) -> Result<()> {
    let items: Vec<Item> = serde_json::from_slice(&std::fs::read(items_file)?)?;
    let dir = common::ensure_model(&ModelStore::open_default(), engine_id)?;
    let load = Instant::now();
    let mut engine = hark_engines::load_with_language(
        engine_id,
        &dir,
        common::resolve_threads(threads),
        &[],
        Some(language),
    )
    .with_context(|| format!("could not load engine `{engine_id}`"))?;
    let load_s = load.elapsed().as_secs_f64();
    let read = |path: &Path| -> Result<Vec<f32>> {
        let source = FileSource::open(path, Pace::Fast)
            .with_context(|| format!("cannot read {}", path.display()))?;
        Ok(source.samples().to_vec())
    };
    engine.transcribe(&read(&items[0].path)?)?;

    let (mut audio_s, mut proc_s) = (0.0, 0.0);
    let (mut errors, mut words) = (0usize, 0usize);
    for item in &items {
        let audio = read(&item.path)?;
        let t = Instant::now();
        let hyp = engine.transcribe(&audio)?;
        proc_s += t.elapsed().as_secs_f64();
        audio_s += audio.len() as f64 / f64::from(SAMPLE_RATE);
        if let Some(text) = item.text.as_deref().filter(|t| !t.is_empty()) {
            let (reference, hypothesis) = if language.is_empty() || language == "en" {
                (normalize(text), normalize(&hyp))
            } else {
                let by_char = is_char_language(language);
                (normalize_lang(text, by_char), normalize_lang(&hyp, by_char))
            };
            errors += word_errors(&reference, &hypothesis);
            words += reference.len();
        }
    }
    let result = Outcome {
        engine: engine_id.to_owned(),
        items: items.len(),
        load_s,
        audio_s,
        proc_s,
        rtf: proc_s / audio_s,
        wer: (words > 0).then(|| errors as f64 / words as f64),
        peak_rss_mb: common::peak_rss_mb(),
    };
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}
