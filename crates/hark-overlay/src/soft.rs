//! A toolkit-free software rasteriser for the layout [`Plan`]: tiny-skia for shapes, Inter's
//! outlines for text. Backends that own a per-pixel-alpha surface (a Windows layered window, a
//! Wayland layer-shell buffer) call [`render`] and copy the premultiplied pixels out.

use ttf_parser::{Face, OutlineBuilder};

use crate::layout::{CheckItem, Item, Plan, Pulse, RectItem, Rgba, TextItem};
use crate::text::{InterMeasure, Measure, Weight, font_bytes};
use crate::tokens;

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

/// Inputs that change from frame to frame.
#[derive(Clone, Copy)]
pub struct State<'a> {
    /// Device pixels per layout point.
    pub scale: f32,
    /// Seconds since the overlay appeared, for pulses.
    pub time: f32,
    /// Opacity of the caption word at an index while it fades in.
    pub word_alpha: &'a dyn Fn(usize) -> f32,
    /// The button the pointer is over.
    pub hovered: Option<usize>,
    /// Opacity of the whole overlay (fade-out).
    pub opacity: f32,
}

impl Default for State<'_> {
    fn default() -> Self {
        Self {
            scale: 1.0,
            time: 0.0,
            word_alpha: &|_| 1.0,
            hovered: None,
            opacity: 1.0,
        }
    }
}

/// Premultiplied RGBA pixels, top-left first.
pub struct Raster {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// `width * height * 4` bytes, premultiplied R, G, B, A.
    pub rgba: Vec<u8>,
}

impl Raster {
    /// The same pixels as premultiplied B, G, R, A, which is what GDI layered windows take.
    pub fn to_bgra(&self) -> Vec<u8> {
        let mut out = self.rgba.clone();
        for px in out.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
        out
    }

    /// Straight-alpha RGBA, for PNG files.
    pub fn to_straight(&self) -> Vec<u8> {
        let mut out = self.rgba.clone();
        for px in out.as_chunks_mut::<4>().0 {
            let a = u32::from(px[3]);
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        out
    }
}

/// Draws `plan` at `state.scale`. `None` for an empty plan.
pub fn render(plan: &Plan, state: &State<'_>) -> Option<Raster> {
    let w = (plan.width * state.scale).ceil() as u32;
    let h = (plan.height * state.scale).ceil() as u32;
    let mut pix = Pixmap::new(w, h)?;
    let ts = Transform::from_scale(state.scale, state.scale);
    for item in &plan.items {
        match item {
            Item::Rect(r) => draw_rect(&mut pix, ts, r, state),
            Item::Text(t) => draw_text(&mut pix, ts, t, state),
            Item::Check(c) => draw_check(&mut pix, ts, c, state),
        }
    }
    Some(Raster {
        width: w,
        height: h,
        rgba: pix.take(),
    })
}

fn pulse_alpha(p: Option<Pulse>, time: f32) -> f32 {
    let (lo, phase) = match p {
        None => return 1.0,
        Some(Pulse::Dot) => (0.35, 0.0),
        Some(Pulse::Dots(phase)) => (0.25, phase),
    };
    let cycle = tokens::PULSE_SECONDS;
    let x = ((time / cycle + phase).rem_euclid(1.0) * 2.0 - 1.0).abs();
    let eased = x * x * (3.0 - 2.0 * x);
    lo + (1.0 - lo) * eased
}

fn paint(c: Rgba, alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    let c = c.scaled(alpha);
    p.set_color(Color::from_rgba8(c.r, c.g, c.b, c.a));
    p.anti_alias = true;
    p
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.552_284_8;
    let mut b = PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close();
    b.finish()
}

fn draw_rect(pix: &mut Pixmap, ts: Transform, r: &RectItem, st: &State<'_>) {
    let fill = match (r.hit, r.hover) {
        (Some(h), Some(c)) if st.hovered == Some(h) => c,
        _ => r.fill,
    };
    let alpha = pulse_alpha(r.pulse, st.time) * st.opacity;
    let Some(path) = rounded(r.rect.x, r.rect.y, r.rect.w, r.rect.h, r.radius) else {
        return;
    };
    pix.fill_path(&path, &paint(fill, alpha), FillRule::Winding, ts, None);
    if let Some((width, color)) = r.border {
        let half = width / 2.0;
        if let Some(edge) = rounded(
            r.rect.x + half,
            r.rect.y + half,
            r.rect.w - width,
            r.rect.h - width,
            (r.radius - half).max(0.0),
        ) {
            let stroke = Stroke {
                width,
                ..Stroke::default()
            };
            pix.stroke_path(&edge, &paint(color, alpha), &stroke, ts, None);
        }
    }
}

fn draw_check(pix: &mut Pixmap, ts: Transform, c: &CheckItem, st: &State<'_>) {
    let (x, y, s) = (c.rect.x, c.rect.y, c.rect.w);
    let mut b = PathBuilder::new();
    b.move_to(x + 2.0, y + 6.5);
    b.line_to(x + 4.5, y + 9.0);
    b.line_to(x + s - 2.0, y + 3.5);
    let Some(path) = b.finish() else { return };
    let stroke = Stroke {
        width: 1.8,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pix.stroke_path(&path, &paint(c.color, st.opacity), &stroke, ts, None);
}

struct Outline(PathBuilder, f32, f32, f32);

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(self.1 + x * self.3, self.2 - y * self.3);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(self.1 + x * self.3, self.2 - y * self.3);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let s = self.3;
        self.0.quad_to(
            self.1 + x1 * s,
            self.2 - y1 * s,
            self.1 + x * s,
            self.2 - y * s,
        );
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let s = self.3;
        self.0.cubic_to(
            self.1 + x1 * s,
            self.2 - y1 * s,
            self.1 + x2 * s,
            self.2 - y2 * s,
            self.1 + x * s,
            self.2 - y * s,
        );
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn face(weight: Weight) -> Option<Face<'static>> {
    Face::parse(font_bytes(weight), 0).ok()
}

fn draw_text(pix: &mut Pixmap, ts: Transform, t: &TextItem, st: &State<'_>) {
    let Some(face) = face(t.weight) else { return };
    let scale = t.size / f32::from(face.units_per_em());
    let ascent = f32::from(face.ascender()) * scale;
    let descent = f32::from(face.descender()) * scale;
    let width = InterMeasure.width(&t.text, t.size, t.weight);
    let x0 = if t.center {
        t.rect.x + (t.rect.w - width) / 2.0
    } else {
        t.rect.x
    };
    let baseline = t.rect.y + (t.rect.h - (ascent - descent)) / 2.0 + ascent;
    let alpha = pulse_alpha(t.pulse, st.time)
        * t.word.map_or(1.0, |i| (st.word_alpha)(i).clamp(0.0, 1.0))
        * st.opacity;
    let mut pen = x0;
    let mut builder = Outline(PathBuilder::new(), 0.0, 0.0, scale);
    for ch in t.text.chars() {
        builder.1 = pen;
        builder.2 = baseline;
        let Some(g) = face.glyph_index(ch) else {
            pen += crate::fallback::with_glyph(ch, |fb, g| {
                let s = t.size / f32::from(fb.units_per_em());
                builder.3 = s;
                fb.outline_glyph(g, &mut builder);
                builder.3 = scale;
                f32::from(fb.glyph_hor_advance(g).unwrap_or(0)) * s
            })
            .unwrap_or(0.0);
            continue;
        };
        face.outline_glyph(g, &mut builder);
        pen += f32::from(face.glyph_hor_advance(g).unwrap_or(0)) * scale;
    }
    if let Some(path) = builder.0.finish() {
        pix.fill_path(&path, &paint(t.color, alpha), FillRule::Winding, ts, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::layout;
    use crate::model;
    use crate::view::{Caption, View};
    use hark_config::Captions;
    use std::time::Duration;

    fn cfg() -> Captions {
        Captions {
            position: hark_config::CaptionPosition::Bottom,
            corner: hark_config::CaptionCorner::Right,
            align: hark_config::CaptionAlign::Center,
            size: 20,
            lines: 2,
            background: 0.8,
            line_gap: 0,
            text_color: "#FFFFFF".into(),
            background_color: "#080808".into(),
        }
    }

    #[test]
    fn renders_a_caption_with_transparent_corners_and_ink() {
        let cfg = cfg();
        let view = View::Listening {
            elapsed: Duration::from_secs(2),
            warming: false,
            toggle: false,
            levels: [12, 35, 70, 100, 55],
            shortcut: "right ctrl".into(),
            app: Some("Notepad".into()),
            caption: Caption {
                text: "hello from Hark".into(),
                stable_words: 2,
            },
        };
        let vm = model::build(&view, &cfg, false, &InterMeasure);
        let plan = layout(&vm, &cfg, &InterMeasure);
        let r = render(&plan, &State::default()).expect("raster");
        assert_eq!(r.rgba.len(), (r.width * r.height * 4) as usize);
        assert_eq!(r.rgba[3], 0, "outer corner stays transparent");
        let opaque = r.rgba.chunks(4).filter(|p| p[3] > 0).count();
        assert!(opaque > 100, "{opaque}");
    }
}
