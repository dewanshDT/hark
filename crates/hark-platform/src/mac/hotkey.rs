use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use core_foundation::base::TCFType;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
use core_graphics::event::{
    CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    EventField,
};

use super::perms::is_trusted;
use crate::keys::{KeyEvent, Recorder, Tracker, is_synthetic};
use crate::{Error, KeyMsg, Result, Shortcut};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
}

pub(crate) struct HotkeyInner {
    stop: Arc<AtomicBool>,
    run_loop: CFRunLoop,
    thread: Option<JoinHandle<()>>,
    tracker: Arc<Mutex<Tracker>>,
    recording: Arc<AtomicBool>,
    recorder: Arc<Mutex<Recorder>>,
}

// CFRunLoopStop is documented as thread safe.
unsafe impl Send for HotkeyInner {}

impl HotkeyInner {
    pub(crate) fn start(
        sender: Sender<KeyMsg>,
        capture_esc: Arc<AtomicBool>,
        shortcut: Shortcut,
    ) -> Result<Self> {
        let tracker = Arc::new(Mutex::new(Tracker::new(shortcut)));
        let thread_tracker = tracker.clone();
        let recording = Arc::new(AtomicBool::new(false));
        let thread_recording = recording.clone();
        let recorder = Arc::new(Mutex::new(Recorder::default()));
        let thread_recorder = recorder.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = channel::<Result<SendLoop>>();
        let thread_stop = stop.clone();
        let thread = std::thread::Builder::new()
            .name("hark-hotkey".into())
            .spawn(move || {
                run(
                    sender,
                    capture_esc,
                    thread_tracker,
                    thread_recording,
                    thread_recorder,
                    thread_stop,
                    ready_tx,
                )
            })
            .map_err(|e| Error::System(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(run_loop)) => Ok(Self {
                stop,
                run_loop: run_loop.0,
                thread: Some(thread),
                tracker,
                recording,
                recorder,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err(Error::System("hotkey thread died".into())),
        }
    }

    pub(crate) fn set_recording(&self, on: bool) {
        *self.recorder.lock().unwrap_or_else(|e| e.into_inner()) = Recorder::default();
        self.recording.store(on, Ordering::SeqCst);
    }

    pub(crate) fn set_shortcut(&self, shortcut: Shortcut) {
        self.tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_shortcut(shortcut);
    }

    pub(crate) fn set_paste_shortcut(&self, shortcut: Option<Shortcut>) {
        self.tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_paste_shortcut(shortcut);
    }

    pub(crate) fn set_can_paste(&self, can: bool) {
        self.tracker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_can_paste(can);
    }
}

impl Drop for HotkeyInner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.run_loop.stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct SendLoop(CFRunLoop);
unsafe impl Send for SendLoop {}

fn run(
    sender: Sender<KeyMsg>,
    capture_esc: Arc<AtomicBool>,
    tracker: Arc<Mutex<Tracker>>,
    recording: Arc<AtomicBool>,
    recorder: Arc<Mutex<Recorder>>,
    stop: Arc<AtomicBool>,
    ready: Sender<Result<SendLoop>>,
) {
    let port = Arc::new(AtomicPtr::<c_void>::new(std::ptr::null_mut()));
    let cb_port = port.clone();

    let callback = move |_proxy: *const c_void,
                         kind: CGEventType,
                         event: &CGEvent|
          -> Option<CGEvent> {
        if is_synthetic(event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA)) {
            return None;
        }
        let at = Instant::now();
        let send = |event| {
            let _ = sender.send(KeyMsg { event, at });
        };
        let keycode = || event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
        let mut swallow = false;
        if recording.load(Ordering::SeqCst) {
            let mut recorder = recorder.lock().unwrap_or_else(|e| e.into_inner());
            let captured = match kind {
                CGEventType::FlagsChanged => recorder.on_flags_changed(event.get_flags().bits()),
                CGEventType::KeyDown => {
                    swallow = true;
                    recorder.on_key_down(
                        keycode(),
                        event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0,
                        event.get_flags().bits(),
                    )
                }
                CGEventType::KeyUp => {
                    swallow = true;
                    None
                }
                _ => None,
            };
            if let Some(c) = captured {
                send(KeyEvent::Captured(c));
            }
            if swallow {
                event.set_type(CGEventType::Null);
            }
            return None;
        }
        match kind {
            CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                tracing::warn!("event tap disabled by the system, re-enabling");
                let p = cb_port.load(Ordering::SeqCst);
                if !p.is_null() {
                    unsafe { CGEventTapEnable(p, true) };
                }
            }
            CGEventType::FlagsChanged => {
                let flags = event.get_flags().bits();
                if let Some(e) = tracker
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .on_flags_changed(flags)
                {
                    send(e);
                }
            }
            CGEventType::KeyDown => {
                let auto =
                    event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
                let (e, s) = tracker
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .on_key_down(
                        keycode(),
                        auto,
                        capture_esc.load(Ordering::SeqCst),
                        event.get_flags().bits(),
                    );
                swallow = s;
                if let Some(e) = e {
                    send(e);
                }
            }
            CGEventType::KeyUp => {
                let (e, s) = tracker
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .on_key_up(keycode());
                swallow = s;
                if let Some(e) = e {
                    send(e);
                }
            }
            _ => {}
        }
        if swallow {
            event.set_type(CGEventType::Null);
        }
        None
    };

    let events = vec![
        CGEventType::FlagsChanged,
        CGEventType::KeyDown,
        CGEventType::KeyUp,
    ];
    // An active tap needs only Accessibility; a listen-only one would need Input Monitoring.
    if !is_trusted() {
        let _ = ready.send(Err(Error::TapDenied));
        return;
    }
    let tap = match CGEventTap::new(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::Default,
        events,
        callback,
    ) {
        Ok(t) => t,
        Err(()) => {
            let _ = ready.send(Err(Error::TapDenied));
            return;
        }
    };

    let source = match tap.mach_port.create_runloop_source(0) {
        Ok(s) => s,
        Err(()) => {
            let _ = ready.send(Err(Error::System("cannot create run loop source".into())));
            return;
        }
    };
    let run_loop = CFRunLoop::get_current();
    run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
    port.store(
        tap.mach_port.as_concrete_TypeRef() as *mut c_void,
        Ordering::SeqCst,
    );
    tap.enable();
    if ready.send(Ok(SendLoop(run_loop))).is_err() {
        return;
    }
    while !stop.load(Ordering::SeqCst) {
        CFRunLoop::run_in_mode(
            unsafe { kCFRunLoopDefaultMode },
            Duration::from_millis(250),
            false,
        );
    }
    unsafe { CGEventTapEnable(port.load(Ordering::SeqCst), false) };
}
