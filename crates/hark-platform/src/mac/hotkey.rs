use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use core_foundation::base::TCFType;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
use core_graphics::event::{
    CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    EventField,
};

use super::perms::is_trusted;
use crate::keys::Tracker;
use crate::{Error, KeyEvent, KeyMsg, Result};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
}

pub(crate) struct HotkeyInner {
    stop: Arc<AtomicBool>,
    run_loop: CFRunLoop,
    thread: Option<JoinHandle<()>>,
    active: bool,
}

// CFRunLoopStop is documented as thread safe.
unsafe impl Send for HotkeyInner {}

impl HotkeyInner {
    pub(crate) fn start(sender: Sender<KeyMsg>, capture_esc: Arc<AtomicBool>) -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = channel::<Result<(SendLoop, bool)>>();
        let thread_stop = stop.clone();
        let thread = std::thread::Builder::new()
            .name("hark-hotkey".into())
            .spawn(move || run(sender, capture_esc, thread_stop, ready_tx))
            .map_err(|e| Error::System(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok((run_loop, active))) => Ok(Self {
                stop,
                run_loop: run_loop.0,
                thread: Some(thread),
                active,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err(Error::System("hotkey thread died".into())),
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.active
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
    stop: Arc<AtomicBool>,
    ready: Sender<Result<(SendLoop, bool)>>,
) {
    let port = Arc::new(AtomicPtr::<c_void>::new(std::ptr::null_mut()));
    let tracker = RefCell::new(Tracker::default());
    let cb_port = port.clone();

    let callback =
        move |_proxy: *const c_void, kind: CGEventType, event: &CGEvent| -> Option<CGEvent> {
            let at = Instant::now();
            let send = |event| {
                let _ = sender.send(KeyMsg { event, at });
            };
            let keycode =
                || event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
            let mut swallow = false;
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
                    if let Some(e) = tracker.borrow_mut().on_flags_changed(flags) {
                        send(e);
                    }
                }
                CGEventType::KeyDown => {
                    let auto =
                        event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
                    let (e, s) = tracker.borrow_mut().on_key_down(
                        keycode(),
                        auto,
                        capture_esc.load(Ordering::SeqCst),
                    );
                    swallow = s;
                    if let Some(e) = e {
                        send(e);
                    }
                }
                CGEventType::KeyUp => swallow = tracker.borrow_mut().on_key_up(keycode()),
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
    let make = |options| {
        CGEventTap::new(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            options,
            events.clone(),
            callback.clone(),
        )
    };
    let active_tap = if is_trusted() {
        make(CGEventTapOptions::Default).ok()
    } else {
        None
    };
    let active = active_tap.is_some();
    let tap = match active_tap {
        Some(t) => t,
        None => match make(CGEventTapOptions::ListenOnly) {
            Ok(t) => t,
            Err(()) => {
                let _ = ready.send(Err(Error::TapDenied));
                return;
            }
        },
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
    if ready.send(Ok((SendLoop(run_loop), active))).is_err() {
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
