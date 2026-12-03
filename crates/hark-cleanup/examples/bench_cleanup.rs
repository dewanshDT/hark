//! `cargo run --release -p hark-cleanup --example bench_cleanup -- [model-id...]`
//!
//! Benchmarks installed cleanup models (default: all LLMs in the manifest). Each model runs in
//! a child process so peak memory is per model.

use std::process::{Command, Stdio};

use hark_cleanup::LlamaBackend;
use hark_cleanup::bench::{BenchResult, FIX, KEEP, bench, raw_fix_wer};
use hark_models::{Kind, ModelStore};

const CHILD: &str = "--child";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let store = ModelStore::open_default();
    if args.first().map(String::as_str) == Some(CHILD) {
        return child(&store, &args[1]);
    }
    if args.is_empty() {
        args = store
            .models()
            .iter()
            .filter(|m| m.kind == Kind::Llm)
            .map(|m| m.id.clone())
            .collect();
    }
    println!(
        "{} segments to fix + {} already clean. WER is against the hand-cleaned text (case/punctuation ignored); \
         'fix' starts at {:.0}% with no cleanup.\n",
        FIX.len(),
        KEEP.len(),
        raw_fix_wer()
    );
    println!("{}", BenchResult::table_header());
    let exe = std::env::current_exe()?;
    for id in args {
        eprintln!("... {id}");
        let status = Command::new(&exe)
            .args([CHILD, &id])
            .stderr(Stdio::inherit())
            .status()?;
        if !status.success() {
            eprintln!("  failed: {id}");
        }
    }
    Ok(())
}

fn child(store: &ModelStore, id: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = store.path(id)?;
    let result = bench(|threads| LlamaBackend::load(&path, threads), 0)?;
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
    println!("{}", result.table_row());
    Ok(())
}
