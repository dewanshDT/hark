//! Drives the real `hark-worker` binary over a temp socket. Tests skip with a message when the
//! models are not installed (set `HARK_MODELS_DIR`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hark_audio::{FileSource, Pace};
use hark_core::vad::{Segmenter, VadConfig};
use hark_core::vocab::Replacer;
use hark_ipc::CleanupSpec;
use hark_models::ModelStore;
use hark_worker::{ClientError, SessionParams, WorkerClient, WorkerEvent};

const ENGINE: &str = "moonshine-tiny";
const FRAME: usize = 480;
const WAIT: Duration = Duration::from_secs(60);

fn worker_exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_hark-worker"))
}

fn jfk() -> Option<Vec<f32>> {
    let wav = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/jfk.wav");
    let Ok(source) = FileSource::open(&wav, Pace::Fast) else {
        eprintln!("skipping: {} is missing", wav.display());
        return None;
    };
    let mut samples = source.samples().to_vec();
    samples.resize(samples.len().div_ceil(FRAME) * FRAME, 0.0);
    Some(samples)
}

fn model(id: &str) -> Option<PathBuf> {
    let path = ModelStore::open_default().path(id).ok();
    if path.is_none() {
        eprintln!("skipping: model {id} is not installed (set HARK_MODELS_DIR)");
    }
    path
}

fn params(id: u64, dir: &Path) -> SessionParams {
    SessionParams {
        session_id: id,
        engine: ENGINE.into(),
        model_dir: dir.to_path_buf(),
        language: "en".into(),
        vocabulary_words: Vec::new(),
        replacements: Vec::new(),
        cleanup: None,
        remove_fillers: true,
        threads: 2,
        vad: VadConfig::default(),
    }
}

fn spawn(idle: u64) -> (WorkerClient, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let client = WorkerClient::spawn(&worker_exe(), dir.path(), idle).unwrap();
    (client, dir)
}

fn next(client: &WorkerClient) -> WorkerEvent {
    client.events().recv_timeout(WAIT).expect("worker event")
}

fn wait_ready(client: &WorkerClient) -> u64 {
    loop {
        if let WorkerEvent::Ready { load_ms } = next(client) {
            return load_ms;
        }
    }
}

/// Streams `samples` in 30 ms frames (sleeping `pace` between frames) and returns every event
/// up to `SessionDone`, plus how many partials arrived before `end_audio` was sent.
fn run(client: &WorkerClient, samples: &[f32], pace: Duration) -> (Vec<WorkerEvent>, usize) {
    let mut events = Vec::new();
    let mut live_partials = 0;
    for frame in samples.chunks(FRAME) {
        client.send_audio(frame).unwrap();
        while let Ok(ev) = client.events().try_recv() {
            live_partials += usize::from(matches!(ev, WorkerEvent::Partial { .. }));
            events.push(ev);
        }
        if !pace.is_zero() {
            std::thread::sleep(pace);
        }
    }
    client.end_audio().unwrap();
    loop {
        let ev = next(client);
        let done = ev == WorkerEvent::SessionDone;
        events.push(ev);
        if done {
            return (events, live_partials);
        }
    }
}

fn final_text(events: &[WorkerEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            WorkerEvent::Segment(s) => Some(s.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What `hark-rs transcribe` produces: VAD chunks, engine, replacements, joined.
fn in_process(dir: &Path, samples: &[f32], replacer: &Replacer) -> String {
    let mut engine = hark_engines::load(ENGINE, dir, 2, &[]).unwrap();
    let mut seg = Segmenter::new(&VadConfig::default());
    let mut chunks = Vec::new();
    for frame in samples.chunks(FRAME) {
        chunks.extend(seg.push(frame));
    }
    chunks.extend(seg.flush());
    chunks
        .iter()
        .map(|c| replacer.apply(&engine.transcribe(&c.samples).unwrap()))
        .filter(|t| !t.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn final_text_matches_the_cli_pipeline_and_partials_stream() {
    let Some(dir) = model(ENGINE) else { return };
    let Some(samples) = jfk() else { return };
    let mut p = params(1, &dir);
    p.replacements = vec![("ask not".into(), "Ask not".into())];
    let want = in_process(&dir, &samples, &Replacer::new([("ask not", "Ask not")]));

    let (client, _tmp) = spawn(30);
    client.start_session(p).unwrap();
    let started = Instant::now();
    let (events, live_partials) = run(&client, &samples, Duration::from_millis(5));
    let got = final_text(&events);
    eprintln!(
        "parity: worker={got:?}\n        cli   ={want:?}\nlive partials before end_audio: {live_partials} in {:.1}s",
        started.elapsed().as_secs_f64()
    );
    assert_eq!(got, want);
    assert!(!got.is_empty());
    assert!(live_partials >= 2, "got {live_partials} partials");

    let partials: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            WorkerEvent::Partial { text, stable_words } => Some((text, *stable_words)),
            _ => None,
        })
        .collect();
    for (text, stable) in &partials {
        assert!(*stable <= text.split_whitespace().count());
    }
    let stable: Vec<usize> = partials.iter().map(|p| p.1).collect();
    assert!(stable.windows(2).all(|w| w[0] <= w[1]), "{stable:?}");

    let speech: Vec<bool> = events
        .iter()
        .filter_map(|e| match e {
            WorkerEvent::Speech { active } => Some(*active),
            _ => None,
        })
        .collect();
    assert_eq!(speech.first(), Some(&true), "{speech:?}");
    assert!(speech.windows(2).all(|w| w[0] != w[1]), "{speech:?}");
}

#[test]
fn cancel_yields_nothing_and_the_worker_stays_usable() {
    let Some(dir) = model(ENGINE) else { return };
    let Some(samples) = jfk() else { return };
    let (client, _tmp) = spawn(30);
    client.start_session(params(1, &dir)).unwrap();
    for frame in samples[..samples.len() / 2].chunks(FRAME) {
        client.send_audio(frame).unwrap();
    }
    client.cancel().unwrap();
    client.end_audio().unwrap();

    client.start_session(params(2, &dir)).unwrap();
    let mut seen = Vec::new();
    let mut readies = 0;
    while readies < 2 {
        let ev = next(&client);
        readies += usize::from(matches!(ev, WorkerEvent::Ready { .. }));
        seen.push(ev);
    }
    assert!(
        seen.iter().all(|e| !matches!(
            e,
            WorkerEvent::Segment(_) | WorkerEvent::SessionDone | WorkerEvent::Cleaned { .. }
        )),
        "{seen:?}"
    );

    let (events, _) = run(&client, &samples, Duration::ZERO);
    assert!(!final_text(&events).is_empty());
}

#[test]
fn second_session_reuses_the_loaded_model() {
    let Some(dir) = model(ENGINE) else { return };
    let Some(samples) = jfk() else { return };
    let (client, _tmp) = spawn(30);
    client.start_session(params(1, &dir)).unwrap();
    let first = wait_ready(&client);
    let (a, _) = run(&client, &samples, Duration::ZERO);

    client.start_session(params(2, &dir)).unwrap();
    let second = wait_ready(&client);
    let (b, _) = run(&client, &samples, Duration::ZERO);
    eprintln!("load_ms first={first} second={second}");
    assert!(first > 0);
    assert_eq!(second, 0);
    assert_eq!(final_text(&a), final_text(&b));
}

#[test]
fn audio_before_ready_is_buffered() {
    let Some(dir) = model(ENGINE) else { return };
    let Some(samples) = jfk() else { return };
    let want = in_process(&dir, &samples, &Replacer::new::<&str, &str>([]));
    let (client, _tmp) = spawn(30);
    client.start_session(params(1, &dir)).unwrap();
    let (events, _) = run(&client, &samples, Duration::ZERO);
    assert_eq!(final_text(&events), want);
}

#[test]
fn exits_after_the_idle_timeout_and_on_shutdown() {
    let Some(dir) = model(ENGINE) else { return };
    let Some(samples) = jfk() else { return };
    let (client, _tmp) = spawn(1);
    client.start_session(params(1, &dir)).unwrap();
    wait_ready(&client);
    let (events, _) = run(&client, &samples, Duration::ZERO);
    assert!(!events.is_empty());
    let done = Instant::now();
    let status = client
        .wait_exit(Duration::from_secs(10))
        .expect("idle exit");
    assert!(status.success());
    assert!(done.elapsed() >= Duration::from_millis(800));
    loop {
        match client.events().recv_timeout(Duration::from_secs(5)) {
            Ok(WorkerEvent::Exited) => break,
            Ok(_) => {}
            Err(e) => panic!("no Exited event: {e:?}"),
        }
    }
    assert!(!client.is_alive());
    assert!(matches!(client.cancel(), Err(ClientError::NotRunning)));

    let (client, _tmp) = spawn(600);
    client.shutdown().unwrap();
    assert!(client.wait_exit(Duration::from_secs(5)).unwrap().success());
}

#[test]
fn missing_worker_binary_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(WorkerClient::spawn(Path::new("/nonexistent/hark-worker"), dir.path(), 1).is_err());
}

#[test]
fn unsupported_language_is_reported_before_loading() {
    let dir = tempfile::tempdir().unwrap();
    let (client, _tmp) = spawn(30);
    let mut p = params(1, dir.path());
    p.language = "de".into();
    client.start_session(p).unwrap();
    match next(&client) {
        WorkerEvent::Error { message, .. } => {
            assert!(
                message.contains("does not support the language `de`"),
                "{message}"
            )
        }
        other => panic!("{other:?}"),
    }
    assert!(client.is_alive());
}

#[test]
fn bad_engine_is_reported_without_killing_the_worker() {
    let dir = tempfile::tempdir().unwrap();
    let (client, _tmp) = spawn(30);
    client.start_session(params(1, dir.path())).unwrap();
    assert!(matches!(next(&client), WorkerEvent::Error { .. }));
    assert!(client.is_alive());
}

#[test]
fn cleanup_runs_per_segment() {
    let (Some(dir), Some(gguf)) = (model(ENGINE), model("gemma3-1b-it")) else {
        return;
    };
    let Some(samples) = jfk() else { return };
    let (client, _tmp) = spawn(30);
    let mut p = params(1, &dir);
    p.cleanup = Some(CleanupSpec {
        model_path: gguf,
        threads: 4,
    });
    p.vocabulary_words = vec!["Kennedy".into()];
    client.start_session(p).unwrap();
    let load_ms = wait_ready(&client);
    let (events, _) = run(&client, &samples, Duration::ZERO);
    let segments = events
        .iter()
        .filter(|e| matches!(e, WorkerEvent::Segment(_)))
        .count();
    let cleaned: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            WorkerEvent::Cleaned {
                index,
                clean,
                rejected,
                clean_ms,
            } => Some((*index, clean, rejected, *clean_ms)),
            _ => None,
        })
        .collect();
    eprintln!("load_ms {load_ms}, segments {segments}, cleaned {cleaned:?}");
    assert!(segments > 0);
    assert_eq!(cleaned.len(), segments);
    assert!(cleaned.iter().all(|c| c.1.is_some() || c.2.is_some()));
}

#[test]
fn idle_timeout_can_be_changed_while_running() {
    let (client, _tmp) = spawn(600);
    client.set_idle_exit(1).unwrap();
    assert!(client.wait_exit(Duration::from_secs(8)).unwrap().success());
}

#[test]
fn session_uses_the_vad_it_was_given() {
    let Some(dir) = model(ENGINE) else { return };
    let Some(samples) = jfk() else { return };
    let (client, _tmp) = spawn(30);
    let mut p = params(1, &dir);
    p.vad = VadConfig {
        floor_db: 0.0,
        ..VadConfig::default()
    };
    client.start_session(p).unwrap();
    wait_ready(&client);
    let (events, _) = run(&client, &samples, Duration::ZERO);
    assert!(
        !events.iter().any(|e| matches!(e, WorkerEvent::Segment(_))),
        "nothing counts as speech above a 0 dB floor"
    );
}
