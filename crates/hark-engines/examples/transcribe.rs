//! `cargo run -p hark-engines --example transcribe -- <engine-id> <wav>`
//!
//! Downloads the model through hark-models if missing, then prints text, load time and RTF.

use std::time::Instant;

use hark_audio::{FileSource, Pace};
use hark_models::{CancelToken, ModelStore, Status};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(engine_id), Some(wav)) = (args.next(), args.next()) else {
        eprintln!(
            "usage: transcribe <engine-id> <wav> [threads] [hotword...]\nengines: {:?}",
            hark_engines::ENGINE_IDS
        );
        std::process::exit(2);
    };
    let threads: usize = args.next().map_or(Ok(4), |t| t.parse())?;
    let hotwords: Vec<String> = args.map(|w| w.to_string()).collect();

    let store = ModelStore::open_default();
    if !matches!(store.status(&engine_id)?, Status::Ready { .. }) {
        eprintln!("downloading {engine_id}...");
        let mut last = 0;
        store.download(
            &engine_id,
            |p| {
                let pct = p.downloaded * 100 / p.total.max(1);
                if pct != last {
                    last = pct;
                    eprint!("\r{pct}%");
                }
            },
            &CancelToken::new(),
        )?;
        eprintln!();
    }
    let dir = store.path(&engine_id)?;

    let audio = FileSource::open(&wav, Pace::Fast)?;
    let seconds = audio.duration().as_secs_f64();

    let t = Instant::now();
    let mut engine = hark_engines::load(&engine_id, &dir, threads, &hotwords)?;
    let load = t.elapsed();

    let t = Instant::now();
    let text = engine.transcribe(audio.samples())?;
    let run = t.elapsed();

    println!("{text}");
    println!(
        "engine={} load_ms={:.0} audio_s={seconds:.2} decode_ms={:.0} rtf={:.3} hotwords={}",
        engine.id(),
        load.as_secs_f64() * 1e3,
        run.as_secs_f64() * 1e3,
        run.as_secs_f64() / seconds,
        engine.supports_hotwords()
    );
    Ok(())
}
