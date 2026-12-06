//! Renders every overlay state in every placement to PNGs with the software renderer, over a
//! desktop-like backdrop, for a visual check. Usage: `render_states [out-dir]`
//! (default `target/overlay-states`).

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::fs::File;
    use std::io::BufWriter;
    use std::path::Path;
    use std::time::Duration;

    use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition, Captions};
    use hark_overlay::headless;
    use hark_overlay::placement::{Rect, Screen, position};
    use hark_overlay::{Caption, Frame, Notice, NoticeAction, View};

    const SCALE: f32 = 2.0;
    const SCREEN_W: f32 = 1440.0;
    const SCREEN_H: f32 = 900.0;
    const CROP_MARGIN: f32 = 40.0;

    const SPOKEN: &str = "um so I think we should move the Storm release to Friday so the Mac pass has time to finish and can you ping Dewansh about it before the standup tomorrow morning";
    const RAW: &str = "um so I think we should uh move the Storm release to Friday so the Mac pass has time to finish and can you ping Dewansh about it";
    const CLEANED: &str = "I think we should move the Storm release to Friday so the Mac pass has time to finish. Can you ping Dewansh about it?";

    fn backdrop(x: f32, y: f32) -> [u8; 3] {
        let t = y / SCREEN_H;
        let lerp = |a: f32, b: f32| (a + (b - a) * t) as u8;
        let mut px = [lerp(94.0, 38.0), lerp(110.0, 48.0), lerp(146.0, 80.0)];
        let in_doc = (300.0..1140.0).contains(&x) && (110.0..820.0).contains(&y);
        if in_doc {
            px = [246, 246, 244];
            let row = ((y - 110.0) / 22.0) as u32;
            let on_line = (y - 110.0) % 22.0 < 7.0 && row % 7 != 6;
            let end = 340.0 + 760.0 * (0.55 + 0.45 * ((row * 37 % 11) as f32 / 11.0));
            if on_line && x > 340.0 && x < end {
                px = [196, 198, 204];
            }
        }
        px
    }

    fn config(position: CaptionPosition, corner: CaptionCorner, align: CaptionAlign) -> Captions {
        Captions {
            position,
            corner,
            align,
            size: 20,
            lines: 2,
            background: 0.8,
            line_gap: 0,
            text_color: "#FFFFFF".into(),
            background_color: "#080808".into(),
        }
    }

    fn blend(canvas: &mut [u8], cw: u32, frame: &Frame, ox: i32, oy: i32) {
        for fy in 0..frame.height {
            for fx in 0..frame.width {
                let (x, y) = (ox + fx as i32, oy + fy as i32);
                if x < 0 || y < 0 || x >= cw as i32 || y as u32 >= canvas.len() as u32 / 3 / cw {
                    continue;
                }
                let src = ((fy * frame.width + fx) * 4) as usize;
                let dst = ((y as u32 * cw + x as u32) * 3) as usize;
                let a = u32::from(frame.rgba[src + 3]);
                for c in 0..3 {
                    let s = u32::from(frame.rgba[src + c]);
                    let d = u32::from(canvas[dst + c]);
                    canvas[dst + c] = ((s * a + d * (255 - a) + 127) / 255) as u8;
                }
            }
        }
    }

    fn write_png(path: &Path, w: u32, h: u32, rgb: &[u8]) {
        let mut enc = png::Encoder::new(
            BufWriter::new(File::create(path).expect("create png")),
            w,
            h,
        );
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .and_then(|mut w| w.write_image_data(rgb))
            .expect("write png");
    }

    /// `HARK_KEYS=windows` draws keycaps the way the Windows agent labels them.
    fn key_label() -> &'static str {
        if std::env::var("HARK_KEYS").is_ok_and(|v| v == "windows") {
            "Right Ctrl"
        } else {
            "fn"
        }
    }

    #[cfg(feature = "soft")]
    fn frame_of(view: &View, cfg: &Captions, original: bool, soft: bool) -> Frame {
        use hark_overlay::soft::{State, render};
        use hark_overlay::text::InterMeasure;
        if !soft {
            return headless::render(view, cfg, original, SCALE);
        }
        let vm = hark_overlay::model::build(view, cfg, original, &InterMeasure);
        let plan = hark_overlay::layout::layout(&vm, cfg, &InterMeasure);
        let state = State {
            scale: SCALE,
            ..State::default()
        };
        let raster = render(&plan, &state).expect("raster");
        Frame {
            width: raster.width,
            height: raster.height,
            rgba: raster.to_straight(),
        }
    }

    #[cfg(not(feature = "soft"))]
    fn frame_of(view: &View, cfg: &Captions, original: bool, _soft: bool) -> Frame {
        headless::render(view, cfg, original, SCALE)
    }

    fn render_variant(
        out: &Path,
        name: &str,
        view: &View,
        original: bool,
        cfg: &Captions,
        full: bool,
    ) {
        let soft = std::env::var_os("HARK_SOFT").is_some();
        if std::env::var_os("HARK_PAIRS").is_some() {
            let (a, aw, ch) = canvas_of(&frame_of(view, cfg, original, false), cfg, full);
            let (b, bw, ch2) = canvas_of(&frame_of(view, cfg, original, true), cfg, full);
            let cw = aw.max(bw);
            let pad = |c: Vec<u8>, w: u32| -> Vec<u8> {
                let mut out = Vec::new();
                for row in c.chunks((w * 3) as usize) {
                    out.extend_from_slice(row);
                    out.extend(std::iter::repeat_n(255u8, ((cw - w) * 3) as usize));
                }
                out
            };
            let (mut a, b) = (pad(a, aw), pad(b, bw));
            let differing = a
                .chunks(3)
                .zip(b.chunks(3))
                .filter(|(x, y)| x.iter().zip(*y).any(|(p, q)| p.abs_diff(*q) > 24))
                .count();
            a.extend(std::iter::repeat_n(255u8, (cw * 6 * 3) as usize));
            a.extend(b);
            let path = out.join(format!("pair--{name}.png"));
            write_png(&path, cw, ch + 6 + ch2, &a);
            println!(
                "{} top = Slint (macOS layout), bottom = soft (Windows); {:.2}% pixels differ",
                path.display(),
                differing as f32 * 100.0 / (cw * ch.min(ch2)) as f32
            );
            return;
        }
        let (canvas, cw, ch) = canvas_of(&frame_of(view, cfg, original, soft), cfg, full);
        let path = out.join(format!("{name}.png"));
        write_png(&path, cw, ch, &canvas);
        println!("{}", path.display());
    }

    fn canvas_of(frame: &Frame, cfg: &Captions, full: bool) -> (Vec<u8>, u32, u32) {
        let (w, h) = (frame.width as f32 / SCALE, frame.height as f32 / SCALE);
        let screen = Screen {
            frame: Rect {
                x: 0.0,
                y: 0.0,
                w: SCREEN_W,
                h: SCREEN_H,
            },
            visible: Rect {
                x: 0.0,
                y: 24.0,
                w: SCREEN_W,
                h: SCREEN_H - 24.0,
            },
        };
        let (px, py) = position(screen, (w, h), cfg);

        let region = if full {
            Rect {
                x: 0.0,
                y: 0.0,
                w: SCREEN_W,
                h: SCREEN_H,
            }
        } else {
            let x = (px - CROP_MARGIN).max(0.0).floor();
            let y = (py - CROP_MARGIN).max(0.0).floor();
            Rect {
                x,
                y,
                w: (w + 2.0 * CROP_MARGIN).min(SCREEN_W - x).ceil(),
                h: (h + 2.0 * CROP_MARGIN).min(SCREEN_H - y).ceil(),
            }
        };
        let (cw, ch) = ((region.w * SCALE) as u32, (region.h * SCALE) as u32);
        let mut canvas = vec![0u8; (cw * ch * 3) as usize];
        for cy in 0..ch {
            for cx in 0..cw {
                let at = ((cy * cw + cx) * 3) as usize;
                let rgb = backdrop(region.x + cx as f32 / SCALE, region.y + cy as f32 / SCALE);
                canvas[at..at + 3].copy_from_slice(&rgb);
            }
        }
        blend(
            &mut canvas,
            cw,
            frame,
            ((px - region.x) * SCALE).round() as i32,
            ((py - region.y) * SCALE).round() as i32,
        );
        (canvas, cw, ch)
    }

    fn listening(text: &str, stable: usize, warming: bool, toggle: bool, secs: u64) -> View {
        View::Listening {
            elapsed: Duration::from_secs(secs),
            warming,
            toggle,
            shortcut: key_label().into(),
            app: Some("Notes".into()),
            caption: Caption {
                text: text.to_string(),
                stable_words: stable,
            },
            levels: [12, 35, 70, 100, 55],
        }
    }

    pub fn main() {
        let out = std::env::args()
            .nth(1)
            .unwrap_or_else(|| "target/overlay-states".into());
        let out = Path::new(&out);
        std::fs::create_dir_all(out).expect("create output dir");

        let spoken_words = SPOKEN.split_whitespace().count();
        let inserted = View::Inserted {
            app: "Notes".into(),
            raw: RAW.into(),
            cleaned: CLEANED.into(),
            note: None,
        };
        let review = View::Review {
            app: Some("Notes".into()),
            raw: RAW.into(),
            cleaned: CLEANED.into(),
            fixes: 4,
            shortcut: key_label().into(),
            copied: false,
        };

        let states: Vec<(&str, View, bool)> = vec![
            ("listening-warming", listening("", 0, true, false, 0), false),
            (
                "listening-first-words",
                listening("um so I think", 2, false, false, 1),
                false,
            ),
            (
                "listening-hold",
                listening(SPOKEN, spoken_words - 2, false, false, 5),
                false,
            ),
            (
                "listening-toggle",
                listening(SPOKEN, spoken_words - 2, false, true, 65),
                false,
            ),
            (
                "working",
                View::Working {
                    app: Some("Notes".into()),
                    caption: Caption {
                        text: RAW.into(),
                        stable_words: 99,
                    },
                },
                false,
            ),
            ("inserted", inserted.clone(), false),
            ("inserted-original", inserted, true),
            ("review", review.clone(), false),
            ("review-original", review, true),
            (
                "nothing-heard",
                View::NothingHeard {
                    shortcut: key_label().into(),
                    toggle: false,
                },
                false,
            ),
            ("notice-mic", View::Notice(Notice::MicDenied), false),
            (
                "notice-cannot-type",
                View::Notice(Notice::CannotType {
                    app: "Notes".into(),
                }),
                false,
            ),
            (
                "notice-problem",
                View::Notice(Notice::Problem {
                    title: "The speech model didn't load".into(),
                    body: "Hark couldn't open the model files.".into(),
                    actions: vec![NoticeAction::OpenHarkSettings, NoticeAction::ShowLog],
                }),
                false,
            ),
            (
                "inserted-note",
                View::Inserted {
                    app: "Notes".into(),
                    raw: RAW.into(),
                    cleaned: CLEANED.into(),
                    note: Some("Clean-up isn't ready \u{2014} inserted as heard.".into()),
                },
                false,
            ),
            (
                "review-copied",
                View::Review {
                    app: Some("Notes".into()),
                    raw: RAW.into(),
                    cleaned: CLEANED.into(),
                    fixes: 4,
                    shortcut: key_label().into(),
                    copied: true,
                },
                false,
            ),
            (
                "hint-undo-failed",
                View::Hint("Couldn't undo \u{2014} you switched apps".into()),
                false,
            ),
            (
                "hint",
                View::Hint("Hark is paused \u{b7} Resume from the menu".into()),
                false,
            ),
        ];

        use CaptionAlign::{Center, Left, Right};
        use CaptionCorner::{Left as CornerLeft, Right as CornerRight};
        use CaptionPosition::{Bottom, Compact, Corner, Top};
        let placements = [
            ("bottom", config(Bottom, CornerLeft, Center)),
            ("bottom-left", config(Bottom, CornerLeft, Left)),
            ("top", config(Top, CornerLeft, Center)),
            ("corner-left", config(Corner, CornerLeft, Center)),
            ("corner-right", config(Corner, CornerRight, Center)),
            ("compact", config(Compact, CornerLeft, Center)),
        ];

        for (pname, cfg) in &placements {
            for (sname, view, original) in &states {
                render_variant(
                    out,
                    &format!("{pname}--{sname}"),
                    view,
                    *original,
                    cfg,
                    false,
                );
            }
        }

        let mut one_line = config(Bottom, CornerLeft, Center);
        one_line.lines = 1;
        one_line.background = 0.5;
        one_line.size = 28;
        render_variant(
            out,
            "bottom--listening-1line-28px-50pct",
            &listening(SPOKEN, spoken_words - 2, false, false, 5),
            false,
            &one_line,
            false,
        );
        let mut four = config(Bottom, CornerLeft, Right);
        four.lines = 4;
        render_variant(
            out,
            "bottom-right-aligned--listening-4lines",
            &listening(&SPOKEN.repeat(2), spoken_words * 2 - 2, false, false, 9),
            false,
            &four,
            false,
        );

        let bottom = &placements[0].1;
        render_variant(
            out,
            "full--bottom-listening",
            &states[2].1,
            false,
            bottom,
            true,
        );
        render_variant(
            out,
            "full--bottom-review",
            &states[7].1,
            false,
            bottom,
            true,
        );
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    imp::main();
}

#[cfg(target_os = "macos")]
fn main() {
    eprintln!("render_states uses the Slint renderer; on macOS run overlay_demo --snapshots");
}
