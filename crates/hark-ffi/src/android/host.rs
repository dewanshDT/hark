//! The single session host. Both the JNI exports and frb functions go through it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use hark_session::{Controller, Input, Output};

use super::backend::AndroidBackend;

struct Host {
    controller: Controller,
    loaded: Arc<AtomicBool>,
}

static SESSION_HOST: Mutex<Option<Host>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Host>> {
    SESSION_HOST.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts the host (replacing a running one). `on_event` receives each [`Output`] as JSON, on
/// the host thread.
pub fn start(mut on_event: Box<dyn FnMut(String) + Send>) -> std::io::Result<()> {
    let loaded = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&loaded);
    let sink = move |out: Output| {
        if let Output::State(ui) = &out {
            flag.store(ui.model_loaded, Ordering::Relaxed);
        }
        match serde_json::to_string(&out) {
            Ok(json) => on_event(json),
            Err(e) => tracing::warn!("event not serialisable: {e}"),
        }
    };
    let controller = Controller::spawn(
        Box::new(AndroidBackend::default()),
        Box::new(sink),
        Some(hark_core::fillers::remove_fillers),
    )?;
    let old = lock().replace(Host { controller, loaded });
    drop(old);
    Ok(())
}

/// Queues an input for the host; `false` when it is not running.
pub fn send(input: Input) -> bool {
    match lock().as_ref() {
        Some(h) => {
            h.controller.send(input);
            true
        }
        None => false,
    }
}

/// Stops the host and drops its models.
pub fn shutdown() {
    let old = lock().take();
    drop(old);
}

/// Whether a speech model is in memory right now.
pub fn model_loaded() -> bool {
    lock()
        .as_ref()
        .is_some_and(|h| h.loaded.load(Ordering::Relaxed))
}

/// Drops the models unless a dictation is running.
pub fn unload() -> bool {
    send(Input::Unload)
}
