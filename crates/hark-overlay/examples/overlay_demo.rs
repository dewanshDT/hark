//! Cycles through every overlay state with fake data so the overlay can be judged over real apps.
//! Usage: `overlay_demo [--position bottom|top|corner-left|corner-right|compact] [--lines N]
//! [--align left|center|right] [--size PX] [--background 0..1] [--line-gap 0..16] [--text-color #RRGGBB] [--background-color #RRGGBB] [--cycle-placements] [--smoke] [--backdrop] [--hold SECS]`.
//! Ctrl-C quits. On macOS `--snapshots DIR` instead renders every state with Core Animation to
//! PNGs (no window) and exits. `--smoke` runs one fast pass of every state and quits. `--hold SECS`
//! shows one listening state with a lit level meter for SECS seconds and quits.

use std::thread;
use std::time::Duration;

use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition, Captions};
use hark_overlay::{Caption, Notice, NoticeAction, Overlay, OverlayAction, OverlayHandle, View};

const SPOKEN: &str = "um so I think we should move the Storm release to Friday so the Mac pass has time to finish and can you ping Dewansh about it before the standup tomorrow morning";
const RAW: &str = "um so I think we should uh move the Storm release to Friday so the Mac pass has time to finish and can you ping Dewansh about it";
const CLEANED: &str = "I think we should move the Storm release to Friday so the Mac pass has time to finish. Can you ping Dewansh about it?";

fn config() -> Captions {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let (position, corner) = match arg("--position").as_deref() {
        Some("top") => (CaptionPosition::Top, CaptionCorner::Left),
        Some("corner-left") => (CaptionPosition::Corner, CaptionCorner::Left),
        Some("corner-right") => (CaptionPosition::Corner, CaptionCorner::Right),
        Some("compact") => (CaptionPosition::Compact, CaptionCorner::Left),
        _ => (CaptionPosition::Bottom, CaptionCorner::Left),
    };
    let align = match arg("--align").as_deref() {
        Some("left") => CaptionAlign::Left,
        Some("right") => CaptionAlign::Right,
        _ => CaptionAlign::Center,
    };
    Captions {
        position,
        corner,
        align,
        size: arg("--size").and_then(|v| v.parse().ok()).unwrap_or(20),
        lines: arg("--lines").and_then(|v| v.parse().ok()).unwrap_or(2),
        background: arg("--background")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.8),
        line_gap: arg("--line-gap").and_then(|v| v.parse().ok()).unwrap_or(0),
        text_color: arg("--text-color").unwrap_or_else(|| "#FFFFFF".into()),
        background_color: arg("--background-color").unwrap_or_else(|| "#080808".into()),
    }
}

fn listening(words: &[&str], secs: u64, warming: bool, toggle: bool) -> View {
    View::Listening {
        elapsed: Duration::from_secs(secs),
        warming,
        toggle,
        shortcut: "fn".into(),
        app: Some("Notes".into()),
        caption: caption(words),
        levels: [12, 35, 70, 100, 55],
    }
}

fn caption(words: &[&str]) -> Caption {
    Caption {
        text: words.join(" "),
        stable_words: words.len().saturating_sub(2),
    }
}

struct Pace(f32);

impl Pace {
    fn wait(&self, secs: f32) {
        thread::sleep(Duration::from_secs_f32(secs * self.0));
    }
}

fn placements() -> Vec<Captions> {
    let base = config();
    let with = |position, corner, align| Captions {
        position,
        corner,
        align,
        ..base.clone()
    };
    vec![
        with(
            CaptionPosition::Bottom,
            CaptionCorner::Left,
            CaptionAlign::Center,
        ),
        with(
            CaptionPosition::Top,
            CaptionCorner::Left,
            CaptionAlign::Center,
        ),
        with(
            CaptionPosition::Corner,
            CaptionCorner::Left,
            CaptionAlign::Left,
        ),
        with(
            CaptionPosition::Corner,
            CaptionCorner::Right,
            CaptionAlign::Right,
        ),
        with(
            CaptionPosition::Bottom,
            CaptionCorner::Left,
            CaptionAlign::Left,
        ),
    ]
}

fn review(copied: bool) -> View {
    View::Review {
        app: Some("Notes".into()),
        raw: RAW.into(),
        cleaned: CLEANED.into(),
        fixes: 4,
        shortcut: "fn".into(),
        copied,
    }
}

fn hold(overlay: OverlayHandle, secs: f32) {
    let words: Vec<&str> = SPOKEN.split_whitespace().collect();
    overlay.set_view(listening(&words[..16], 6, false, false));
    thread::sleep(Duration::from_secs_f32(secs));
    overlay.quit();
}

fn script(overlay: OverlayHandle, pace: Pace, cycle: bool, once: bool) {
    let words: Vec<&str> = SPOKEN.split_whitespace().collect();
    let all = placements();
    let mut round = 0;
    loop {
        if cycle {
            overlay.set_config(all[round % all.len()].clone());
            round += 1;
        }
        overlay.set_view(listening(&[], 0, true, false));
        pace.wait(1.2);
        let step = if once { 4 } else { 1 };
        for n in (1..=words.len()).step_by(step) {
            overlay.set_view(listening(
                &words[..n],
                (n as u64 * 240) / 1000,
                false,
                false,
            ));
            pace.wait(0.24);
        }
        overlay.set_view(listening(&words, 8, false, true));
        pace.wait(0.8);
        overlay.set_view(View::Working {
            app: Some("Notes".into()),
            caption: caption(&words),
        });
        pace.wait(1.5);
        for note in [
            None,
            Some("Clean-up was skipped because the model was busy.".into()),
        ] {
            overlay.set_view(View::Inserted {
                app: "Notes".into(),
                raw: RAW.into(),
                cleaned: CLEANED.into(),
                note,
            });
            pace.wait(6.5);
        }
        overlay.set_view(review(false));
        pace.wait(8.0);
        overlay.set_view(review(true));
        pace.wait(2.0);
        overlay.set_view(View::NothingHeard {
            shortcut: "fn".into(),
            toggle: false,
        });
        pace.wait(3.0);
        for notice in [
            Notice::MicDenied,
            Notice::CannotType {
                app: "Notes".into(),
            },
            Notice::Problem {
                title: "The speech model didn't load".into(),
                body: "Hark couldn't open the model files.".into(),
                actions: vec![NoticeAction::OpenHarkSettings, NoticeAction::ShowLog],
            },
        ] {
            overlay.set_view(View::Notice(notice));
            pace.wait(5.0);
        }
        overlay.set_view(View::Hint("Nothing to undo".into()));
        pace.wait(3.0);
        overlay.hide();
        pace.wait(2.0);
        if once {
            overlay.quit();
            return;
        }
    }
}

#[cfg(target_os = "macos")]
fn snapshots(dir: &str) {
    use hark_overlay::native::snapshot;

    std::fs::create_dir_all(dir).expect("create the output folder");
    let words: Vec<&str> = SPOKEN.split_whitespace().collect();
    let views: Vec<(&str, View, bool)> = vec![
        ("listening-warming", listening(&[], 0, true, false), false),
        ("listening", listening(&words[..14], 4, false, false), false),
        ("listening-long", listening(&words, 9, false, true), false),
        (
            "tidying",
            View::Working {
                app: Some("Notes".into()),
                caption: caption(&words[..14]),
            },
            false,
        ),
        ("review", review(false), false),
        ("review-copied", review(true), false),
        ("review-original", review(false), true),
        (
            "inserted",
            View::Inserted {
                app: "Notes".into(),
                raw: RAW.into(),
                cleaned: CLEANED.into(),
                note: None,
            },
            false,
        ),
        (
            "inserted-note",
            View::Inserted {
                app: "Notes".into(),
                raw: RAW.into(),
                cleaned: CLEANED.into(),
                note: Some("Clean-up was skipped because the model was busy.".into()),
            },
            false,
        ),
        (
            "nothing-heard",
            View::NothingHeard {
                shortcut: "fn".into(),
                toggle: false,
            },
            false,
        ),
        ("notice-mic", View::Notice(Notice::MicDenied), false),
        (
            "notice-problem",
            View::Notice(Notice::Problem {
                title: "The speech model didn't load".into(),
                body: "Hark couldn't open the model files.".into(),
                actions: vec![NoticeAction::OpenHarkSettings, NoticeAction::ShowLog],
            }),
            false,
        ),
        ("hint", View::Hint("Nothing to undo".into()), false),
    ];
    let compact = Captions {
        position: CaptionPosition::Compact,
        align: CaptionAlign::Center,
        ..config()
    };
    let wanted: Vec<(String, Captions)> = placements()
        .into_iter()
        .take(3)
        .enumerate()
        .map(|(i, c)| (format!("p{i}"), c))
        .chain([("compact".to_string(), compact)])
        .collect();
    for (prefix, cfg) in &wanted {
        for (name, view, original) in &views {
            let frame = snapshot(view, cfg, *original, 2.0).expect("render a frame");
            let corner_alpha = frame.rgba[3];
            let path = format!("{dir}/{prefix}-{name}.png");
            write_png(&path, &frame);
            println!(
                "{path} {}x{} corner alpha {corner_alpha}",
                frame.width, frame.height
            );
        }
    }
}

#[cfg(target_os = "macos")]
fn write_png(path: &str, frame: &hark_overlay::Frame) {
    const BACKDROP: [u8; 3] = [94, 110, 146];
    let mut flat = Vec::with_capacity(frame.rgba.len() / 4 * 3);
    for px in frame.rgba.as_chunks::<4>().0 {
        let a = u32::from(px[3]);
        for c in 0..3 {
            let v = (u32::from(px[c]) * a + u32::from(BACKDROP[c]) * (255 - a)) / 255;
            flat.push(v as u8);
        }
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create the png"));
    let mut enc = png::Encoder::new(file, frame.width, frame.height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&flat))
        .expect("write the png");
}

#[cfg(target_os = "macos")]
fn backdrop() {
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect([f64; 4]);
    unsafe impl objc2::encode::Encode for Rect {
        const ENCODING: objc2::encode::Encoding = objc2::encode::Encoding::Struct(
            "CGRect",
            &[
                objc2::encode::Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]),
                objc2::encode::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]),
            ],
        );
    }

    unsafe {
        let main: &AnyObject = msg_send![class!(NSScreen), mainScreen];
        let frame: Rect = msg_send![main, frame];
        let alloc: Allocated<AnyObject> = msg_send![class!(NSWindow), alloc];
        let win: Retained<AnyObject> = msg_send![
            alloc,
            initWithContentRect: frame,
            styleMask: 0usize,
            backing: 2usize,
            defer: Bool::NO
        ];
        let colour: &AnyObject = msg_send![
            class!(NSColor),
            colorWithSRGBRed: 0.36f64, green: 0.55f64, blue: 0.85f64, alpha: 1.0f64
        ];
        let _: () = msg_send![&*win, setBackgroundColor: colour];
        let _: () = msg_send![&*win, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![&*win, orderFrontRegardless];
        std::mem::forget(win);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_os = "macos")]
    if let Some(i) = args.iter().position(|a| a == "--snapshots") {
        snapshots(args.get(i + 1).map_or("overlay-snapshots", String::as_str));
        return;
    }
    let smoke = args.iter().any(|a| a == "--smoke");
    let cycle = smoke || args.iter().any(|a| a == "--cycle-placements");
    hark_overlay::set_accessory_policy();
    #[cfg(target_os = "macos")]
    if args.iter().any(|a| a == "--backdrop") {
        backdrop();
    }
    let mut overlay = Overlay::new(config()).expect("start the overlay");
    let handle = overlay.handle();
    let actions = overlay.take_actions().expect("actions");

    thread::spawn(move || {
        for action in actions {
            println!("action: {action:?}");
            if matches!(action, OverlayAction::Dismiss) {
                println!("(the demo script keeps running)");
            }
        }
    });
    if let Some(secs) = args
        .iter()
        .position(|a| a == "--hold")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
    {
        thread::spawn(move || hold(handle, secs));
        overlay.run().expect("event loop");
        return;
    }
    let pace = Pace(if smoke { 0.12 } else { 1.0 });
    thread::spawn(move || script(handle, pace, cycle, smoke));
    overlay.run().expect("event loop");
}
