//! Wires the real ports to the controller and runs the main thread's event loop.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;

use anyhow::{Context, Result};
use hark_config::Config;
use hark_overlay::Overlay;

use crate::app_server::{NullBus, SocketBus};
use crate::config_watch;
use crate::controller::{Controller, Deps};
use crate::history_sink::StoreHistory;
use crate::host::RealHost;
use crate::mic_port::RealMic;
use crate::model_files::ModelFiles;
use crate::overlay_sink::RealOverlay;
use crate::ports::{AppBus, Clock, Input};
use crate::worker_port::RealWorker;

struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> std::time::Instant {
        std::time::Instant::now()
    }
}

/// Feeds inputs and timers to the controller until it quits.
pub fn run_loop(controller: &mut Controller, rx: &Receiver<Input>) {
    loop {
        match rx.recv_timeout(controller.wait()) {
            Ok(input) => {
                if !controller.handle(input) {
                    return;
                }
                if controller.wait().is_zero() {
                    controller.tick();
                }
            }
            Err(RecvTimeoutError::Timeout) => controller.tick(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(any(target_os = "macos", windows))]
fn tray(tx: &mpsc::Sender<Input>) -> Box<dyn crate::ports::Tray> {
    crate::tray::install(tx.clone());
    Box::new(crate::tray::MacTray)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn tray(_: &mpsc::Sender<Input>) -> Box<dyn crate::ports::Tray> {
    Box::new(crate::tray::NullTray)
}

/// Memory measurement hook: while `HARK_DEBUG_OVERLAY_TRIGGER` names a path, creating that file
/// shows the overlay once. Unset in normal use, so no thread runs.
fn spawn_debug_trigger(handle: &hark_overlay::OverlayHandle) {
    let Some(path) = std::env::var_os("HARK_DEBUG_OVERLAY_TRIGGER") else {
        return;
    };
    let handle = handle.clone();
    let _ = thread::Builder::new()
        .name("hark-debug-trigger".into())
        .spawn(move || {
            loop {
                thread::sleep(std::time::Duration::from_millis(250));
                if std::fs::remove_file(&path).is_ok() {
                    handle.set_view(hark_overlay::View::Hint("Memory check".into()));
                }
            }
        });
}

/// Starts the agent. Blocks on the main thread until Quit.
pub fn run(login: bool) -> Result<()> {
    crate::logging::init();
    crate::logging::install_panic_hook();
    tracing::info!("hark-agent {} starting", env!("CARGO_PKG_VERSION"));
    if crate::launch::hand_off_to_running_agent(login) {
        return Ok(());
    }
    hark_overlay::set_accessory_policy();

    let path = hark_config::config_path().context("cannot locate config.toml")?;
    let (cfg, config_error) = match Config::load_or_create(&path) {
        Ok(cfg) => (cfg, None),
        Err(e) => {
            tracing::warn!("config.toml is invalid, using defaults: {e}");
            (Config::default(), Some(e.to_string()))
        }
    };

    let mut overlay = Overlay::new(cfg.captions.clone()).context("cannot start the overlay")?;
    let handle = overlay.handle();
    let actions = overlay.take_actions().context("overlay actions")?;

    let (tx, rx) = mpsc::channel::<Input>();
    crate::launch::install(&tx);
    #[cfg(windows)]
    if !login && cfg.behaviour.first_run_done {
        let _ = tx.send(Input::Reopen);
    }
    #[cfg(not(windows))]
    let _ = login;
    let (key_tx, key_rx) = mpsc::channel();
    {
        let action_tx = tx.clone();
        thread::Builder::new()
            .name("hark-overlay-actions".into())
            .spawn(move || {
                for action in actions {
                    if action_tx.send(Input::Overlay(action)).is_err() {
                        return;
                    }
                }
            })?;
        let key_fwd = tx.clone();
        thread::Builder::new()
            .name("hark-keys".into())
            .spawn(move || {
                for msg in key_rx {
                    if key_fwd.send(Input::Key(msg)).is_err() {
                        return;
                    }
                }
            })?;
    }
    config_watch::spawn(path.clone(), tx.clone());
    let app_bus: Box<dyn AppBus + Send> = match SocketBus::start(path, tx.clone()) {
        Ok(bus) => Box::new(bus),
        Err(e) => {
            tracing::warn!("Hark Settings cannot connect: {e}");
            Box::new(NullBus)
        }
    };
    let quit = handle.clone();
    spawn_debug_trigger(&handle);
    let worker_tx = tx.clone();
    let tray_tx = tx.clone();
    let controller = thread::Builder::new()
        .name("hark-controller".into())
        .spawn(move || {
            let deps = Deps {
                clock: Box::new(SystemClock),
                mic: Box::new(RealMic::new(worker_tx.clone())),
                worker: Box::new(RealWorker::new(worker_tx.clone())),
                host: Box::new(RealHost::new(key_tx, worker_tx.clone())),
                overlay: Box::new(RealOverlay::new(handle)),
                tray: tray(&tray_tx),
                history: Box::new(StoreHistory::open(&cfg)),
                models: Box::new(ModelFiles::new(worker_tx)),
                app: app_bus,
            };
            let mut controller = Controller::new(deps, cfg);
            controller.open_first_run();
            if let Some(e) = config_error {
                controller.handle(Input::Config(Err(e)));
            }
            run_loop(&mut controller, &rx);
            tracing::info!("controller stopped, quitting the event loop");
            drop(controller);
            quit.quit();
        })?;

    let result = overlay.run().context("the event loop failed");
    tracing::info!("event loop ended: {result:?}");
    let _ = tx.send(Input::Quit);
    let _ = controller.join();
    result
}
