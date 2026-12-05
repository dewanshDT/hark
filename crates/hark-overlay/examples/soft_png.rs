//! Renders a caption with the platform-neutral software renderer to a PNG over a grey backdrop.
//! Usage: `soft_png [out.png]` (needs `--features soft`).

#[cfg(feature = "soft")]
fn main() {
    use std::time::Duration;

    use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition, Captions};
    use hark_overlay::layout::layout;
    use hark_overlay::model;
    use hark_overlay::soft::{State, render};
    use hark_overlay::text::InterMeasure;
    use hark_overlay::view::{Caption, View};

    let out = std::env::args().nth(1).unwrap_or_else(|| "soft.png".into());
    let cfg = Captions {
        position: CaptionPosition::Bottom,
        corner: CaptionCorner::Right,
        align: CaptionAlign::Center,
        size: 20,
        lines: 2,
        background: 0.8,
        line_gap: 0,
        text_color: "#FFFFFF".into(),
        background_color: "#080808".into(),
    };
    let view = View::Listening {
        elapsed: Duration::from_secs(3),
        warming: false,
        toggle: false,
        levels: [12, 35, 70, 100, 55],
        shortcut: "right ctrl".into(),
        app: Some("Notepad".into()),
        caption: Caption {
            text: "I think we should move the Storm release to Friday so the Mac pass has time to finish".into(),
            stable_words: 8,
        },
    };
    let plan = layout(
        &model::build(&view, &cfg, false, &InterMeasure),
        &cfg,
        &InterMeasure,
    );
    let r = render(
        &plan,
        &State {
            scale: 2.0,
            ..State::default()
        },
    )
    .expect("raster");
    let pad = 20;
    let (w, h) = (r.width as usize + pad * 2, r.height as usize + pad * 2);
    let mut px = vec![0u8; w * h * 4];
    for (i, p) in px.chunks_mut(4).enumerate() {
        let (x, y) = (i % w, i / w);
        let c = if (x / 16 + y / 16) % 2 == 0 {
            [230, 140, 40]
        } else {
            [60, 120, 200]
        };
        p.copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    let src = r.to_straight();
    for y in 0..r.height as usize {
        for x in 0..r.width as usize {
            let s = &src[(y * r.width as usize + x) * 4..][..4];
            let d = &mut px[((y + pad) * w + x + pad) * 4..][..4];
            let a = u32::from(s[3]);
            for k in 0..3 {
                d[k] = ((u32::from(s[k]) * a + u32::from(d[k]) * (255 - a)) / 255) as u8;
            }
        }
    }
    let file = std::fs::File::create(out).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
}

#[cfg(not(feature = "soft"))]
fn main() {
    eprintln!("build with --features soft");
}
