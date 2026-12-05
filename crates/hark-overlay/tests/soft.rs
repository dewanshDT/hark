#![cfg(feature = "soft")]

use std::time::Duration;

use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition, Captions};
use hark_overlay::layout::layout;
use hark_overlay::soft::{State, render};
use hark_overlay::text::InterMeasure;
use hark_overlay::{Caption, View, model};

fn captions() -> Captions {
    Captions {
        position: CaptionPosition::Bottom,
        corner: CaptionCorner::Left,
        align: CaptionAlign::Center,
        size: 20,
        lines: 2,
        background: 0.8,
        line_gap: 0,
        text_color: "#FFFFFF".into(),
        background_color: "#080808".into(),
    }
}

fn listening() -> View {
    View::Listening {
        elapsed: Duration::from_secs(3),
        warming: false,
        toggle: false,
        shortcut: "fn".into(),
        app: Some("foot".into()),
        caption: Caption {
            text: "So I think we should ship the Linux build on Friday".into(),
            stable_words: 8,
        },
    }
}

#[test]
fn draws_a_translucent_band_with_transparent_surroundings() {
    let cfg = captions();
    let vm = model::build(&listening(), &cfg, false, &InterMeasure);
    let plan = layout(&vm, &cfg, &InterMeasure);
    let state = State {
        scale: 2.0,
        ..State::default()
    };
    let r = render(&plan, &state).expect("raster");
    let (w, h) = (r.width as usize, r.height as usize);
    let alpha = |x: usize, y: usize| r.rgba[(y * w + x) * 4 + 3];
    assert_eq!(alpha(0, 0), 0, "outside the rounded band is transparent");
    assert_eq!(alpha(w - 1, 0), 0);
    let mid = alpha(w / 2, h - 6);
    assert!(
        (150..=230).contains(&mid),
        "band alpha {mid} should be about 0.8"
    );
    let text_px = r
        .rgba
        .chunks(4)
        .filter(|p| p[3] == 255 && p[0] > 200)
        .count();
    assert!(text_px > 200, "white caption text is drawn ({text_px})");
}

#[test]
fn bgra_is_what_wl_shm_argb8888_wants() {
    let cfg = captions();
    let vm = model::build(&listening(), &cfg, false, &InterMeasure);
    let plan = layout(&vm, &cfg, &InterMeasure);
    let r = render(&plan, &State::default()).expect("raster");
    let out = r.to_bgra();
    let i = r.rgba.chunks(4).position(|p| p[3] > 0).unwrap() * 4;
    assert_eq!(
        &out[i..i + 4],
        &[r.rgba[i + 2], r.rgba[i + 1], r.rgba[i], r.rgba[i + 3]]
    );
}
