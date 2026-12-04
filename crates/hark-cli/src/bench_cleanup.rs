//! `hark-rs bench-cleanup`: the clean-up model comparison, one child process per model so peak
//! memory is per model.

use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use hark_cleanup::LlamaBackend;
use hark_cleanup::bench::{BenchResult, FIX, KEEP, bench, raw_fix_wer};
use hark_models::{Kind, ModelStore};

pub fn run(models: &[String], threads: u32, verbose: bool) -> Result<()> {
    let store = ModelStore::open_default();
    let models: Vec<String> = if models.is_empty() {
        store
            .models()
            .iter()
            .filter(|m| m.kind == Kind::Llm)
            .map(|m| m.id.clone())
            .collect()
    } else {
        models.to_vec()
    };
    println!(
        "{} segments to fix + {} already clean. WER is against the hand-cleaned text (case/punctuation ignored); \
         'fix' starts at {:.0}% with no cleanup.\n",
        FIX.len(),
        KEEP.len(),
        raw_fix_wer()
    );
    println!("{}", BenchResult::table_header());
    let exe = std::env::current_exe()?;
    for id in models {
        eprintln!("... {id}");
        let mut cmd = Command::new(&exe);
        cmd.args(["bench-cleanup-child", &id, &threads.to_string()]);
        if verbose {
            cmd.arg("--verbose");
        }
        let status = cmd.stderr(Stdio::inherit()).status()?;
        if !status.success() {
            eprintln!("  FAILED: {id} ({status})");
        }
    }
    Ok(())
}

pub fn child(id: &str, threads: u32, verbose: bool, json: bool) -> Result<()> {
    let store = ModelStore::open_default();
    let path = store
        .path(id)
        .with_context(|| format!("{id} is not installed: run `hark-rs models download {id}`"))?;
    let result = bench(|t| LlamaBackend::load(&path, t), threads as usize)?;
    if result.rows.is_empty() {
        bail!("no samples ran");
    }
    if verbose {
        for r in &result.rows {
            let mark = if r.exact {
                "="
            } else if !r.accepted {
                "x"
            } else {
                "~"
            };
            eprintln!(
                "  {mark} {:5.2}s  {:?}\n           -> {:?}",
                r.seconds, r.raw, r.out
            );
        }
    }
    if json {
        let s = result.summary();
        println!(
            "{}",
            serde_json::json!({"mean_s": s.mean_s, "keep_wer": s.keep_wer})
        );
    } else {
        println!("{}", result.table_row());
    }
    Ok(())
}
