use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use hark_platform::{
    InsertMethod, KeyEvent, Pane, Permission, frontmost_app, insert_text, open_settings,
    permissions, request_accessibility, request_input_monitoring, request_microphone, undo_last,
};

fn show(label: &str, p: Permission) {
    println!("  {label:<17} {p:?}");
}

fn main() {
    let method = if std::env::args().any(|a| a == "--type") {
        InsertMethod::Type
    } else {
        InsertMethod::Paste
    };
    let mut p = permissions();
    println!("permissions:");
    show("microphone", p.microphone);
    show("input monitoring", p.input_monitoring);
    show("accessibility", p.accessibility);

    if p.microphone != Permission::Granted {
        let (tx, rx) = channel();
        request_microphone(move |granted| {
            let _ = tx.send(granted);
        });
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(g) => println!("microphone request: granted={g}"),
            Err(_) => {
                println!("microphone request: no answer");
                let _ = open_settings(Pane::Microphone);
            }
        }
    }
    if p.input_monitoring != Permission::Granted {
        request_input_monitoring();
    }
    if p.accessibility != Permission::Granted {
        request_accessibility();
    }
    p = permissions();
    println!(
        "after requests: mic={:?} input={:?} ax={:?}",
        p.microphone, p.input_monitoring, p.accessibility
    );

    let (tx, rx) = channel();
    let capture_esc = Arc::new(AtomicBool::new(false));
    let hotkey =
        match hark_platform::Hotkey::start(tx, capture_esc.clone(), hark_platform::Shortcut::Fn) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("cannot start the hotkey tap: {e}");
                let _ = open_settings(Pane::InputMonitoring);
                std::process::exit(1);
            }
        };
    println!(
        "tap running; esc swallowing: {}",
        if hotkey.can_swallow_esc() {
            "yes"
        } else {
            "no (needs Accessibility)"
        }
    );
    println!("hold fn, release it to insert a test string into the frontmost app; ctrl-c to quit");

    let t0 = Instant::now();
    let mut target = None;
    for msg in rx {
        let ms = msg.at.duration_since(t0).as_secs_f64() * 1000.0;
        let lag = msg.at.elapsed().as_secs_f64() * 1000.0;
        println!("{ms:10.2} ms  {:?}  (delivery {lag:.2} ms)", msg.event);
        match msg.event {
            KeyEvent::FnDown => {
                capture_esc.store(true, Ordering::SeqCst);
                target = frontmost_app();
                println!("             frontmost: {target:?}");
            }
            KeyEvent::FnUp => {
                capture_esc.store(false, Ordering::SeqCst);
                let pid = target.as_ref().map(|a| a.pid);
                match insert_text("Hark test ✓ ", pid, method) {
                    Ok(outcome) => println!("             insert ({method:?}): {outcome:?}"),
                    Err(e) => println!("             insert failed: {e}"),
                }
                std::thread::sleep(Duration::from_secs(2));
                if let Some(pid) = pid {
                    println!("             undo sent: {}", undo_last(pid));
                }
            }
            KeyEvent::Esc | KeyEvent::FnChord | KeyEvent::Captured(_) => {}
        }
    }
    hotkey.stop();
}
