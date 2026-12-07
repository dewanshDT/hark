use std::sync::{Arc, Mutex};
use std::time::Duration;

use hark_core::session::{AfterMode, ErrorKind, SessionConfig, StateKind};
use hark_core::vad::VadConfig;
use hark_session::{
    Backend, Core, Input, Output, Pipeline, PipelineParams, Recognizer, Record, Settings, Tidied,
    Tidier,
};

#[derive(Default)]
struct Log {
    records: Vec<Record>,
    inserted: Vec<u64>,
    engine_loads: usize,
    settings_calls: usize,
}

struct Fake {
    log: Arc<Mutex<Log>>,
    settings: Settings,
    fail_load: bool,
    tidy: bool,
}

struct Say(&'static str);

impl Recognizer for Say {
    fn transcribe(&mut self, _: &[f32]) -> Result<String, String> {
        Ok(self.0.into())
    }
}

struct Upper;

impl Tidier for Upper {
    fn clean(&mut self, text: &str) -> Result<Tidied, String> {
        Ok(Tidied {
            clean: Some(format!("{}.", text.to_uppercase())),
            rejected: None,
            ms: 7,
        })
    }
    fn set_words(&mut self, _: Vec<String>) {}
}

impl Backend for Fake {
    fn settings(&mut self) -> Result<Settings, String> {
        self.log.lock().unwrap().settings_calls += 1;
        Ok(self.settings.clone())
    }
    fn load_engine(&mut self, _: &Settings) -> Result<Box<dyn Recognizer>, String> {
        if self.fail_load {
            return Err("boom".into());
        }
        self.log.lock().unwrap().engine_loads += 1;
        Ok(Box::new(Say("um hello devansh")))
    }
    fn load_tidier(&mut self, _: &Settings) -> Result<Option<Box<dyn Tidier>>, String> {
        Ok(self.tidy.then(|| Box::new(Upper) as Box<dyn Tidier>))
    }
    fn record(&mut self, rec: Record) -> Option<u64> {
        let mut l = self.log.lock().unwrap();
        l.records.push(rec);
        Some(l.records.len() as u64)
    }
    fn mark_inserted(&mut self, id: u64) {
        self.log.lock().unwrap().inserted.push(id);
    }
}

fn settings() -> Settings {
    Settings {
        engine: "fake".into(),
        model_dir: "/m".into(),
        threads: 1,
        language: "en".into(),
        hotwords: vec![],
        vocabulary_words: vec![],
        replacements: vec![("devansh".into(), "Dewansh".into())],
        vad: VadConfig::default(),
        session: SessionConfig::default(),
        remove_fillers: true,
        cleanup_key: None,
        unload_after: Some(Duration::from_secs(120)),
        auto_stop: None,
        keep_audio: true,
    }
}

fn strip_um(t: &str) -> String {
    t.split_whitespace()
        .filter(|w| *w != "um")
        .collect::<Vec<_>>()
        .join(" ")
}

struct Rig {
    core: Core,
    out: Arc<Mutex<Vec<Output>>>,
    log: Arc<Mutex<Log>>,
    t: Duration,
}

impl Rig {
    fn new(edit: impl FnOnce(&mut Settings, &mut bool)) -> Self {
        let log = Arc::new(Mutex::new(Log::default()));
        let out = Arc::new(Mutex::new(Vec::new()));
        let mut s = settings();
        let mut tidy = false;
        edit(&mut s, &mut tidy);
        let backend = Fake {
            log: Arc::clone(&log),
            settings: s,
            fail_load: false,
            tidy,
        };
        let sink = Arc::clone(&out);
        let core = Core::new(
            Box::new(backend),
            Box::new(move |o| sink.lock().unwrap().push(o)),
            Some(strip_um),
        );
        Self {
            core,
            out,
            log,
            t: Duration::ZERO,
        }
    }

    fn step(&mut self, i: Input) {
        self.core.step(i, self.t);
    }

    fn advance(&mut self, secs: u64) {
        self.t += Duration::from_secs(secs);
        self.core.tick(self.t);
    }

    fn kinds(&self) -> Vec<StateKind> {
        self.out
            .lock()
            .unwrap()
            .iter()
            .filter_map(|o| match o {
                Output::State(u) => Some(u.state),
                _ => None,
            })
            .collect()
    }

    fn last_ui(&self) -> hark_session::UiState {
        self.out
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find_map(|o| match o {
                Output::State(u) => Some(u.clone()),
                _ => None,
            })
            .unwrap()
    }

    fn inserts(&self) -> Vec<(String, Option<u64>)> {
        self.out
            .lock()
            .unwrap()
            .iter()
            .filter_map(|o| match o {
                Output::Insert { text, history_id } => Some((text.clone(), *history_id)),
                _ => None,
            })
            .collect()
    }

    fn count(&self, want: &Output) -> usize {
        self.out
            .lock()
            .unwrap()
            .iter()
            .filter(|o| *o == want)
            .count()
    }
}

fn speech() -> Vec<f32> {
    (0..16_000).map(|i| 0.4 * (i as f32 * 0.2).sin()).collect()
}

fn silence(secs: f32) -> Vec<f32> {
    vec![0.0; (16_000.0 * secs) as usize]
}

fn dictate(rig: &mut Rig) {
    rig.step(Input::Key);
    rig.step(Input::Audio(silence(0.5)));
    rig.step(Input::Audio(speech()));
    rig.step(Input::Audio(silence(1.0)));
    rig.step(Input::Key);
}

#[test]
fn dictation_inserts_cleaned_text_and_stores_history() {
    let mut rig = Rig::new(|_, _| {});
    rig.step(Input::Target(Some("com.chat".into())));
    dictate(&mut rig);
    assert_eq!(rig.count(&Output::StartMic), 1);
    assert_eq!(rig.count(&Output::StopMic), 1);
    assert_eq!(rig.inserts(), vec![("hello Dewansh".to_string(), Some(1))]);
    let kinds = rig.kinds();
    assert!(kinds.contains(&StateKind::Listening));
    assert_eq!(*kinds.last().unwrap(), StateKind::Inserted);
    rig.step(Input::Inserted(true));
    let log = rig.log.lock().unwrap();
    assert_eq!(log.inserted, vec![1]);
    let rec = &log.records[0];
    assert_eq!(rec.app.as_deref(), Some("com.chat"));
    assert_eq!(rec.segments[0].0.raw, "um hello devansh");
    assert!(rec.audio.is_some());
    drop(log);
    assert_eq!(rig.last_ui().original, "um hello devansh");
}

#[test]
fn first_press_warms_up_then_loads_once() {
    let mut rig = Rig::new(|_, _| {});
    rig.step(Input::Key);
    let kinds = rig.kinds();
    assert_eq!(kinds[0], StateKind::Listening);
    let warming: Vec<bool> = rig
        .out
        .lock()
        .unwrap()
        .iter()
        .filter_map(|o| match o {
            Output::State(u) => Some(u.warming),
            _ => None,
        })
        .collect();
    assert_eq!(warming, vec![true, false]);
    rig.step(Input::Esc);
    rig.advance(10);
    rig.step(Input::Key);
    rig.step(Input::Esc);
    assert_eq!(rig.log.lock().unwrap().engine_loads, 1);
}

#[test]
fn clean_up_text_replaces_the_segment_text() {
    let mut rig = Rig::new(|s, tidy| {
        s.cleanup_key = Some("llm".into());
        *tidy = true;
    });
    dictate(&mut rig);
    assert_eq!(rig.inserts()[0].0, "HELLO DEWANSH.");
    let rec = &rig.log.lock().unwrap().records[0];
    assert_eq!(rec.segments[0].1, Some(7));
}

#[test]
fn review_mode_waits_for_the_key() {
    let mut rig = Rig::new(|s, _| s.session.after = AfterMode::Review);
    dictate(&mut rig);
    assert!(rig.inserts().is_empty());
    assert_eq!(rig.last_ui().state, StateKind::Ready);
    assert_eq!(rig.last_ui().text, "hello Dewansh");
    rig.step(Input::Key);
    assert_eq!(rig.inserts().len(), 1);
}

#[test]
fn escape_cancels_and_undoes() {
    let mut rig = Rig::new(|_, _| {});
    rig.step(Input::Key);
    rig.step(Input::Audio(speech()));
    rig.step(Input::Esc);
    assert_eq!(rig.last_ui().state, StateKind::Cancelled);
    assert_eq!(rig.count(&Output::StopMic), 1);
    assert!(rig.log.lock().unwrap().records.is_empty());
    rig.advance(5);
    assert_eq!(rig.last_ui().state, StateKind::Idle);

    dictate(&mut rig);
    rig.step(Input::Inserted(true));
    rig.step(Input::Esc);
    assert_eq!(rig.count(&Output::Undo), 1);
    assert_eq!(rig.last_ui().state, StateKind::Idle);
}

#[test]
fn failed_insert_shows_the_error() {
    let mut rig = Rig::new(|_, _| {});
    dictate(&mut rig);
    rig.step(Input::Inserted(false));
    let ui = rig.last_ui();
    assert_eq!(ui.state, StateKind::Error);
    assert_eq!(ui.error, Some(ErrorKind::Insert));
    assert!(rig.log.lock().unwrap().inserted.is_empty());
}

#[test]
fn silence_is_nothing_heard() {
    let mut rig = Rig::new(|_, _| {});
    rig.step(Input::Key);
    rig.step(Input::Audio(silence(2.0)));
    rig.step(Input::Key);
    assert_eq!(rig.last_ui().state, StateKind::NothingHeard);
    assert!(rig.inserts().is_empty());
}

#[test]
fn models_unload_after_the_idle_time() {
    let mut rig = Rig::new(|s, _| s.unload_after = Some(Duration::from_secs(30)));
    dictate(&mut rig);
    rig.step(Input::Inserted(true));
    assert!(rig.core.model_loaded());
    rig.advance(6);
    assert_eq!(rig.last_ui().state, StateKind::Idle);
    assert!(rig.core.model_loaded());
    assert!(rig.core.next_wake(rig.t).is_some());
    rig.advance(31);
    assert!(!rig.core.model_loaded());
    assert!(!rig.last_ui().model_loaded);
    dictate(&mut rig);
    assert_eq!(rig.log.lock().unwrap().engine_loads, 2);
}

#[test]
fn unload_request_waits_while_listening() {
    let mut rig = Rig::new(|_, _| {});
    rig.step(Input::Key);
    rig.step(Input::Unload);
    assert!(rig.core.model_loaded());
    rig.step(Input::Esc);
    rig.advance(5);
    rig.step(Input::Unload);
    assert!(!rig.core.model_loaded());
}

#[test]
fn a_model_that_fails_to_load_is_an_error() {
    let log = Arc::new(Mutex::new(Log::default()));
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&out);
    let mut core = Core::new(
        Box::new(Fake {
            log,
            settings: settings(),
            fail_load: true,
            tidy: false,
        }),
        Box::new(move |o| sink.lock().unwrap().push(o)),
        None,
    );
    core.step(Input::Key, Duration::ZERO);
    let last = out.lock().unwrap().iter().rev().find_map(|o| match o {
        Output::State(u) => Some(u.clone()),
        _ => None,
    });
    let last = last.unwrap();
    assert_eq!(last.state, StateKind::Error);
    assert_eq!(last.error, Some(ErrorKind::ModelLoad));
    assert!(out.lock().unwrap().contains(&Output::StopMic));
}

#[test]
fn partials_stream_while_speaking() {
    let s = settings();
    let mut p = Pipeline::new(PipelineParams {
        engine: "fake",
        replacements: &s.replacements,
        vad: &s.vad,
        fillers: None,
    });
    let mut rec = Say("hello there");
    let mut out = Vec::new();
    p.push(&silence(0.5), &mut rec, None, &mut |x| out.push(x));
    p.push(&speech(), &mut rec, None, &mut |x| out.push(x));
    assert!(p.in_speech());
    p.partial(&mut rec, &mut |x| out.push(x));
    assert!(out.iter().any(|e| matches!(
        e,
        hark_session::Produced::Partial { text, .. } if text == "hello there"
    )));
}

#[test]
fn state_json_is_tagged() {
    let mut rig = Rig::new(|_, _| {});
    rig.step(Input::Key);
    let ui = rig.last_ui();
    let json = serde_json::to_value(Output::State(ui)).unwrap();
    assert_eq!(json["type"], "state");
    assert_eq!(json["state"], "listening");
    assert_eq!(
        serde_json::to_value(Output::StartMic).unwrap()["type"],
        "start_mic"
    );
}

#[test]
fn a_platform_failure_stops_the_mic() {
    let mut rig = Rig::new(|_, _| {});
    rig.step(Input::Key);
    rig.step(Input::Failed(ErrorKind::MicDenied));
    assert_eq!(rig.last_ui().error, Some(ErrorKind::MicDenied));
    assert_eq!(rig.count(&Output::StopMic), 1);
    rig.step(Input::Audio(speech()));
    assert!(rig.inserts().is_empty());
}

#[test]
fn events_match_the_kotlin_fixture() {
    use hark_session::UiState;
    let ui =
        |state, warming, text: &str, original: &str, fixes, error, loaded, target: Option<&str>| {
            Output::State(UiState {
                state,
                warming,
                caption: String::new(),
                stable_words: 0,
                text: text.into(),
                original: original.into(),
                fixes,
                error,
                model_loaded: loaded,
                target: target.map(Into::into),
            })
        };
    let want = [
        ui(
            StateKind::Listening,
            true,
            "",
            "",
            0,
            None,
            false,
            Some("Messages"),
        ),
        ui(
            StateKind::Ready,
            false,
            "Yes, we are.",
            "yes we are um",
            3,
            None,
            true,
            None,
        ),
        ui(
            StateKind::Error,
            false,
            "",
            "",
            0,
            Some(ErrorKind::MicDenied),
            false,
            None,
        ),
        Output::StartMic,
        Output::StopMic,
        Output::Insert {
            text: "Hello there".into(),
            history_id: Some(12),
        },
        Output::Insert {
            text: "x".into(),
            history_id: None,
        },
        Output::Undo,
    ];
    let fixture = include_str!("fixtures/events.jsonl");
    assert_eq!(fixture.lines().count(), want.len());
    for (line, out) in fixture.lines().zip(&want) {
        let expected: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(serde_json::to_value(out).unwrap(), expected);
    }
}

#[test]
fn tap_mode_finishes_after_the_quiet_time() {
    let mut rig = Rig::new(|s, _| s.auto_stop = Some(Duration::from_secs(4)));
    rig.step(Input::Key);
    rig.step(Input::Audio(silence(0.5)));
    rig.step(Input::Audio(speech()));
    rig.step(Input::Audio(silence(1.0)));
    let due = rig.core.next_wake(rig.t).expect("auto-stop is armed");
    assert!(due <= Duration::from_secs(4));
    rig.advance(3);
    assert_eq!(rig.last_ui().state, StateKind::Listening);
    rig.advance(2);
    assert_eq!(rig.inserts().len(), 1);
    assert_eq!(rig.count(&Output::StopMic), 1);
    rig.advance(20);
    assert_eq!(rig.count(&Output::StopMic), 1);
}

#[test]
fn auto_stop_waits_for_the_first_speech() {
    let mut rig = Rig::new(|s, _| s.auto_stop = Some(Duration::from_secs(4)));
    rig.step(Input::Key);
    rig.step(Input::Audio(silence(2.0)));
    rig.advance(30);
    assert_eq!(rig.last_ui().state, StateKind::Listening);
}

#[test]
fn fillers_go_after_replacements() {
    let s = settings();
    let mut p = Pipeline::new(PipelineParams {
        engine: "fake",
        replacements: &[("divange".to_string(), "Dewansh".to_string())],
        vad: &s.vad,
        fillers: Some(hark_core::fillers::remove_fillers),
    });
    let mut rec = Say("Uh, tell divange I'll be, um, late");
    let mut out = Vec::new();
    p.push(&silence(0.5), &mut rec, None, &mut |x| out.push(x));
    p.push(&speech(), &mut rec, None, &mut |x| out.push(x));
    p.push(&silence(1.0), &mut rec, None, &mut |x| out.push(x));
    assert_eq!(p.text(), "Tell Dewansh I'll be late");
    assert!(
        out.iter()
            .any(|e| matches!(e, hark_session::Produced::Speech(true)))
    );
    assert!(
        out.iter()
            .any(|e| matches!(e, hark_session::Produced::Speech(false)))
    );
}
