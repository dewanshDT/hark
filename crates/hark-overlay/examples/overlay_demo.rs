//! Cycles through every overlay state with fake data so the overlay can be judged over real apps.
//! Usage: `overlay_demo [--position bottom|top|corner-left|corner-right] [--lines N]
//! [--align left|center|right] [--size PX] [--background 0..1]`. Ctrl-C quits.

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
    }
}

fn caption(words: &[&str]) -> Caption {
    Caption {
        text: words.join(" "),
        stable_words: words.len().saturating_sub(2),
    }
}

fn pause(secs: f32) {
    thread::sleep(Duration::from_secs_f32(secs));
}

fn script(overlay: OverlayHandle) {
    let words: Vec<&str> = SPOKEN.split_whitespace().collect();
    loop {
        overlay.set_view(listening(&[], 0, true, false));
        pause(1.2);
        for n in 1..=words.len() {
            overlay.set_view(listening(
                &words[..n],
                (n as u64 * 240) / 1000,
                false,
                false,
            ));
            pause(0.24);
        }
        pause(0.8);
        overlay.set_view(View::Working {
            app: Some("Notes".into()),
            caption: caption(&words),
        });
        pause(1.5);
        overlay.set_view(View::Inserted {
            app: "Notes".into(),
            raw: RAW.into(),
            cleaned: CLEANED.into(),
            note: None,
        });
        pause(6.5);
        overlay.set_view(View::Review {
            app: Some("Notes".into()),
            raw: RAW.into(),
            cleaned: CLEANED.into(),
            fixes: 4,
            shortcut: "fn".into(),
            copied: false,
        });
        pause(8.0);
        overlay.set_view(View::NothingHeard {
            shortcut: "fn".into(),
            toggle: false,
        });
        pause(3.0);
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
            pause(5.0);
        }
        overlay.hide();
        pause(2.0);
    }
}

fn main() {
    hark_overlay::set_accessory_policy();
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
    thread::spawn(move || script(handle));
    overlay.run().expect("event loop");
}
