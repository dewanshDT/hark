use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use hark_config::Captions;
use hark_core::Segment;
use hark_ipc::{AppEvent, AppPage, Message};
use hark_overlay::{NoticeAction, OverlayAction};
use hark_platform::{KeyEvent, Permissions};

use super::*;
use crate::command::Command;
use crate::menu::{Entry, MenuModel};
use crate::ports::{Entry as Past, Spawn, WorkerPort};

#[derive(Default)]
struct Knobs {
    perms: Option<Permissions>,
    alive: bool,
    speech: bool,
    cleanup: bool,
    insert: Option<Result<InsertOutcome, String>>,
    worker_id: u64,
    app_connected: bool,
    login: bool,
    secure: Option<hark_platform::SecureInput>,
    downloading: Option<u8>,
    undo_fails: bool,
    copy_fails: bool,
    login_fails: bool,
    no_tap: bool,
    no_identity: bool,
    install_fails: bool,
    installer_exited: Option<bool>,
    after_update: bool,
    config_write_fails: bool,
}

#[derive(Default)]
struct Log {
    calls: Vec<String>,
    shown: Vec<View>,
    hidden: usize,
    menus: Vec<MenuModel>,
    records: Vec<Record>,
    marked: Vec<u64>,
    esc: Vec<bool>,
    shortcuts: Vec<String>,
    panes: Vec<Pane>,
    captions: Vec<Captions>,
    params: Vec<SessionParams>,
    downloads: usize,
    tap_checks: usize,
    sent: Vec<(Option<u64>, Message)>,
    update_job: u64,
    past: Vec<Past>,
    can_paste: Vec<bool>,
    paste_chords: Vec<Option<String>>,
}

#[derive(Clone)]
struct Env {
    log: Rc<RefCell<Log>>,
    knobs: Rc<RefCell<Knobs>>,
    now: Rc<Cell<Duration>>,
    base: Instant,
}

struct FakeClock(Env);
impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.0.base + self.0.now.get()
    }
}

struct FakeMic(Env);
impl Mic for FakeMic {
    fn start(&mut self, session: u64, _: &str) -> Result<(), MicError> {
        self.0.call(format!("mic.start({session})"));
        Ok(())
    }
    fn stop(&mut self) {
        self.0.call("mic.stop".into());
    }
}

struct FakeWorker(Env);
impl WorkerPort for FakeWorker {
    fn is_alive(&self) -> bool {
        self.0.knobs.borrow().alive
    }
    fn ensure_running(&mut self, _: u64) -> Result<Spawn, String> {
        let mut k = self.0.knobs.borrow_mut();
        let cold = !k.alive;
        if cold {
            k.alive = true;
            k.worker_id += 1;
        }
        let id = k.worker_id;
        drop(k);
        self.0.call(format!("worker.ensure(cold={cold})"));
        Ok(Spawn {
            id,
            cold,
            spawn_ms: 5,
        })
    }
    fn pid(&self) -> Option<u32> {
        Some(4242)
    }
    fn start_session(&mut self, params: SessionParams) -> Result<(), String> {
        self.0.call("worker.start".into());
        self.0.log.borrow_mut().params.push(params);
        Ok(())
    }
    fn send_audio(&mut self, samples: &[f32]) -> Result<(), String> {
        self.0.call(format!("worker.audio({})", samples.len()));
        Ok(())
    }
    fn end_audio(&mut self) -> Result<(), String> {
        self.0.call("worker.end".into());
        Ok(())
    }
    fn cancel(&mut self) {
        self.0.call("worker.cancel".into());
    }
    fn preload(&mut self, params: SessionParams) -> Result<(), String> {
        self.0.call("worker.preload".into());
        self.0.log.borrow_mut().params.push(params);
        Ok(())
    }
    fn set_idle_exit(&mut self, secs: u64) {
        if self.0.knobs.borrow().alive {
            self.0.call(format!("worker.idle_exit({secs})"));
        }
    }
}

struct FakeHost(Env);
impl Host for FakeHost {
    fn frontmost_app(&self) -> Option<AppInfo> {
        Some(AppInfo {
            name: "Notes".into(),
            bundle_id: Some("com.apple.Notes".into()),
            pid: 77,
        })
    }
    fn insert(&mut self, text: &str, target: Option<i32>) -> Result<InsertOutcome, String> {
        self.0.call(format!("insert({text:?}, {target:?})"));
        self.0
            .knobs
            .borrow()
            .insert
            .clone()
            .unwrap_or(Ok(InsertOutcome::Pasted))
    }
    fn copy(&mut self, text: &str) -> Result<(), String> {
        self.0.call(format!("copy({text:?})"));
        if self.0.knobs.borrow().copy_fails {
            return Err("no pasteboard".into());
        }
        Ok(())
    }
    fn undo(&mut self, pid: i32) -> bool {
        self.0.call(format!("undo({pid})"));
        !self.0.knobs.borrow().undo_fails
    }
    fn permissions(&self) -> Permissions {
        self.0.knobs.borrow().perms.unwrap()
    }
    fn request_microphone(&mut self) {
        self.0.call("request_microphone".into());
    }
    fn request_accessibility(&mut self) {}
    fn open_pane(&mut self, pane: Pane) {
        self.0.log.borrow_mut().panes.push(pane);
    }
    fn set_capture_esc(&mut self, on: bool) {
        self.0.log.borrow_mut().esc.push(on);
    }
    fn activate(&mut self, pid: i32) -> bool {
        self.0.call(format!("activate({pid})"));
        true
    }
    fn set_shortcut(&mut self, shortcut: hark_platform::Shortcut) {
        self.0.log.borrow_mut().shortcuts.push(shortcut.to_string());
    }
    fn ensure_hotkey(&mut self) -> bool {
        self.0.log.borrow_mut().tap_checks += 1;
        !self.0.knobs.borrow().no_tap
    }
    fn set_paste_shortcut(&mut self, shortcut: Option<hark_platform::Shortcut>) {
        let label = shortcut.map(|s| s.to_string());
        self.0.log.borrow_mut().paste_chords.push(label);
    }
    fn set_can_paste(&mut self, can: bool) {
        self.0.log.borrow_mut().can_paste.push(can);
    }
    fn write_config_str(&mut self, section: &str, key: &str, value: &str) -> Result<(), String> {
        self.0
            .call(format!("write_config({section}.{key}={value})"));
        if self.0.knobs.borrow().config_write_fails {
            return Err("read-only".into());
        }
        Ok(())
    }
    fn set_recording(&mut self, on: bool) -> bool {
        self.0.call(format!("record({on})"));
        !self.0.knobs.borrow().no_tap
    }
    fn settings_app_available(&self) -> bool {
        true
    }
    fn open_settings_app(&mut self, page: Option<&str>) {
        self.0.call(format!("settings_app({page:?})"));
    }
    fn set_login_item(&mut self, enabled: bool) -> Result<(), String> {
        self.0.call(format!("login({enabled})"));
        if self.0.knobs.borrow().login_fails {
            return Err("not in a bundle".into());
        }
        self.0.knobs.borrow_mut().login = enabled;
        Ok(())
    }
    fn secure_input(&self) -> Option<hark_platform::SecureInput> {
        self.0.knobs.borrow().secure.clone()
    }
    fn open_logs(&mut self) {
        self.0.call("open_logs".into());
    }
    fn write_config_bool(&mut self, section: &str, key: &str, value: bool) -> Result<(), String> {
        self.0
            .call(format!("write_config({section}.{key}={value})"));
        Ok(())
    }
    fn check_for_update(&mut self, job: u64, current: &str) {
        self.0.log.borrow_mut().update_job = job;
        self.0.call(format!("update.check({current})"));
    }
    fn download_update(&mut self, job: u64, release: hark_update::Release) {
        self.0.log.borrow_mut().update_job = job;
        self.0.call(format!("update.download({})", release.version));
    }
    fn cancel_update_download(&mut self) {
        self.0.call("update.cancel".into());
    }
    fn install_update(&mut self, zip: &std::path::Path) -> Result<(), String> {
        self.0.call(format!("update.install({})", zip.display()));
        if self.0.knobs.borrow().install_fails {
            return Err("no installer".into());
        }
        Ok(())
    }
    fn install_exited(&mut self) -> Option<bool> {
        self.0.knobs.borrow().installer_exited
    }
    fn signing_identity_present(&self) -> bool {
        !self.0.knobs.borrow().no_identity
    }
    fn take_after_update_marker(&mut self) -> bool {
        std::mem::take(&mut self.0.knobs.borrow_mut().after_update)
    }
    fn login_item_enabled(&self) -> bool {
        self.0.knobs.borrow().login
    }
    fn play_start_sound(&mut self) {
        self.0.call("sound".into());
    }
    fn rss_bytes(&self, pid: Option<u32>) -> Option<u64> {
        Some(if pid.is_some() { 480 } else { 14 } * 1024 * 1024)
    }
}

struct FakeBus(Env);
impl AppBus for FakeBus {
    fn subscribe(&mut self, client: u64) {
        self.0.call(format!("bus.subscribe({client})"));
    }
    fn send_to(&mut self, client: u64, msg: Message) {
        self.0.log.borrow_mut().sent.push((Some(client), msg));
    }
    fn broadcast(&mut self, msg: Message) {
        self.0.log.borrow_mut().sent.push((None, msg));
    }
    fn navigate(&mut self, page: AppPage) -> bool {
        self.0.call(format!("bus.navigate({})", page.as_arg()));
        self.0.knobs.borrow().app_connected
    }
}

struct FakeOverlay(Env);
impl OverlaySink for FakeOverlay {
    fn show(&mut self, view: View, _: Option<Mark>) {
        self.0.log.borrow_mut().shown.push(view);
    }
    fn hide(&mut self) {
        self.0.log.borrow_mut().hidden += 1;
    }
    fn set_config(&mut self, cfg: Captions) {
        self.0.log.borrow_mut().captions.push(cfg);
    }
}

struct FakeTray(Env);
impl Tray for FakeTray {
    fn update(&mut self, model: MenuModel) {
        self.0.log.borrow_mut().menus.push(model);
    }
}

struct FakeHistory(Env);
impl History for FakeHistory {
    fn recent(&mut self, limit: usize) -> Vec<Past> {
        self.0
            .log
            .borrow()
            .past
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }
    fn record(&mut self, rec: Record) -> Option<u64> {
        let mut log = self.0.log.borrow_mut();
        log.records.push(rec);
        Some(log.records.len() as u64)
    }
    fn mark_inserted(&mut self, id: u64) {
        self.0.log.borrow_mut().marked.push(id);
    }
    fn apply_retention(&mut self, _: i32) {}
}

struct FakeModels(Env);
impl Models for FakeModels {
    fn speech_dir(&self, _: &str) -> Option<PathBuf> {
        self.0
            .knobs
            .borrow()
            .speech
            .then(|| PathBuf::from("/models/m"))
    }
    fn cleanup_model(&self, _: &str) -> Option<PathBuf> {
        self.0
            .knobs
            .borrow()
            .cleanup
            .then(|| PathBuf::from("/models/c.gguf"))
    }
    fn start_download(&mut self, _: &str) {
        self.0.log.borrow_mut().downloads += 1;
    }
    fn downloading(&self, _: &str) -> Option<u8> {
        self.0.knobs.borrow().downloading
    }
}

impl Env {
    fn call(&self, s: String) {
        self.log.borrow_mut().calls.push(s);
    }
    fn calls(&self) -> Vec<String> {
        self.log.borrow().calls.clone()
    }
    fn last_view(&self) -> Option<View> {
        self.log.borrow().shown.last().cloned()
    }
    fn advance(&self, ms: u64) {
        self.now.set(self.now.get() + Duration::from_millis(ms));
    }
    fn count(&self, prefix: &str) -> usize {
        self.calls()
            .iter()
            .filter(|c| c.starts_with(prefix))
            .count()
    }
    fn last_menu(&self) -> MenuModel {
        self.log.borrow().menus.last().cloned().unwrap()
    }
}

fn granted() -> Permissions {
    Permissions {
        microphone: Permission::Granted,
        accessibility: Permission::Granted,
    }
}

fn setup(toml: &str) -> (Controller, Env) {
    let env = Env {
        log: Rc::default(),
        knobs: Rc::new(RefCell::new(Knobs {
            perms: Some(granted()),
            speech: true,
            login: true,
            ..Knobs::default()
        })),
        now: Rc::default(),
        base: Instant::now(),
    };
    let cfg = Config::parse(toml).unwrap();
    let c = Controller::new(
        Deps {
            clock: Box::new(FakeClock(env.clone())),
            mic: Box::new(FakeMic(env.clone())),
            worker: Box::new(FakeWorker(env.clone())),
            host: Box::new(FakeHost(env.clone())),
            overlay: Box::new(FakeOverlay(env.clone())),
            tray: Box::new(FakeTray(env.clone())),
            history: Box::new(FakeHistory(env.clone())),
            models: Box::new(FakeModels(env.clone())),
            app: Box::new(FakeBus(env.clone())),
        },
        cfg,
    );
    (c, env)
}

fn key(c: &mut Controller, env: &Env, event: KeyEvent) {
    c.handle(Input::Key(KeyMsg {
        event,
        at: env.base + env.now.get(),
    }));
}

fn frames(c: &mut Controller, session: u64, n: usize) {
    for _ in 0..n {
        c.handle(Input::Audio {
            session,
            samples: vec![0.0; 480],
        });
    }
}

fn worker(c: &mut Controller, env: &Env, event: WorkerEvent) {
    let worker = env.knobs.borrow().worker_id;
    c.handle(Input::Worker { worker, event });
}

fn segment(raw: &str, text: &str) -> Segment {
    Segment::new(0.0, 1.0, raw, "moonshine-base").with_replaced(text)
}

fn listening_view(v: &Option<View>) -> (bool, String) {
    match v {
        Some(View::Listening {
            warming, caption, ..
        }) => (*warming, caption.text.clone()),
        other => panic!("not listening: {other:?}"),
    }
}

/// One whole cold dictation ending in an insert.
fn dictate(c: &mut Controller, env: &Env, session: u64) {
    key(c, env, KeyEvent::FnDown);
    frames(c, session, 2);
    env.advance(250);
    c.tick();
    worker(c, env, WorkerEvent::Ready { load_ms: 300 });
    worker(
        c,
        env,
        WorkerEvent::Partial {
            text: "hello world".into(),
            stable_words: 1,
        },
    );
    key(c, env, KeyEvent::FnUp);
    c.handle(Input::MicClosed { session });
    worker(
        c,
        env,
        WorkerEvent::Segment(segment("um hello world", "hello world")),
    );
    worker(c, env, WorkerEvent::SessionDone);
}

#[test]
fn cold_start_buffers_audio_until_the_session_is_sent() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(
        env.calls(),
        ["mic.start(1)", "worker.ensure(cold=true)"],
        "no session yet: models would load for a chord"
    );
    let (warming, _) = listening_view(&env.last_view());
    assert!(warming, "getting ready until the worker says so");
    frames(&mut c, 1, 3);
    assert_eq!(env.count("worker.audio"), 0);

    env.advance(100);
    c.tick();
    assert_eq!(env.count("worker.start"), 0);
    env.advance(150);
    c.tick();
    assert_eq!(
        &env.calls()[2..],
        [
            "worker.start",
            "worker.audio(480)",
            "worker.audio(480)",
            "worker.audio(480)"
        ]
    );
    frames(&mut c, 1, 1);
    assert_eq!(
        env.count("worker.audio"),
        4,
        "later frames go straight through"
    );

    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 400 });
    assert!(!listening_view(&env.last_view()).0);
    worker(
        &mut c,
        &env,
        WorkerEvent::Partial {
            text: "hello wor".into(),
            stable_words: 1,
        },
    );
    assert_eq!(listening_view(&env.last_view()).1, "hello wor");
}

#[test]
fn a_dictation_is_inserted_into_the_app_that_was_in_front() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    let calls = env.calls();
    assert!(calls.contains(&"mic.stop".to_string()));
    assert!(calls.contains(&"worker.end".to_string()));
    assert!(calls.contains(&"insert(\"hello world\", Some(77))".to_string()));
    assert_eq!(
        env.last_view(),
        Some(View::Inserted {
            app: "Notes".into(),
            raw: "um hello world".into(),
            cleaned: "hello world".into(),
            note: None,
        })
    );
    let log = env.log.borrow();
    assert_eq!(log.records.len(), 1);
    let rec = &log.records[0];
    assert!(rec.inserted);
    assert_eq!(rec.app.as_deref(), Some("Notes"));
    assert_eq!(rec.segments[0].0.raw, "um hello world");
    assert!(rec.audio.is_some(), "keep recordings is on by default");
    assert_eq!(log.params[0].engine, "moonshine-base");
    assert_eq!(
        log.esc.first(),
        Some(&true),
        "esc is captured while Hark is showing"
    );
}

#[test]
fn end_waits_for_the_mic_to_drain() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    frames(&mut c, 1, 1);
    key(&mut c, &env, KeyEvent::FnUp);
    assert_eq!(env.count("worker.end"), 0, "frames may still be in flight");
    c.handle(Input::MicClosed { session: 1 });
    let calls = env.calls();
    let start = calls.iter().position(|c| c == "worker.start").unwrap();
    let audio = calls.iter().position(|c| c == "worker.audio(480)").unwrap();
    let end = calls.iter().position(|c| c == "worker.end").unwrap();
    assert!(start < audio && audio < end, "{calls:?}");
}

#[test]
fn frames_after_release_are_still_sent() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    key(&mut c, &env, KeyEvent::FnUp);
    frames(&mut c, 1, 2);
    c.handle(Input::MicClosed { session: 1 });
    assert_eq!(env.count("worker.audio"), 2);
    let calls = env.calls();
    assert_eq!(calls.last().map(String::as_str), Some("worker.end"));
}

#[test]
fn cleanup_text_is_what_gets_inserted() {
    let toml = "[cleanup]\nbackend = \"llama\"\nmodel = \"c.gguf\"\n";
    let (mut c, env) = setup(toml);
    env.knobs.borrow_mut().cleanup = true;
    c.handle(Input::Config(Ok(Box::new(Config::parse(toml).unwrap()))));
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    assert!(env.log.borrow().params[0].cleanup.is_some());
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 1 });
    key(&mut c, &env, KeyEvent::FnUp);
    c.handle(Input::MicClosed { session: 1 });
    worker(
        &mut c,
        &env,
        WorkerEvent::Segment(segment("um hi", "um hi")),
    );
    worker(
        &mut c,
        &env,
        WorkerEvent::Cleaned {
            index: 0,
            clean: Some("Hi.".into()),
            rejected: None,
            clean_ms: 90,
        },
    );
    worker(
        &mut c,
        &env,
        WorkerEvent::Segment(segment("there", "there")),
    );
    worker(
        &mut c,
        &env,
        WorkerEvent::Cleaned {
            index: 1,
            clean: None,
            rejected: Some("Bad".into()),
            clean_ms: 10,
        },
    );
    worker(&mut c, &env, WorkerEvent::SessionDone);
    assert!(
        env.calls()
            .contains(&"insert(\"Hi. there\", Some(77))".to_string())
    );
    let rec = env.log.borrow().records[0].clone();
    assert_eq!(rec.segments[0].1, Some(90));
    assert_eq!(rec.segments[1].0.clean_rejected.as_deref(), Some("Bad"));
}

#[test]
fn a_quick_tap_still_starts_the_session_before_ending_it() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    frames(&mut c, 1, 2);
    env.advance(80);
    key(&mut c, &env, KeyEvent::FnUp);
    c.handle(Input::MicClosed { session: 1 });
    assert_eq!(
        &env.calls()[2..],
        [
            "mic.stop",
            "worker.start",
            "worker.audio(480)",
            "worker.audio(480)",
            "worker.end"
        ]
    );
}

#[test]
fn an_fn_chord_cancels_without_loading_models() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(60);
    key(&mut c, &env, KeyEvent::FnChord);
    env.advance(400);
    c.tick();
    key(&mut c, &env, KeyEvent::FnUp);
    assert_eq!(env.count("worker.start"), 0);
    assert!(env.calls().contains(&"mic.stop".to_string()));
    assert!(env.log.borrow().records.is_empty());
    assert_eq!(env.count("insert"), 0);
    assert!(env.log.borrow().hidden >= 1, "nothing is left on screen");
}

#[test]
fn esc_while_listening_keeps_nothing() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    frames(&mut c, 1, 2);
    key(&mut c, &env, KeyEvent::Esc);
    assert_eq!(env.count("worker.cancel"), 1);
    frames(&mut c, 1, 2);
    c.handle(Input::MicClosed { session: 1 });
    worker(&mut c, &env, WorkerEvent::SessionDone);
    assert_eq!(env.count("insert"), 0);
    assert!(env.log.borrow().records.is_empty());
    assert_eq!(
        env.count("worker.audio"),
        2,
        "frames after cancel are dropped"
    );
    assert_eq!(env.log.borrow().esc.last(), Some(&false));
}

#[test]
fn events_from_before_ready_belong_to_an_old_session() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    worker(
        &mut c,
        &env,
        WorkerEvent::Segment(segment("stale", "stale")),
    );
    worker(&mut c, &env, WorkerEvent::SessionDone);
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 1 });
    key(&mut c, &env, KeyEvent::FnUp);
    c.handle(Input::MicClosed { session: 1 });
    worker(&mut c, &env, WorkerEvent::SessionDone);
    assert_eq!(env.count("insert"), 0);
    assert!(matches!(env.last_view(), Some(View::NothingHeard { .. })));
}

#[test]
fn nothing_heard_fades_after_two_seconds() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 1 });
    key(&mut c, &env, KeyEvent::FnUp);
    c.handle(Input::MicClosed { session: 1 });
    worker(&mut c, &env, WorkerEvent::SessionDone);
    assert!(matches!(env.last_view(), Some(View::NothingHeard { .. })));
    let hidden = env.log.borrow().hidden;
    assert!(c.wait() <= Duration::from_secs(2));
    env.advance(2_100);
    c.tick();
    assert_eq!(env.log.borrow().hidden, hidden + 1);
}

#[test]
fn the_undo_toast_expires_without_coming_back() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    let shown = env.log.borrow().shown.len();
    env.advance(5_100);
    c.handle(Input::Overlay(OverlayAction::Expired));
    c.tick();
    assert_eq!(env.log.borrow().shown.len(), shown, "no repaint");
    assert_eq!(c.state_kind(), StateKind::Idle);
}

#[test]
fn undo_goes_to_the_same_app() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    c.handle(Input::Overlay(OverlayAction::Undo));
    assert!(env.calls().contains(&"undo(77)".to_string()));
    assert_eq!(c.state_kind(), StateKind::Idle);
}

#[test]
fn a_denied_microphone_offers_the_settings_pane() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(Permissions {
        microphone: Permission::Denied,
        ..granted()
    });
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(env.last_view(), Some(View::Notice(Notice::MicDenied)));
    assert_eq!(env.count("mic.start"), 0);
    c.tick();
    assert_eq!(c.sticky, Some(Notice::MicDenied), "stays until dismissed");
    c.handle(Input::Overlay(OverlayAction::OpenSettings));
    assert_eq!(env.log.borrow().panes, [Pane::Microphone]);
    assert_eq!(c.sticky, None);
}

#[test]
fn an_undetermined_microphone_asks_and_shows_no_failure() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(Permissions {
        microphone: Permission::NotDetermined,
        ..granted()
    });
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(env.count("request_microphone"), 1);
    assert_eq!(
        env.last_view(),
        Some(View::Hint(
            "Allow the microphone in the macOS prompt".into()
        ))
    );
    assert!(c.sticky.is_none());
    assert_eq!(env.count("mic.start"), 0);
    assert_ne!(c.state_kind(), StateKind::Listening);
}

#[test]
fn without_accessibility_the_text_is_copied_and_the_user_told() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(Permissions {
        accessibility: Permission::Denied,
        ..granted()
    });
    env.knobs.borrow_mut().insert = Some(Ok(InsertOutcome::Copied));
    dictate(&mut c, &env, 1);
    assert_eq!(
        env.last_view(),
        Some(View::Notice(Notice::CannotType {
            app: "Notes".into()
        }))
    );
    assert!(!env.log.borrow().records[0].inserted);
    let hidden = env.log.borrow().hidden;
    key(&mut c, &env, KeyEvent::Esc);
    assert!(c.sticky.is_none());
    assert!(env.log.borrow().hidden > hidden);
    assert!(
        !c.quit_requested,
        "dismissing a notice never quits the agent"
    );
    assert!(c.handle(Input::Overlay(OverlayAction::Dismiss)));
}

#[test]
fn an_insert_error_copies_the_text_as_a_fallback() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().insert = Some(Err("boom".into()));
    dictate(&mut c, &env, 1);
    assert!(env.calls().contains(&"copy(\"hello world\")".to_string()));
    assert!(matches!(
        env.last_view(),
        Some(View::Notice(Notice::Message { .. }))
    ));
}

#[test]
fn review_mode_waits_for_fn_or_esc() {
    let (mut c, env) = setup("[behaviour]\nafter = \"review\"\n");
    dictate(&mut c, &env, 1);
    let Some(View::Review {
        raw,
        cleaned,
        fixes,
        shortcut,
        ..
    }) = env.last_view()
    else {
        panic!("not review: {:?}", env.last_view());
    };
    assert_eq!(
        (raw.as_str(), cleaned.as_str()),
        ("um hello world", "hello world")
    );
    assert_eq!((fixes, shortcut.as_str()), (1, default_label().as_str()));
    assert_eq!(env.count("insert"), 0);
    assert_eq!(env.log.borrow().records.len(), 1);
    assert!(!env.log.borrow().records[0].inserted);

    c.handle(Input::Overlay(OverlayAction::Copy));
    assert!(env.calls().contains(&"copy(\"hello world\")".to_string()));
    assert!(matches!(
        env.last_view(),
        Some(View::Review { copied: true, .. })
    ));

    key(&mut c, &env, KeyEvent::FnDown);
    assert!(
        env.calls()
            .contains(&"insert(\"hello world\", Some(77))".to_string())
    );
    assert_eq!(env.log.borrow().marked, [1]);
    assert_eq!(env.log.borrow().records.len(), 1, "same dictation, updated");
}

#[test]
fn dismissing_a_review_inserts_nothing() {
    let (mut c, env) = setup("[behaviour]\nafter = \"review\"\n");
    dictate(&mut c, &env, 1);
    c.handle(Input::Overlay(OverlayAction::Dismiss));
    assert_eq!(env.count("insert"), 0);
    assert_eq!(c.state_kind(), StateKind::Idle);
    assert!(env.log.borrow().hidden >= 1);
}

#[test]
fn review_insert_button_inserts() {
    let (mut c, env) = setup("[behaviour]\nafter = \"review\"\n");
    dictate(&mut c, &env, 1);
    c.handle(Input::Overlay(OverlayAction::Insert));
    assert_eq!(env.count("insert"), 1);
}

#[test]
fn a_missing_speech_model_says_so_instead_of_failing_silently() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().speech = false;
    env.advance(2_100);
    c.tick();
    assert_eq!(env.last_menu().icon, crate::menu::IconState::NeedsYou);
    key(&mut c, &env, KeyEvent::FnDown);
    assert!(matches!(
        env.last_view(),
        Some(View::Notice(Notice::Message { .. }))
    ));
    assert_eq!(env.count("mic.start"), 0);

    c.handle(Input::Menu(MenuAction::DownloadModel));
    c.handle(Input::Menu(MenuAction::DownloadModel));
    assert_eq!(env.log.borrow().downloads, 1);
    c.handle(Input::Download(Download::Progress(40)));
    let menu = env.last_menu();
    let Entry::Item { label, .. } = &menu.entries[0] else {
        panic!()
    };
    assert!(label.contains("40%"), "{label}");

    env.knobs.borrow_mut().speech = true;
    c.handle(Input::Download(Download::Done));
    assert_eq!(env.last_menu().icon, crate::menu::IconState::Ready);
}

#[test]
fn the_worker_dying_mid_session_ends_in_an_error() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 1 });
    worker(&mut c, &env, WorkerEvent::Exited);
    assert!(matches!(
        env.last_view(),
        Some(View::Notice(Notice::Message { .. }))
    ));
    assert!(env.calls().contains(&"mic.stop".to_string()));
}

#[test]
fn engine_load_failures_are_fatal_but_cleanup_load_failures_are_not() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    worker(
        &mut c,
        &env,
        WorkerEvent::Error {
            kind: WorkerErrorKind::ModelLoad,
            message: "cannot load /models/c.gguf".into(),
        },
    );
    assert!(matches!(c.machine.state(), State::Listening { .. }));
    worker(
        &mut c,
        &env,
        WorkerEvent::Error {
            kind: WorkerErrorKind::ModelLoad,
            message: "could not load engine `moonshine-base`: bad".into(),
        },
    );
    assert!(matches!(c.machine.state(), State::Error { .. }));
}

#[test]
fn a_dead_worker_is_respawned_on_the_next_key_down() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    worker(&mut c, &env, WorkerEvent::Exited);
    env.knobs.borrow_mut().alive = false;
    env.advance(6_000);
    c.tick();
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(env.count("worker.ensure(cold=true)"), 2);
    assert!(listening_view(&env.last_view()).0, "warming again");
}

#[test]
fn a_warm_worker_gets_the_session_at_once() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    env.advance(6_000);
    c.tick();
    let before = env.count("worker.start");
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(env.count("worker.start"), before + 1);
    assert!(
        !listening_view(&env.last_view()).0,
        "no getting-ready chip when warm"
    );
}

#[test]
fn pause_ignores_fn_and_resume_restores_it() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::TogglePause));
    let menu = env.last_menu();
    let labels: Vec<_> = menu
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::Item { label, .. } => Some(label.as_str()),
            Entry::Submenu { .. } | Entry::Separator => None,
        })
        .collect();
    assert_eq!(labels[0], "Hark is paused");
    assert!(labels.contains(&"Resume Hark"));
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(env.count("mic.start"), 0);
    c.handle(Input::Menu(MenuAction::TogglePause));
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(env.count("mic.start"), 1);
}

#[test]
fn shortcut_key_change_rearms_the_tap() {
    let (mut c, env) = setup("[shortcut]\nkey = \"right_option\"\n");
    assert_eq!(env.log.borrow().shortcuts, ["right_option"]);
    let same = Config::parse("[shortcut]\nkey = \"right_option\"\nmode = \"toggle\"\n");
    c.handle(Input::Config(Ok(Box::new(same.unwrap()))));
    assert_eq!(env.log.borrow().shortcuts.len(), 1);
    let next = Config::parse("[shortcut]\nkey = \"ctrl+option+space\"\n").unwrap();
    c.handle(Input::Config(Ok(Box::new(next))));
    assert_eq!(
        env.log.borrow().shortcuts,
        ["right_option", "ctrl+option+space"]
    );
}

#[test]
fn config_changes_apply_live() {
    let (mut c, env) = setup("");
    let cfg = Config::parse("[captions]\nsize = 32\n[shortcut]\nmode = \"toggle\"\n").unwrap();
    c.handle(Input::Config(Ok(Box::new(cfg))));
    assert_eq!(env.log.borrow().captions[0].size, 32);
    key(&mut c, &env, KeyEvent::FnDown);
    assert!(matches!(
        env.last_view(),
        Some(View::Listening { toggle: true, .. })
    ));
    c.handle(Input::Config(Err("bad".into())));
    assert!(c.config_error);
}

#[test]
fn the_menu_reports_memory_and_a_warm_worker() {
    let memory = |m: &MenuModel| {
        m.entries
            .iter()
            .find_map(|e| match e {
                Entry::Item { label, .. } if label.starts_with("Using") => Some(label.clone()),
                _ => None,
            })
            .unwrap()
    };
    let (mut c, env) = setup("");
    let first = env.log.borrow().menus[0].clone();
    assert_eq!(
        memory(&first),
        "Using 14 MB \u{b7} models load when you talk"
    );
    dictate(&mut c, &env, 1);
    env.advance(2_100);
    c.tick();
    assert_eq!(
        memory(&env.last_menu()),
        "Using 14 MB \u{b7} 480 MB while talking"
    );
}

#[test]
fn quitting_stops_the_mic_and_the_worker() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    assert!(c.handle(Input::Menu(MenuAction::Quit)), "finishing first");
    assert!(
        !c.handle(Input::Menu(MenuAction::Quit)),
        "a second quit is immediate"
    );
    assert!(env.calls().contains(&"worker.cancel".to_string()));
    assert!(env.calls().contains(&"mic.stop".to_string()));
}

#[test]
fn wait_never_exceeds_the_poll_interval_and_ticks_the_elapsed_clock() {
    let (mut c, env) = setup("");
    assert!(c.wait() <= POLL_EVERY);
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(300);
    c.tick();
    assert!(c.wait() <= Duration::from_secs(1));
    env.advance(1_000);
    c.tick();
    let Some(View::Listening { elapsed, .. }) = env.last_view() else {
        panic!()
    };
    assert_eq!(elapsed, Duration::from_secs(1));
}

#[test]
fn history_can_be_turned_off() {
    let (mut c, env) = setup("[history]\nkeep_days = 0\n");
    dictate(&mut c, &env, 1);
    assert_eq!(env.count("insert"), 1);
    assert!(env.log.borrow().records.is_empty());
}

#[test]
fn a_stored_dictation_tells_the_app_to_refresh_history() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    assert!(
        sent(&env)
            .iter()
            .any(|(_, m)| matches!(m, Message::HistoryChanged))
    );
}

fn app(c: &mut Controller, client: u64, msg: Message) {
    c.handle(Input::App { client, msg });
}

fn sent(env: &Env) -> Vec<(Option<u64>, Message)> {
    env.log.borrow().sent.clone()
}

fn statuses(env: &Env) -> Vec<hark_ipc::Status> {
    sent(env)
        .into_iter()
        .filter_map(|(_, m)| match m {
            Message::Status(s) => Some(s),
            _ => None,
        })
        .collect()
}

#[test]
fn subscribe_replies_with_status_to_that_client_only() {
    let (mut c, env) = setup("");
    app(&mut c, 7, Message::Subscribe);
    assert_eq!(env.count("bus.subscribe(7)"), 1);
    let (to, msg) = sent(&env).into_iter().find(|(to, _)| to.is_some()).unwrap();
    assert_eq!(to, Some(7));
    let Message::Status(s) = msg else {
        panic!("not status")
    };
    assert!(s.model_ready && !s.paused && s.hotkey_ok);
    assert_eq!(s.memory.agent_mb, Some(14));
    assert_eq!(s.permissions.microphone, hark_ipc::PermissionState::Granted);
}

#[test]
fn status_is_pushed_when_a_field_changes_and_not_otherwise() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::TogglePause));
    assert!(statuses(&env).last().unwrap().paused);
    let n = statuses(&env).len();
    c.tick();
    assert_eq!(statuses(&env).len(), n);
    env.knobs.borrow_mut().speech = false;
    env.advance(2100);
    c.tick();
    assert!(!statuses(&env).last().unwrap().model_ready);
}

#[test]
fn caption_state_and_inserted_events_are_published() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    let events: Vec<AppEvent> = sent(&env)
        .into_iter()
        .filter_map(|(_, m)| match m {
            Message::Event(e) => Some(e),
            _ => None,
        })
        .collect();
    assert!(events.contains(&AppEvent::Caption {
        text: "hello world".into(),
        stable_words: 1
    }));
    assert!(events.iter().any(|e| matches!(
        e,
        AppEvent::StateChanged {
            state: StateKind::Listening
        }
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        AppEvent::Inserted { app: Some(a), .. } if a == "Notes"
    )));
}

#[test]
fn permission_requests_and_panes_reach_the_host() {
    let (mut c, env) = setup("");
    app(
        &mut c,
        1,
        Message::RequestPermission {
            kind: hark_ipc::PermissionKind::Microphone,
        },
    );
    assert_eq!(env.count("request_microphone"), 1);
    app(
        &mut c,
        1,
        Message::OpenSystemSettings {
            pane: hark_ipc::SettingsPane::Keyboard,
        },
    );
    assert_eq!(env.log.borrow().panes, vec![Pane::Keyboard]);
}

#[test]
fn test_dictation_runs_a_session_for_the_frontmost_app() {
    let (mut c, env) = setup("");
    app(
        &mut c,
        1,
        Message::TestDictation {
            action: hark_ipc::TestAction::Start,
        },
    );
    assert_eq!(c.state_kind(), StateKind::Listening);
    app(
        &mut c,
        1,
        Message::TestDictation {
            action: hark_ipc::TestAction::Stop,
        },
    );
    assert_eq!(c.state_kind(), StateKind::Finishing);
    assert_eq!(env.count("mic.start"), 1);
}

#[test]
fn insert_text_goes_to_the_last_non_hark_app() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::OpenSettingsApp));
    app(
        &mut c,
        1,
        Message::InsertText {
            text: "again".into(),
        },
    );
    assert_eq!(env.count("activate(77)"), 1);
    assert_eq!(env.count("insert(\"again\", Some(77))"), 1);
    assert!(sent(&env).iter().any(|(_, m)| matches!(
        m,
        Message::Event(AppEvent::Inserted { text, .. }) if text == "again"
    )));
}

#[test]
fn insert_text_without_a_target_copies_and_reports() {
    let (mut c, env) = setup("");
    app(&mut c, 1, Message::InsertText { text: "x".into() });
    assert_eq!(env.count("copy(\"x\")"), 1);
    assert!(
        sent(&env)
            .iter()
            .any(|(_, m)| matches!(m, Message::Event(AppEvent::Error { .. })))
    );
}

#[test]
fn menu_pages_navigate_a_running_app_instead_of_relaunching() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::OpenHistory));
    assert_eq!(env.count("settings_app(Some(\"history\"))"), 1);
    env.knobs.borrow_mut().app_connected = true;
    c.handle(Input::Menu(MenuAction::OpenHistory));
    assert_eq!(env.count("bus.navigate(history)"), 2);
    assert_eq!(env.count("settings_app(Some(\"history\"))"), 1);
    assert_eq!(env.count("settings_app(None)"), 1);
}

#[test]
fn first_run_opens_welcome_until_done() {
    let (mut c, env) = setup("");
    c.open_first_run();
    assert_eq!(env.count("settings_app(Some(\"welcome\"))"), 1);
    let (mut c, env) = setup("[behaviour]\nfirst_run_done = true\n");
    c.open_first_run();
    assert_eq!(env.count("settings_app"), 0);
}

fn reload(c: &mut Controller, toml: &str) {
    c.handle(Input::Config(Ok(Box::new(Config::parse(toml).unwrap()))));
}

#[test]
fn login_item_follows_the_config() {
    let (mut c, env) = setup("");
    assert_eq!(env.count("login("), 0);
    reload(&mut c, "[app]\nopen_at_login = false\n");
    assert_eq!(env.calls().last().map(String::as_str), Some("login(false)"));
    reload(&mut c, "[app]\nopen_at_login = false\nstart_sound = true\n");
    assert_eq!(env.count("login("), 1);
    reload(&mut c, "");
    assert_eq!(env.calls().last().map(String::as_str), Some("login(true)"));
}

#[test]
fn startup_reconciles_the_login_item() {
    let (_c, env) = setup("[app]\nopen_at_login = false\n");
    assert_eq!(env.count("login(false)"), 1);
}

#[test]
fn start_sound_plays_once_per_listening_when_on() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(env.count("sound"), 0);
    key(&mut c, &env, KeyEvent::FnUp);
    reload(&mut c, "[app]\nstart_sound = true\n");
    let (mut c2, env2) = setup("[app]\nstart_sound = true\n");
    key(&mut c2, &env2, KeyEvent::FnDown);
    frames(&mut c2, 1, 3);
    assert_eq!(env2.count("sound"), 1);
}

#[test]
fn keep_it_ready_preloads_at_startup_and_on_change() {
    let (mut c, env) = setup("[memory]\nload = \"always\"\n");
    assert_eq!(env.count("worker.ensure"), 1);
    assert_eq!(env.count("worker.preload"), 1);

    let (mut c2, env2) = setup("");
    assert_eq!(env2.count("worker.preload"), 0);
    reload(&mut c2, "[memory]\nload = \"always\"\n");
    assert_eq!(env2.count("worker.preload"), 1);
    reload(
        &mut c2,
        "[memory]\nload = \"on_talk\"\nunload_after_s = 30\n",
    );
    assert_eq!(
        env2.calls().last().map(String::as_str),
        Some("worker.idle_exit(30)")
    );
    c.tick();
}

#[test]
fn unload_after_reaches_a_running_worker() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    reload(&mut c, "[memory]\nunload_after_s = 600\n");
    assert_eq!(
        env.calls().last().map(String::as_str),
        Some("worker.idle_exit(600)")
    );
}

#[test]
fn configured_vad_goes_to_the_worker() {
    let (mut c, env) = setup("[vad]\nthreshold_db = 20\n");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    assert_eq!(env.log.borrow().params[0].vad.threshold_db, 20.0);
}

fn hint(env: &Env) -> Option<String> {
    match env.last_view() {
        Some(View::Hint(t)) => Some(t),
        _ => None,
    }
}

#[test]
fn reopening_the_app_shows_settings_or_the_first_run() {
    let (mut c, env) = setup("");
    c.handle(Input::Reopen);
    assert_eq!(env.count("settings_app(Some(\"welcome\"))"), 1);
    let (mut c, env) = setup("[behaviour]\nfirst_run_done = true\n");
    c.handle(Input::Reopen);
    assert_eq!(env.count("settings_app(Some(\"settings\"))"), 1);
}

fn only_perms(mic: Permission, ax: Permission) -> Permissions {
    Permissions {
        microphone: mic,
        accessibility: ax,
    }
}

#[test]
fn pressing_the_shortcut_while_paused_shows_a_hint_and_a_dimmed_icon() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::TogglePause));
    assert_eq!(env.last_menu().icon, crate::menu::IconState::Paused);
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(
        hint(&env).as_deref(),
        Some("Hark is paused \u{b7} Resume from the menu")
    );
    assert_eq!(env.count("mic.start"), 0);
    c.handle(Input::Overlay(OverlayAction::Expired));
    assert_eq!(c.last_view, None);
    assert!(c.hint.is_none());
}

#[test]
fn a_hint_clears_itself_without_the_overlay() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::TogglePause));
    key(&mut c, &env, KeyEvent::FnDown);
    assert!(c.wait() <= HINT_HOLD);
    env.advance(3_100);
    c.tick();
    assert!(c.hint.is_none());
    assert!(env.log.borrow().hidden > 0);
}

#[test]
fn secure_input_shows_in_the_menu_and_stops_a_dictation_in_progress() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().secure = Some(hark_platform::SecureInput {
        owner: Some("1Password".into()),
    });
    env.advance(1_100);
    c.tick();
    let menu = env.last_menu();
    assert_eq!(menu.icon, crate::menu::IconState::NeedsYou);
    let Entry::Item { label, .. } = &menu.entries[0] else {
        panic!()
    };
    assert!(
        label.starts_with("Secure input is on (1Password)"),
        "{label}"
    );
    env.knobs.borrow_mut().secure = None;
    env.advance(1_100);
    c.tick();
    assert_eq!(env.last_menu().icon, crate::menu::IconState::Ready);

    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(c.state_kind(), StateKind::Listening);
    env.knobs.borrow_mut().secure = Some(hark_platform::SecureInput { owner: None });
    env.advance(1_100);
    c.tick();
    assert_ne!(c.state_kind(), StateKind::Listening);
    assert!(hint(&env).unwrap().starts_with("Secure input turned on"));
}

#[test]
fn an_external_download_shows_as_downloading_without_a_second_one() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().speech = false;
    env.knobs.borrow_mut().downloading = Some(30);
    env.advance(2_100);
    c.tick();
    let menu = env.last_menu();
    let Entry::Item { label, .. } = &menu.entries[0] else {
        panic!()
    };
    assert!(
        label.contains("Downloading") && label.contains("30%"),
        "{label}"
    );
    c.handle(Input::Menu(MenuAction::DownloadModel));
    assert_eq!(env.log.borrow().downloads, 0);
    key(&mut c, &env, KeyEvent::FnDown);
    let Some(View::Notice(Notice::Message { title, .. })) = env.last_view() else {
        panic!()
    };
    assert_eq!(title, "The speech model is still downloading");

    env.knobs.borrow_mut().downloading = None;
    env.advance(2_100);
    c.tick();
    assert_eq!(env.last_menu().icon, crate::menu::IconState::NeedsYou);
    env.knobs.borrow_mut().speech = true;
    env.advance(2_100);
    c.tick();
    assert_eq!(env.last_menu().icon, crate::menu::IconState::Ready);
}

#[test]
fn a_model_that_fails_to_load_offers_settings_and_the_log() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    worker(
        &mut c,
        &env,
        WorkerEvent::Error {
            kind: WorkerErrorKind::ModelLoad,
            message: "could not load engine `moonshine-base`: bad".into(),
        },
    );
    let Some(View::Notice(Notice::Problem { body, actions, .. })) = env.last_view() else {
        panic!("{:?}", env.last_view())
    };
    assert!(
        body.contains(&format!("Hold {} to try again", default_label())),
        "{body}"
    );
    assert_eq!(
        actions,
        [NoticeAction::OpenHarkSettings, NoticeAction::ShowLog]
    );
    c.handle(Input::Overlay(OverlayAction::ShowLog));
    assert_eq!(env.count("open_logs"), 1);
    c.handle(Input::Overlay(OverlayAction::OpenHarkSettings));
    assert!(env.calls().iter().any(|c| c.starts_with("settings_app")));
    assert!(c.sticky.is_none());
}

fn default_label() -> String {
    hark_core::shortcut::Shortcut::parse(hark_core::shortcut::DEFAULT_KEY)
        .unwrap()
        .label()
}

#[test]
fn notices_name_the_configured_shortcut_and_mode() {
    let (mut c, env) = setup("[shortcut]\nkey = \"right_option\"\nmode = \"toggle\"\n");
    env.knobs.borrow_mut().speech = false;
    env.advance(2_100);
    c.tick();
    key(&mut c, &env, KeyEvent::FnDown);
    let Some(View::Notice(Notice::Message { body, .. })) = env.last_view() else {
        panic!()
    };
    let right = hark_core::shortcut::Shortcut::parse("right_option")
        .unwrap()
        .label();
    assert!(body.contains(&format!("tap {right} again")), "{body}");
    let Entry::Item { label, .. } = &env.last_menu().entries[0] else {
        panic!()
    };
    assert_eq!(label, "Hark needs a speech model");
}

#[test]
fn copy_failure_and_undo_failure_are_reported() {
    let (mut c, env) = setup("[behaviour]\nafter = \"review\"\n");
    dictate(&mut c, &env, 1);
    env.knobs.borrow_mut().copy_fails = true;
    c.handle(Input::Overlay(OverlayAction::Copy));
    assert_eq!(hint(&env).as_deref(), Some("Couldn't copy"));

    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    env.knobs.borrow_mut().undo_fails = true;
    c.handle(Input::Overlay(OverlayAction::Undo));
    assert_eq!(
        hint(&env).as_deref(),
        Some("Couldn't undo \u{2014} you switched apps")
    );
}

fn inserted_note(env: &Env) -> Option<String> {
    match env.last_view() {
        Some(View::Inserted { note, .. }) => note,
        other => panic!("not inserted: {other:?}"),
    }
}

#[test]
fn skipped_cleanup_is_explained_once_per_run() {
    let (mut c, env) = setup("[cleanup]\nbackend = \"llama\"\n");
    dictate(&mut c, &env, 1);
    let note = inserted_note(&env).unwrap();
    assert!(
        note.starts_with("Clean-up isn't ready \u{2014} inserted as heard."),
        "{note}"
    );
    assert!(note.contains("isn't downloaded"));

    env.advance(6_000);
    c.tick();
    c.handle(Input::Overlay(OverlayAction::Expired));
    dictate(&mut c, &env, 2);
    assert_eq!(
        inserted_note(&env),
        None,
        "only the first dictation says so"
    );
}

#[test]
fn a_cleanup_worker_error_is_explained() {
    let (mut c, env) = setup("[cleanup]\nbackend = \"llama\"\n");
    env.knobs.borrow_mut().cleanup = true;
    c.poll();
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 1 });
    worker(
        &mut c,
        &env,
        WorkerEvent::Error {
            kind: WorkerErrorKind::Cleanup,
            message: "decode failed".into(),
        },
    );
    key(&mut c, &env, KeyEvent::FnUp);
    c.handle(Input::MicClosed { session: 1 });
    worker(
        &mut c,
        &env,
        WorkerEvent::Segment(segment("um hello", "hello")),
    );
    worker(&mut c, &env, WorkerEvent::SessionDone);
    assert!(inserted_note(&env).unwrap().contains("hit an error"));
}

#[test]
fn a_failed_login_item_change_is_written_back() {
    let (mut c, env) = setup("[app]\nopen_at_login = false\n");
    env.knobs.borrow_mut().login = false;
    env.knobs.borrow_mut().login_fails = true;
    reload(&mut c, "[app]\nopen_at_login = true\n");
    assert_eq!(env.count("write_config(app.open_at_login=false)"), 1);
    assert!(!c.cfg.app.open_at_login);
    let before = env.count("login(");
    reload(&mut c, "[app]\nopen_at_login = false\n");
    assert_eq!(
        env.count("login("),
        before,
        "no retry once the file is back in sync"
    );
}

#[test]
fn a_grant_made_in_system_settings_reaches_the_app_within_two_seconds() {
    use Permission::{Denied, Granted};
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(only_perms(Granted, Denied));
    env.advance(2100);
    c.tick();
    let s = statuses(&env);
    assert_eq!(
        s.last().unwrap().permissions.accessibility,
        hark_ipc::PermissionState::Denied
    );
    env.knobs.borrow_mut().perms = Some(granted());
    env.advance(1000);
    c.tick();
    let s = statuses(&env);
    let last = s.last().unwrap();
    assert_eq!(
        last.permissions.accessibility,
        hark_ipc::PermissionState::Granted
    );
}

#[test]
fn a_revoked_grant_shows_up_too() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(only_perms(Permission::Granted, Permission::Denied));
    env.advance(2100);
    c.tick();
    assert_eq!(
        statuses(&env).last().unwrap().permissions.accessibility,
        hark_ipc::PermissionState::Denied
    );
}

#[test]
fn the_tap_is_retried_every_second_while_a_permission_is_missing() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(only_perms(Permission::Granted, Permission::Denied));
    env.advance(2100);
    c.tick();
    let before = env.log.borrow().tap_checks;
    env.advance(1000);
    c.tick();
    assert_eq!(env.log.borrow().tap_checks, before + 1);
    assert!(c.wait() <= Duration::from_secs(1));
}

#[test]
fn nothing_extra_runs_once_everything_is_allowed() {
    let (mut c, env) = setup("");
    let before = env.log.borrow().tap_checks;
    env.advance(1000);
    c.tick();
    assert_eq!(env.log.borrow().tap_checks, before);
}

#[test]
fn asking_for_status_rechecks_permissions_first() {
    use Permission::{Denied, Granted};
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(only_perms(Granted, Denied));
    app(&mut c, 3, Message::GetStatus);
    let (to, msg) = sent(&env)
        .into_iter()
        .find(|(to, m)| to.is_some() && matches!(m, Message::Status(_)))
        .unwrap();
    assert_eq!(to, Some(3));
    let Message::Status(s) = msg else { panic!() };
    assert_eq!(
        s.permissions.accessibility,
        hark_ipc::PermissionState::Denied
    );
}

fn recorded(env: &Env) -> Vec<(Option<u64>, hark_ipc::RecordOutcome)> {
    sent(env)
        .into_iter()
        .filter_map(|(to, m)| match m {
            Message::ShortcutRecorded { outcome } => Some((to, outcome)),
            _ => None,
        })
        .collect()
}

fn capture(c: &mut Controller, env: &Env, cap: hark_platform::Capture) {
    key(c, env, KeyEvent::Captured(cap));
}

#[test]
fn recording_reports_a_right_modifier_and_stops_the_tap() {
    use hark_core::shortcut::RightModifier;
    let (mut c, env) = setup("");
    app(&mut c, 4, Message::RecordShortcut);
    assert_eq!(env.count("record(true)"), 1);
    capture(
        &mut c,
        &env,
        hark_platform::Capture::Right(RightModifier::Ctrl),
    );
    assert_eq!(
        recorded(&env),
        vec![(
            Some(4),
            hark_ipc::RecordOutcome::Recorded {
                key: "right_ctrl".into()
            }
        )]
    );
    assert_eq!(env.count("record(false)"), 1);
}

#[test]
fn recording_rejects_what_hark_cannot_use() {
    use hark_core::shortcut::{Modifier, Mods};
    let (mut c, env) = setup("");
    app(&mut c, 4, Message::RecordShortcut);
    capture(&mut c, &env, hark_platform::Capture::Left(Modifier::Ctrl));
    assert!(matches!(
        &recorded(&env)[0].1,
        hark_ipc::RecordOutcome::Rejected { reason } if reason.contains("right-hand")
    ));
    app(&mut c, 4, Message::RecordShortcut);
    capture(
        &mut c,
        &env,
        hark_platform::Capture::Chord {
            mods: Mods::default(),
            code: 0,
        },
    );
    assert!(matches!(
        &recorded(&env)[1].1,
        hark_ipc::RecordOutcome::Rejected { .. }
    ));
}

#[test]
fn recording_a_chord_gives_the_canonical_string() {
    use hark_core::shortcut::Mods;
    let (mut c, env) = setup("");
    app(&mut c, 4, Message::RecordShortcut);
    capture(
        &mut c,
        &env,
        hark_platform::Capture::Chord {
            mods: Mods {
                option: true,
                ctrl: true,
                ..Mods::default()
            },
            code: 49,
        },
    );
    assert_eq!(
        recorded(&env)[0].1,
        hark_ipc::RecordOutcome::Recorded {
            key: "ctrl+option+space".into()
        }
    );
}

#[test]
fn esc_cancel_timeout_and_a_missing_tap_end_recording() {
    let (mut c, env) = setup("");
    app(&mut c, 4, Message::RecordShortcut);
    capture(&mut c, &env, hark_platform::Capture::Escape);
    assert_eq!(recorded(&env)[0].1, hark_ipc::RecordOutcome::Cancelled);

    app(&mut c, 4, Message::RecordShortcut);
    app(&mut c, 4, Message::CancelRecordShortcut);
    assert_eq!(recorded(&env)[1].1, hark_ipc::RecordOutcome::Cancelled);

    app(&mut c, 4, Message::RecordShortcut);
    env.advance(15_100);
    c.tick();
    assert_eq!(recorded(&env)[2].1, hark_ipc::RecordOutcome::TimedOut);
    assert_eq!(env.count("record(false)"), 3);

    env.knobs.borrow_mut().no_tap = true;
    app(&mut c, 5, Message::RecordShortcut);
    assert!(matches!(
        recorded(&env)[3],
        (Some(5), hark_ipc::RecordOutcome::Unavailable { .. })
    ));
}

#[test]
fn dictation_keys_are_ignored_while_recording() {
    let (mut c, env) = setup("");
    app(&mut c, 4, Message::RecordShortcut);
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(c.state_kind(), StateKind::Idle);
    assert_eq!(env.count("mic.start"), 0);
}

#[test]
fn a_denied_accessibility_notice_names_the_app_and_refreshes_the_cache() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().perms = Some(only_perms(Permission::Granted, Permission::Denied));
    env.knobs.borrow_mut().insert = Some(Ok(InsertOutcome::Copied));
    dictate(&mut c, &env, 1);
    assert_eq!(c.perms.accessibility, Permission::Denied);
    assert_eq!(
        statuses(&env).last().unwrap().permissions.accessibility,
        hark_ipc::PermissionState::Denied
    );
}

#[test]
fn quitting_mid_dictation_saves_it_to_history_without_inserting() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    frames(&mut c, 1, 2);
    env.advance(250);
    c.tick();
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 1 });
    assert!(c.handle(Input::Quit), "waits for the transcription");
    c.handle(Input::MicClosed { session: 1 });
    worker(
        &mut c,
        &env,
        WorkerEvent::Segment(segment("um hello", "hello")),
    );
    let alive = c.handle(Input::Worker {
        worker: env.knobs.borrow().worker_id,
        event: WorkerEvent::SessionDone,
    });
    assert!(!alive);
    assert_eq!(env.count("insert"), 0);
    let log = env.log.borrow();
    assert_eq!(log.records.len(), 1);
    assert!(!log.records[0].inserted);
}

#[test]
fn quit_gives_up_waiting_after_a_few_seconds() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(250);
    c.tick();
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 1 });
    assert!(c.handle(Input::Quit));
    env.advance(3_100);
    c.tick();
    assert!(c.quit_requested);
    assert!(env.calls().contains(&"worker.cancel".to_string()));
}

#[test]
fn no_focused_text_field_keeps_the_text_on_the_clipboard_and_says_so() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().insert = Some(Ok(InsertOutcome::NoField));
    dictate(&mut c, &env, 1);
    assert_eq!(
        env.last_view(),
        Some(View::Notice(Notice::Message {
            title: "Copied to clipboard".into(),
            body: "No text field was selected in Notes. Paste with \u{2318}V.".into(),
        }))
    );
    assert!(!env.log.borrow().records[0].inserted);
    assert!(
        !sent(&env)
            .iter()
            .any(|(_, m)| matches!(m, Message::Event(AppEvent::Inserted { .. })))
    );
    assert_eq!(env.count("undo"), 0);
}

#[test]
fn insert_again_without_a_text_field_reports_an_error() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::OpenSettingsApp));
    env.knobs.borrow_mut().insert = Some(Ok(InsertOutcome::NoField));
    app(&mut c, 1, Message::InsertText { text: "x".into() });
    assert!(sent(&env).iter().any(|(_, m)| matches!(
        m,
        Message::Event(AppEvent::Error { message, .. }) if message.contains("No text field")
    )));
}

fn release(version: &str) -> hark_update::Release {
    let asset = |name: &str| hark_update::Asset {
        name: name.into(),
        url: format!("https://github.com/x/{name}"),
        size: 10,
    };
    hark_update::Release {
        version: hark_update::Version::parse(version).unwrap(),
        url: format!("https://github.com/dewanshDT/hark/releases/tag/v{version}"),
        notes: "- faster".into(),
        published_at: None,
        zip: asset("Hark.zip"),
        sha256: asset("Hark.zip.sha256"),
    }
}

fn update_state(env: &Env) -> UpdateState {
    sent(env)
        .into_iter()
        .rev()
        .find_map(|(_, m)| match m {
            Message::UpdateStatus(i) => Some(i.state),
            _ => None,
        })
        .expect("no update status sent")
}

fn job(env: &Env) -> u64 {
    env.log.borrow().update_job
}

fn checked(c: &mut Controller, env: &Env, result: Result<CheckResult, String>) {
    let job = job(env);
    c.handle(Input::Update(UpdateEvent::Checked {
        job,
        at_ms: 1_000,
        result,
    }));
}

fn available(c: &mut Controller, env: &Env) {
    app(c, 1, Message::CheckForUpdates);
    checked(
        c,
        env,
        Ok(CheckResult::Available(Box::new(release("9.9.0")))),
    );
}

fn downloaded(c: &mut Controller, env: &Env) {
    available(c, env);
    app(c, 1, Message::DownloadUpdate);
    let job = job(env);
    c.handle(Input::Update(UpdateEvent::Downloaded {
        job,
        result: Ok(PathBuf::from("/cache/Hark.zip")),
    }));
}

#[test]
fn a_manual_check_reports_up_to_date_with_the_time() {
    let (mut c, env) = setup("");
    app(&mut c, 1, Message::CheckForUpdates);
    assert_eq!(env.count("update.check("), 1);
    assert_eq!(update_state(&env), UpdateState::Checking);
    checked(&mut c, &env, Ok(CheckResult::UpToDate));
    assert_eq!(
        update_state(&env),
        UpdateState::UpToDate {
            checked_at_ms: 1_000
        }
    );
}

#[test]
fn an_available_update_shows_in_the_status_and_the_menu() {
    let (mut c, env) = setup("");
    available(&mut c, &env);
    assert_eq!(
        update_state(&env),
        UpdateState::Available {
            version: "9.9.0".into(),
            notes: "- faster".into(),
            url: "https://github.com/dewanshDT/hark/releases/tag/v9.9.0".into(),
        }
    );
    let labels: Vec<_> = env
        .last_menu()
        .entries
        .into_iter()
        .filter_map(|e| match e {
            Entry::Item { label, .. } => Some(label),
            Entry::Submenu { .. } | Entry::Separator => None,
        })
        .collect();
    assert!(labels.contains(&"Hark 9.9.0 is available \u{2014} Update\u{2026}".to_owned()));
}

#[test]
fn subscribing_sends_the_update_status_after_the_status() {
    let (mut c, env) = setup("");
    app(&mut c, 7, Message::Subscribe);
    let to_client: Vec<_> = sent(&env)
        .into_iter()
        .filter(|(who, _)| *who == Some(7))
        .map(|(_, m)| m)
        .collect();
    assert!(matches!(to_client[0], Message::Status(_)));
    assert!(
        matches!(&to_client[1], Message::UpdateStatus(i) if i.state == UpdateState::Idle
        && i.current == env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn a_failed_manual_check_shows_the_reason_and_can_be_retried() {
    let (mut c, env) = setup("");
    app(&mut c, 1, Message::CheckForUpdates);
    checked(&mut c, &env, Err("couldn't reach GitHub".into()));
    assert_eq!(
        update_state(&env),
        UpdateState::Failed {
            reason: "couldn't reach GitHub".into()
        }
    );
    app(&mut c, 1, Message::CheckForUpdates);
    assert_eq!(env.count("update.check("), 2);
}

#[test]
fn download_progress_then_ready() {
    let (mut c, env) = setup("");
    available(&mut c, &env);
    app(&mut c, 1, Message::DownloadUpdate);
    assert_eq!(env.count("update.download(9.9.0)"), 1);
    assert_eq!(update_state(&env), UpdateState::Downloading { pct: 0 });
    let job = job(&env);
    c.handle(Input::Update(UpdateEvent::Progress { job, pct: 40 }));
    assert_eq!(update_state(&env), UpdateState::Downloading { pct: 40 });
    c.handle(Input::Update(UpdateEvent::Downloaded {
        job,
        result: Ok(PathBuf::from("/cache/Hark.zip")),
    }));
    assert_eq!(
        update_state(&env),
        UpdateState::Ready {
            version: "9.9.0".into()
        }
    );
}

#[test]
fn a_failed_download_reports_the_reason() {
    let (mut c, env) = setup("");
    available(&mut c, &env);
    app(&mut c, 1, Message::DownloadUpdate);
    let job = job(&env);
    c.handle(Input::Update(UpdateEvent::Downloaded {
        job,
        result: Err("the download is corrupt".into()),
    }));
    assert_eq!(
        update_state(&env),
        UpdateState::Failed {
            reason: "the download is corrupt".into()
        }
    );
}

#[test]
fn cancelling_returns_to_available_and_ignores_the_stale_result() {
    let (mut c, env) = setup("");
    available(&mut c, &env);
    app(&mut c, 1, Message::DownloadUpdate);
    let old = job(&env);
    app(&mut c, 1, Message::CancelUpdate);
    assert_eq!(env.count("update.cancel"), 1);
    assert!(matches!(update_state(&env), UpdateState::Available { .. }));
    app(&mut c, 1, Message::DownloadUpdate);
    c.handle(Input::Update(UpdateEvent::Downloaded {
        job: old,
        result: Err("download cancelled".into()),
    }));
    assert_eq!(update_state(&env), UpdateState::Downloading { pct: 0 });
}

#[test]
fn installing_runs_the_bundled_installer_on_the_zip() {
    let (mut c, env) = setup("");
    downloaded(&mut c, &env);
    app(&mut c, 1, Message::InstallUpdate);
    assert_eq!(env.count("update.install(/cache/Hark.zip)"), 1);
    assert_eq!(update_state(&env), UpdateState::Installing);
}

#[test]
fn installing_needs_the_signing_identity() {
    let (mut c, env) = setup("");
    downloaded(&mut c, &env);
    env.knobs.borrow_mut().no_identity = true;
    app(&mut c, 1, Message::InstallUpdate);
    assert_eq!(env.count("update.install("), 0);
    assert!(
        matches!(update_state(&env), UpdateState::Failed { reason } if reason.contains("install command"))
    );
}

#[test]
fn an_installer_that_cannot_start_fails_the_update() {
    let (mut c, env) = setup("");
    downloaded(&mut c, &env);
    env.knobs.borrow_mut().install_fails = true;
    app(&mut c, 1, Message::InstallUpdate);
    assert!(
        matches!(update_state(&env), UpdateState::Failed { reason } if reason.contains("no installer"))
    );
}

#[test]
fn an_installer_that_exits_while_hark_lives_means_failure() {
    let (mut c, env) = setup("");
    downloaded(&mut c, &env);
    app(&mut c, 1, Message::InstallUpdate);
    env.knobs.borrow_mut().installer_exited = Some(false);
    env.advance(2_100);
    c.tick();
    assert!(
        matches!(update_state(&env), UpdateState::Failed { reason } if reason.contains("update.log"))
    );
}

#[test]
fn installing_waits_for_a_dictation_to_finish() {
    let (mut c, env) = setup("");
    downloaded(&mut c, &env);
    key(&mut c, &env, KeyEvent::FnDown);
    app(&mut c, 1, Message::InstallUpdate);
    assert_eq!(env.count("update.install("), 0);
    assert!(matches!(update_state(&env), UpdateState::Failed { .. }));
}

#[test]
fn the_first_automatic_check_comes_after_a_minute() {
    let (mut c, env) = setup("");
    env.advance(30_000);
    c.tick();
    assert_eq!(env.count("update.check("), 0);
    env.advance(31_000);
    c.tick();
    assert_eq!(env.count("update.check("), 1);
    checked(&mut c, &env, Ok(CheckResult::UpToDate));
    env.advance(23 * 3_600_000);
    c.tick();
    assert_eq!(env.count("update.check("), 1);
    env.advance(2 * 3_600_000);
    c.tick();
    assert_eq!(env.count("update.check("), 2);
}

#[test]
fn automatic_checks_obey_the_setting() {
    let (mut c, env) = setup("[updates]\nauto_check = false\n");
    env.advance(120_000);
    c.tick();
    assert_eq!(env.count("update.check("), 0);
}

#[test]
fn automatic_checks_wait_for_a_dictation_to_end() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    env.advance(61_000);
    c.tick();
    assert_eq!(env.count("update.check("), 0);
}

#[test]
fn a_failed_automatic_check_is_silent() {
    let (mut c, env) = setup("");
    env.advance(61_000);
    c.tick();
    assert_eq!(env.count("update.check("), 1);
    checked(&mut c, &env, Err("offline".into()));
    assert_eq!(update_state(&env), UpdateState::Idle);
}

#[test]
fn the_menu_check_runs_a_check_and_opens_about() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::CheckForUpdates));
    assert_eq!(env.count("update.check("), 1);
    assert_eq!(env.count("bus.navigate(about)"), 1);
    assert_eq!(env.count("settings_app(Some(\"about\"))"), 1);
}

#[test]
fn the_menu_update_line_opens_about() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::OpenUpdate));
    assert_eq!(env.count("settings_app(Some(\"about\"))"), 1);
}

#[test]
fn reopening_after_an_update_shows_about() {
    let (mut c, env) = setup("[behaviour]\nfirst_run_done = true\n");
    env.knobs.borrow_mut().after_update = true;
    c.handle(Input::Reopen);
    assert_eq!(env.count("settings_app(Some(\"about\"))"), 1);
    c.handle(Input::Reopen);
    assert_eq!(env.count("settings_app(Some(\"settings\"))"), 1);
}

fn loud(c: &mut Controller, session: u64, n: usize) {
    for _ in 0..n {
        c.handle(Input::Audio {
            session,
            samples: vec![0.1; 480],
        });
    }
}

fn levels_of(v: Option<View>) -> [u8; 5] {
    match v {
        Some(View::Listening { levels, .. }) => levels,
        other => panic!("not listening: {other:?}"),
    }
}

#[test]
fn listening_view_carries_the_mic_level_and_silence_adds_no_repaints() {
    let (mut c, env) = setup("");
    key(&mut c, &env, KeyEvent::FnDown);
    frames(&mut c, 1, 40);
    assert_eq!(levels_of(env.last_view()), [0; 5]);
    let shown = env.log.borrow().shown.len();
    frames(&mut c, 1, 40);
    assert_eq!(
        env.log.borrow().shown.len(),
        shown,
        "silence repaints nothing"
    );
    loud(&mut c, 1, 40);
    assert!(levels_of(env.last_view()).iter().all(|l| *l > 0));
    assert!(env.log.borrow().shown.len() > shown);
}

#[test]
fn compact_captions_do_not_repaint_for_level() {
    let (mut c, env) = setup("[captions]\nposition = \"compact\"\n");
    key(&mut c, &env, KeyEvent::FnDown);
    frames(&mut c, 1, 2);
    let shown = env.log.borrow().shown.len();
    loud(&mut c, 1, 40);
    assert_eq!(env.log.borrow().shown.len(), shown);
    assert_eq!(levels_of(env.last_view()), [0; 5]);
}

fn past(env: &Env, texts: &[&str]) {
    env.log.borrow_mut().past = texts
        .iter()
        .enumerate()
        .map(|(i, t)| Past {
            id: 100 + i as u64,
            text: (*t).into(),
            raw: format!("raw {t}"),
        })
        .collect();
}

fn run(c: &mut Controller, command: Command) {
    c.handle(Input::Menu(MenuAction::Run(command)));
}

fn row_enabled(menu: &MenuModel, wanted: &str) -> bool {
    menu.entries
        .iter()
        .find_map(|e| match e {
            Entry::Item { label, enabled, .. } | Entry::Submenu { label, enabled, .. }
                if label == wanted =>
            {
                Some(*enabled)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no row {wanted}"))
}

#[test]
fn start_and_finish_from_the_menu_run_a_whole_dictation() {
    let (mut c, env) = setup("");
    assert!(row_enabled(&env.last_menu(), "Start dictation"));
    run(&mut c, Command::StartDictation);
    assert_eq!(env.count("mic.start(1)"), 1);
    assert!(matches!(env.last_view(), Some(View::Listening { .. })));
    let menu = env.last_menu();
    assert!(row_enabled(&menu, "Finish"));
    assert!(row_enabled(&menu, "Cancel, keep nothing"));
    run(&mut c, Command::StartDictation);
    assert_eq!(env.count("mic.start"), 1, "already listening");
    frames(&mut c, 1, 2);
    env.advance(250);
    c.tick();
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 300 });
    run(&mut c, Command::Finish);
    c.handle(Input::MicClosed { session: 1 });
    worker(
        &mut c,
        &env,
        WorkerEvent::Segment(segment("um hello world", "hello world")),
    );
    worker(&mut c, &env, WorkerEvent::SessionDone);
    assert!(
        env.calls()
            .contains(&"insert(\"hello world\", Some(77))".to_string())
    );
}

#[test]
fn finish_from_the_menu_stops_a_toggle_session_too() {
    let (mut c, env) = setup("[shortcut]\nmode = \"toggle\"\n");
    run(&mut c, Command::StartDictation);
    frames(&mut c, 1, 2);
    run(&mut c, Command::Finish);
    assert_eq!(env.count("mic.stop"), 1);
}

#[test]
fn cancel_from_the_menu_keeps_nothing() {
    let (mut c, env) = setup("");
    run(&mut c, Command::StartDictation);
    frames(&mut c, 1, 2);
    run(&mut c, Command::Cancel);
    assert!(env.count("mic.stop") >= 1);
    assert!(env.log.borrow().records.is_empty());
    assert_eq!(c.state_kind(), StateKind::Cancelled);
}

#[test]
fn the_menu_timer_follows_the_session_clock() {
    let (mut c, env) = setup("");
    run(&mut c, Command::StartDictation);
    env.advance(12_300);
    c.tick();
    assert!(
        matches!(&env.last_menu().entries[0], Entry::Item { label, .. } if label == "Listening \u{b7} 0:12")
    );
}

#[test]
fn start_from_the_menu_respects_pause_and_missing_model() {
    let (mut c, env) = setup("");
    c.handle(Input::Menu(MenuAction::TogglePause));
    assert!(!row_enabled(&env.last_menu(), "Start dictation"));
    run(&mut c, Command::StartDictation);
    assert_eq!(env.count("mic.start"), 0);

    let (mut c, env) = setup("");
    env.knobs.borrow_mut().speech = false;
    c.tick();
    env.advance(31_000);
    c.tick();
    assert!(!row_enabled(&env.last_menu(), "Start dictation"));
    run(&mut c, Command::StartDictation);
    assert_eq!(env.count("mic.start"), 0);
}

#[test]
fn paste_last_inserts_the_newest_entry_with_the_inserted_toast() {
    let (mut c, env) = setup("");
    past(&env, &["newest text", "older text"]);
    c.tick();
    env.advance(31_000);
    c.tick();
    assert!(row_enabled(&env.last_menu(), "Paste last dictation"));
    assert_eq!(env.log.borrow().can_paste.last(), Some(&true));
    key(&mut c, &env, KeyEvent::PasteLast);
    assert!(
        env.calls()
            .contains(&"insert(\"newest text\", Some(77))".to_string())
    );
    assert_eq!(
        env.last_view(),
        Some(View::Inserted {
            app: "Notes".into(),
            raw: "raw newest text".into(),
            cleaned: "newest text".into(),
            note: None,
        })
    );
    let log = env.log.borrow();
    assert!(log.records.is_empty(), "no second history entry");
    assert_eq!(log.marked, [100]);
}

#[test]
fn paste_last_from_the_menu_is_the_same_path_and_esc_undoes_it() {
    let (mut c, env) = setup("");
    past(&env, &["from the menu"]);
    env.advance(31_000);
    c.tick();
    run(&mut c, Command::PasteLast);
    assert_eq!(env.count("insert(\"from the menu\""), 1);
    key(&mut c, &env, KeyEvent::Esc);
    assert_eq!(env.count("undo(77)"), 1);
}

#[test]
fn paste_last_does_nothing_without_history_while_busy_or_paused() {
    let (mut c, env) = setup("");
    assert!(!row_enabled(&env.last_menu(), "Paste last dictation"));
    assert_eq!(env.log.borrow().can_paste.last(), Some(&false));
    key(&mut c, &env, KeyEvent::PasteLast);
    assert_eq!(env.count("insert("), 0);

    past(&env, &["something"]);
    env.advance(31_000);
    c.tick();
    run(&mut c, Command::StartDictation);
    key(&mut c, &env, KeyEvent::PasteLast);
    assert_eq!(env.count("insert("), 0, "not while listening");
    assert_eq!(env.log.borrow().can_paste.last(), Some(&false));
    run(&mut c, Command::Cancel);
    c.handle(Input::Menu(MenuAction::TogglePause));
    key(&mut c, &env, KeyEvent::PasteLast);
    assert_eq!(env.count("insert("), 0, "not while paused");
}

#[test]
fn paste_last_needs_accessibility() {
    let (mut c, env) = setup("");
    past(&env, &["something"]);
    env.knobs.borrow_mut().perms = Some(Permissions {
        accessibility: Permission::Denied,
        ..granted()
    });
    env.advance(31_000);
    c.tick();
    assert!(!row_enabled(&env.last_menu(), "Paste last dictation"));
    assert_eq!(env.log.borrow().can_paste.last(), Some(&false));
}

#[test]
fn a_new_dictation_becomes_the_recent_head() {
    let (mut c, env) = setup("");
    dictate(&mut c, &env, 1);
    past(&env, &["hello world"]);
    env.advance(31_000);
    c.tick();
    let menu = env.last_menu();
    let items = menu
        .entries
        .iter()
        .find_map(|e| match e {
            Entry::Submenu { items, .. } => Some(items.len()),
            _ => None,
        })
        .unwrap();
    assert_eq!(items, 1);
}

#[test]
fn copy_recent_copies_and_says_so() {
    let (mut c, env) = setup("");
    past(&env, &["one", "two", "three"]);
    env.advance(31_000);
    c.tick();
    run(&mut c, Command::CopyRecent(1));
    assert_eq!(env.count("copy(\"two\")"), 1);
    assert_eq!(
        env.last_view(),
        Some(View::Hint("Copied to the clipboard".into()))
    );
    run(&mut c, Command::CopyRecent(9));
    assert_eq!(env.count("copy("), 1);
}

#[test]
fn copy_recent_reports_a_failure() {
    let (mut c, env) = setup("");
    past(&env, &["one"]);
    env.advance(31_000);
    c.tick();
    env.knobs.borrow_mut().copy_fails = true;
    run(&mut c, Command::CopyRecent(0));
    assert_eq!(env.last_view(), Some(View::Hint("Couldn't copy".into())));
}

#[test]
fn toggles_write_the_opposite_value_through_the_config() {
    let (mut c, env) = setup("");
    run(&mut c, Command::ToggleCleanup);
    run(&mut c, Command::ToggleAutoInsert);
    assert_eq!(
        env.calls(),
        [
            "write_config(cleanup.backend=llama)",
            "write_config(behaviour.after=review)"
        ]
    );
    let (mut c, env) = setup("[cleanup]\nbackend = \"llama\"\n[behaviour]\nafter = \"review\"\n");
    run(&mut c, Command::ToggleCleanup);
    run(&mut c, Command::ToggleAutoInsert);
    assert_eq!(
        env.calls(),
        [
            "write_config(cleanup.backend=off)",
            "write_config(behaviour.after=insert)"
        ]
    );
}

#[test]
fn checkmarks_follow_the_reloaded_config() {
    let (mut c, env) = setup("");
    let checks = |menu: &MenuModel| -> Vec<Option<bool>> {
        menu.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item {
                    checked: Some(on), ..
                } => Some(Some(*on)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(checks(&env.last_menu()), [Some(false), Some(true)]);
    reload(
        &mut c,
        "[cleanup]\nbackend = \"llama\"\n[behaviour]\nafter = \"review\"\n",
    );
    assert_eq!(checks(&env.last_menu()), [Some(true), Some(false)]);
}

#[test]
fn a_failed_toggle_says_so_and_republishes_the_menu() {
    let (mut c, env) = setup("");
    env.knobs.borrow_mut().config_write_fails = true;
    let before = env.log.borrow().menus.len();
    run(&mut c, Command::ToggleCleanup);
    assert_eq!(
        env.last_view(),
        Some(View::Hint("Couldn't save that setting".into()))
    );
    assert!(env.log.borrow().menus.len() > before);
}

#[test]
fn the_paste_chord_follows_the_config() {
    let (mut c, env) = setup("");
    assert_eq!(
        env.log.borrow().paste_chords,
        [Some("ctrl+option+v".to_string())]
    );
    reload(&mut c, "[shortcut]\npaste_last = \"off\"\n");
    reload(
        &mut c,
        "[shortcut]\npaste_last = \"off\"\nmode = \"toggle\"\n",
    );
    assert_eq!(
        env.log.borrow().paste_chords,
        [Some("ctrl+option+v".to_string()), None]
    );
    let menu = env.last_menu();
    assert!(menu.entries.iter().any(|e| matches!(
        e,
        Entry::Item { label, accel: None, .. } if label == "Paste last dictation"
    )));
}

fn speech(c: &mut Controller, env: &Env, active: bool) {
    worker(c, env, WorkerEvent::Speech { active });
}

fn listening(toml: &str) -> (Controller, Env) {
    let (mut c, env) = setup(toml);
    key(&mut c, &env, KeyEvent::FnDown);
    frames(&mut c, 1, 2);
    env.advance(250);
    c.tick();
    worker(&mut c, &env, WorkerEvent::Ready { load_ms: 300 });
    (c, env)
}

const TAP_4S: &str = "[shortcut]\nmode = \"toggle\"\nauto_stop_s = 4\n";

fn finished(c: &Controller) -> bool {
    c.state_kind() != StateKind::Listening
}

#[test]
fn auto_stop_waits_for_the_first_speech() {
    let (mut c, env) = listening(TAP_4S);
    env.advance(30_000);
    c.tick();
    assert!(!finished(&c), "silence before any speech never stops");
    speech(&mut c, &env, false);
    env.advance(30_000);
    c.tick();
    assert!(!finished(&c));
}

#[test]
fn auto_stop_finishes_after_silence_like_a_second_tap() {
    let (mut c, env) = listening(TAP_4S);
    speech(&mut c, &env, true);
    env.advance(10_000);
    c.tick();
    assert!(!finished(&c), "still talking");
    speech(&mut c, &env, false);
    env.advance(3_900);
    c.tick();
    assert!(!finished(&c));
    env.advance(200);
    c.tick();
    assert_eq!(c.state_kind(), StateKind::Finishing);
    assert!(c.wait() > Duration::from_millis(100), "timer is spent");
    c.handle(Input::MicClosed { session: 1 });
    assert_eq!(env.count("worker.end"), 1);
    env.advance(10_000);
    c.tick();
    assert_eq!(env.count("worker.end"), 1, "fires once");
}

#[test]
fn speech_resets_the_auto_stop_timer() {
    let (mut c, env) = listening(TAP_4S);
    speech(&mut c, &env, true);
    speech(&mut c, &env, false);
    env.advance(3_000);
    c.tick();
    speech(&mut c, &env, true);
    env.advance(3_000);
    c.tick();
    speech(&mut c, &env, false);
    env.advance(3_000);
    c.tick();
    assert!(!finished(&c));
    env.advance(1_100);
    c.tick();
    assert!(finished(&c));
}

#[test]
fn auto_stop_wakes_the_loop_at_its_deadline() {
    let (mut c, env) = listening(TAP_4S);
    speech(&mut c, &env, true);
    speech(&mut c, &env, false);
    env.advance(3_500);
    assert!(c.wait() <= Duration::from_millis(500));
}

#[test]
fn auto_stop_is_off_in_hold_mode_and_when_zero() {
    for toml in [
        "[shortcut]\nmode = \"hold\"\nauto_stop_s = 4\n",
        "[shortcut]\nmode = \"toggle\"\nauto_stop_s = 0\n",
    ] {
        let (mut c, env) = listening(toml);
        speech(&mut c, &env, true);
        speech(&mut c, &env, false);
        env.advance(60_000);
        c.tick();
        assert!(!finished(&c), "{toml}");
    }
}

#[test]
fn a_manual_tap_or_esc_cancels_the_auto_stop() {
    let (mut c, env) = listening(TAP_4S);
    speech(&mut c, &env, true);
    speech(&mut c, &env, false);
    key(&mut c, &env, KeyEvent::Esc);
    assert!(finished(&c));
    env.advance(10_000);
    c.tick();
    assert_eq!(env.count("worker.end"), 0);

    let (mut c, env) = listening(TAP_4S);
    speech(&mut c, &env, true);
    speech(&mut c, &env, false);
    key(&mut c, &env, KeyEvent::FnDown);
    assert_eq!(c.state_kind(), StateKind::Finishing);
    c.handle(Input::MicClosed { session: 1 });
    env.advance(10_000);
    c.tick();
    assert_eq!(env.count("worker.end"), 1);
}
