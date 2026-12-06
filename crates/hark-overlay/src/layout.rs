//! Positions everything a [`ViewModel`] shows: a flat list of rectangles and text runs in window
//! coordinates (points, origin top-left, y down) plus the hit rectangles of the buttons. Toolkit
//! free, so every backend draws the same geometry and wraps the same way.

use hark_config::{CaptionAlign, Captions};

use crate::model::{
    ButtonAction, ButtonKind, Chip, ChipPart, Line, Pill, SegStyle, Ticker, ViewModel, pill_width,
    text_size,
};
use crate::placement::{Placement, Rect};
use crate::text::{Measure, Weight};
use crate::tokens as t;

/// An 8-bit colour with straight alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha.
    pub a: u8,
}

impl Rgba {
    /// From a generated `0xRRGGBBAA` token.
    pub const fn hex(v: u32) -> Self {
        Self {
            r: (v >> 24) as u8,
            g: (v >> 16) as u8,
            b: (v >> 8) as u8,
            a: v as u8,
        }
    }

    /// The same colour with its alpha scaled by `f`.
    pub fn scaled(self, f: f32) -> Self {
        Self {
            a: (f32::from(self.a) * f.clamp(0.0, 1.0)).round() as u8,
            ..self
        }
    }

    /// Fully transparent.
    pub const CLEAR: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
}

/// The caption text colour of `cfg`, opaque.
pub fn text_color(cfg: &Captions) -> Rgba {
    let [r, g, b] = hark_config::parse_hex_color(&cfg.text_color).unwrap_or([255; 3]);
    Rgba { r, g, b, a: 255 }
}

/// The caption band fill of `cfg`: its colour at its opacity.
pub fn band_fill(cfg: &Captions) -> Rgba {
    let [r, g, b] = hark_config::parse_hex_color(&cfg.background_color).unwrap_or([8; 3]);
    Rgba {
        r,
        g,
        b,
        a: (cfg.background.clamp(0.4, 1.0) * 255.0).round() as u8,
    }
}

/// Points between caption lines.
pub fn line_gap(cfg: &Captions) -> f32 {
    cfg.line_gap.min(16) as f32
}

/// A repeating opacity animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pulse {
    /// The mic dot: opacity swings between 0.35 and 1.
    Dot,
    /// One of the "working" dots, `phase` of a cycle behind the first.
    Dots(f32),
}

/// A filled, optionally outlined, rounded rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct RectItem {
    /// Frame.
    pub rect: Rect,
    /// Fill.
    pub fill: Rgba,
    /// Corner radius.
    pub radius: f32,
    /// Outline width and colour.
    pub border: Option<(f32, Rgba)>,
    /// Index of the button this rectangle belongs to.
    pub hit: Option<usize>,
    /// Fill while the pointer is over that button.
    pub hover: Option<Rgba>,
    /// Pulsing opacity.
    pub pulse: Option<Pulse>,
}

/// One line of text; a word of a caption, a label, a keycap legend.
#[derive(Debug, Clone, PartialEq)]
pub struct TextItem {
    /// Line box; the text is centred vertically in it.
    pub rect: Rect,
    /// The text.
    pub text: String,
    /// Size in points.
    pub size: f32,
    /// Inter weight.
    pub weight: Weight,
    /// Colour.
    pub color: Rgba,
    /// Centre horizontally in `rect` instead of starting at its left edge.
    pub center: bool,
    /// Position of this word in the caption, so new words can fade in.
    pub word: Option<usize>,
    /// Pulsing opacity.
    pub pulse: Option<Pulse>,
}

/// The green check of the "Cleaned up" chip.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckItem {
    /// Frame.
    pub rect: Rect,
    /// Stroke colour.
    pub color: Rgba,
}

/// One drawable.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A rectangle.
    Rect(RectItem),
    /// A run of text.
    Text(TextItem),
    /// The check mark.
    Check(CheckItem),
}

/// Where a button can be pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Hit rectangle.
    pub rect: Rect,
    /// What pressing it does.
    pub action: ButtonAction,
}

/// The whole overlay, laid out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// Window width, whole points.
    pub width: f32,
    /// Window height, whole points.
    pub height: f32,
    /// Drawables, back to front.
    pub items: Vec<Item>,
    /// Buttons in the order of [`ViewModel::action`].
    pub hits: Vec<Hit>,
}

impl Plan {
    /// Whether the window needs clicks.
    pub fn interactive(&self) -> bool {
        !self.hits.is_empty()
    }

    /// Whether anything in the plan pulses, so a backend that draws pulses itself must keep ticking.
    pub fn pulses(&self) -> bool {
        self.items.iter().any(|i| match i {
            Item::Rect(r) => r.pulse.is_some(),
            Item::Text(t) => t.pulse.is_some(),
            Item::Check(_) => false,
        })
    }

    /// The button under `(x, y)`.
    pub fn hit_at(&self, x: f32, y: f32) -> Option<usize> {
        self.hits.iter().position(|h| {
            x >= h.rect.x && x < h.rect.x + h.rect.w && y >= h.rect.y && y < h.rect.y + h.rect.h
        })
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

fn plain(rect: Rect, fill: Rgba, radius: f32) -> RectItem {
    RectItem {
        rect,
        fill,
        radius,
        border: None,
        hit: None,
        hover: None,
        pulse: None,
    }
}

fn text(rect_: Rect, s: &str, size: f32, weight: Weight, color: Rgba) -> TextItem {
    TextItem {
        rect: rect_,
        text: s.to_string(),
        size,
        weight,
        color,
        center: false,
        word: None,
        pulse: None,
    }
}

fn line_box(x: f32, cy: f32, w: f32, size: f32) -> Rect {
    let h = (size * 1.25).ceil();
    rect(x, cy - h / 2.0, w, h)
}

fn keycap(items: &mut Vec<Item>, x: f32, cy: f32, w: f32, label: &str, edge: Rgba, ink: Rgba) {
    let r = rect(x, cy - t::KEYCAP_HEIGHT / 2.0, w, t::KEYCAP_HEIGHT);
    items.push(Item::Rect(RectItem {
        border: Some((1.0, edge)),
        ..plain(r, Rgba::CLEAR, t::KEYCAP_RADIUS)
    }));
    items.push(Item::Text(TextItem {
        center: true,
        ..text(r, label, t::KEYCAP_TEXT_SIZE, Weight::SemiBold, ink)
    }));
}

fn keycap_width(key: &str, m: &dyn Measure) -> f32 {
    (m.width(key, t::KEYCAP_TEXT_SIZE, Weight::SemiBold) + 2.0 * t::KEYCAP_PADDING_X)
        .max(t::KEYCAP_MIN_WIDTH)
}

const METER_BARS: f32 = 5.0;

fn meter_width() -> f32 {
    METER_BARS * t::METER_BAR_WIDTH + (METER_BARS - 1.0) * t::METER_BAR_GAP
}

/// Height of a meter bar at `level` (0 to 100).
pub fn meter_bar_height(level: u8) -> f32 {
    let f = f32::from(level.min(100)) / 100.0;
    t::METER_MIN_HEIGHT + (t::METER_MAX_HEIGHT - t::METER_MIN_HEIGHT) * f
}

fn chip_width(chip: &Chip, m: &dyn Measure) -> f32 {
    let parts: f32 = chip
        .parts
        .iter()
        .map(|p| match p {
            ChipPart::Dot => t::DOT_SIZE,
            ChipPart::Check => t::CHECK_SIZE,
            ChipPart::Dots => {
                3.0 * m.width("\u{2022}", t::WORKING_DOT_SIZE, Weight::Medium)
                    + 2.0 * t::WORKING_DOT_GAP
            }
            ChipPart::Text(s) | ChipPart::Dim(s) => m.width(s, t::CHIP_TEXT_SIZE, Weight::Medium),
            ChipPart::Key(k) => keycap_width(k, m),
            ChipPart::Meter(_) => meter_width(),
        })
        .sum();
    let gaps = chip.parts.len().saturating_sub(1) as f32 * t::CHIP_GAP;
    2.0 * t::CHIP_PADDING_X + parts + gaps
}

fn push_chip(items: &mut Vec<Item>, chip: &Chip, x: f32, y: f32, m: &dyn Measure) {
    let w = chip_width(chip, m);
    let fill = Rgba::hex(if chip.subdued {
        t::CHIP_SUBDUED
    } else {
        t::CHIP
    });
    items.push(Item::Rect(plain(
        rect(x, y, w, t::CHIP_HEIGHT),
        fill,
        t::RADIUS_CHIP,
    )));
    let cy = y + t::CHIP_HEIGHT / 2.0;
    let mut cx = x + t::CHIP_PADDING_X;
    for part in &chip.parts {
        let advance = match part {
            ChipPart::Dot => {
                items.push(Item::Rect(RectItem {
                    pulse: Some(Pulse::Dot),
                    ..plain(
                        rect(cx, cy - t::DOT_SIZE / 2.0, t::DOT_SIZE, t::DOT_SIZE),
                        Rgba::hex(t::LIVE),
                        t::DOT_SIZE / 2.0,
                    )
                }));
                t::DOT_SIZE
            }
            ChipPart::Check => {
                items.push(Item::Check(CheckItem {
                    rect: rect(cx, cy - t::CHECK_SIZE / 2.0, t::CHECK_SIZE, t::CHECK_SIZE),
                    color: Rgba::hex(t::DONE),
                }));
                t::CHECK_SIZE
            }
            ChipPart::Dots => {
                let dot_w = m.width("\u{2022}", t::WORKING_DOT_SIZE, Weight::Medium);
                for (i, phase) in [0.0, 0.2, 0.4].into_iter().enumerate() {
                    let dx = cx + i as f32 * (dot_w + t::WORKING_DOT_GAP);
                    items.push(Item::Text(TextItem {
                        pulse: Some(Pulse::Dots(phase)),
                        ..text(
                            line_box(dx, cy, dot_w, t::WORKING_DOT_SIZE),
                            "\u{2022}",
                            t::WORKING_DOT_SIZE,
                            Weight::Medium,
                            Rgba::hex(t::CHIP_TEXT),
                        )
                    }));
                }
                3.0 * dot_w + 2.0 * t::WORKING_DOT_GAP
            }
            ChipPart::Text(s) | ChipPart::Dim(s) => {
                let dim = matches!(part, ChipPart::Dim(_));
                let color = if dim {
                    t::CHIP_TEXT_DIM
                } else if chip.subdued {
                    t::CHIP_TEXT_SUBDUED
                } else {
                    t::CHIP_TEXT
                };
                let w = m.width(s, t::CHIP_TEXT_SIZE, Weight::Medium);
                items.push(Item::Text(text(
                    line_box(cx, cy, w, t::CHIP_TEXT_SIZE),
                    s,
                    t::CHIP_TEXT_SIZE,
                    Weight::Medium,
                    Rgba::hex(color),
                )));
                w
            }
            ChipPart::Key(k) => {
                let w = keycap_width(k, m);
                keycap(
                    items,
                    cx,
                    cy,
                    w,
                    k,
                    Rgba::hex(t::KEY_EDGE),
                    Rgba::hex(t::CHIP_TEXT),
                );
                w
            }
            ChipPart::Meter(levels) => {
                for (i, level) in levels.iter().enumerate() {
                    let h = meter_bar_height(*level);
                    let bx = cx + i as f32 * (t::METER_BAR_WIDTH + t::METER_BAR_GAP);
                    items.push(Item::Rect(plain(
                        rect(bx, cy - h / 2.0, t::METER_BAR_WIDTH, h),
                        Rgba::hex(t::CHIP_TEXT),
                        t::METER_BAR_WIDTH / 2.0,
                    )));
                }
                meter_width()
            }
        };
        cx += advance + t::CHIP_GAP;
    }
}

fn band_width(line: &Line, size: f32, m: &dyn Measure) -> f32 {
    2.0 * t::BAND_PADDING_X
        + line
            .words
            .iter()
            .map(|w| w.gap + m.width(&w.text, size, Weight::Medium))
            .sum::<f32>()
}

fn push_band(
    items: &mut Vec<Item>,
    line: &Line,
    x: f32,
    y: f32,
    size: f32,
    (fill, ink): (Rgba, Rgba),
    m: &dyn Measure,
) {
    let h = size * t::BAND_LINE_HEIGHT;
    let w = band_width(line, size, m);
    items.push(Item::Rect(plain(rect(x, y, w, h), fill, t::RADIUS_CAPTION)));
    let cy = y + h / 2.0;
    let mut cx = x + t::BAND_PADDING_X;
    for (i, word) in line.words.iter().enumerate() {
        cx += word.gap;
        let ww = m.width(&word.text, size, Weight::Medium);
        let color = match word.style {
            SegStyle::Normal => ink,
            SegStyle::Dim => ink.scaled(t::DIM_OPACITY),
            SegStyle::Struck => Rgba::hex(t::STRUCK),
        };
        items.push(Item::Text(TextItem {
            word: Some(word.index),
            ..text(
                line_box(cx, cy, ww, size),
                &word.text,
                size,
                Weight::Medium,
                color,
            )
        }));
        if word.style == SegStyle::Struck {
            let join = if word.joined {
                line.words[i + 1].gap
            } else {
                0.0
            };
            items.push(Item::Rect(plain(
                rect(cx, cy, ww + join, t::STRIKE_THICKNESS),
                Rgba::hex(t::STRUCK),
                0.0,
            )));
        }
        cx += ww;
    }
}

fn ticker_height(size: f32) -> f32 {
    (size * 1.25).ceil() + 2.0 * t::TICKER_PADDING_Y
}

/// One caption pill line. The newest word ends at the right padding; the left
/// `TICKER_FADE` points fade the text out and anything further left is dropped, so no backend
/// needs a clip or a mask.
fn push_ticker(
    items: &mut Vec<Item>,
    tk: &Ticker,
    x: f32,
    y: f32,
    size: f32,
    (fill, ink): (Rgba, Rgba),
    m: &dyn Measure,
) {
    let h = ticker_height(size);
    items.push(Item::Rect(plain(rect(x, y, tk.width, h), fill, h / 2.0)));
    let total: f32 = tk
        .line
        .words
        .iter()
        .map(|w| w.gap + m.width(&w.text, size, Weight::Medium))
        .sum();
    let cy = y + h / 2.0;
    let fade_end = x + t::TICKER_FADE;
    let mut cx = x + tk.width - t::TICKER_PADDING_X - total;
    for word in &tk.line.words {
        cx += word.gap;
        let ww = m.width(&word.text, size, Weight::Medium);
        let color = match word.style {
            SegStyle::Dim => ink.scaled(t::DIM_OPACITY),
            _ => ink,
        };
        if cx >= fade_end {
            items.push(Item::Text(TextItem {
                word: Some(word.index),
                ..text(
                    line_box(cx, cy, ww, size),
                    &word.text,
                    size,
                    Weight::Medium,
                    color,
                )
            }));
        } else if cx + ww > x {
            let mut prefix = String::new();
            for ch in word.text.chars() {
                let px = cx + m.width(&prefix, size, Weight::Medium);
                let s = ch.to_string();
                let cw = m.width(&s, size, Weight::Medium);
                prefix.push(ch);
                let alpha = ((px + cw / 2.0 - x) / t::TICKER_FADE).clamp(0.0, 1.0);
                if px < x || alpha <= 0.02 {
                    continue;
                }
                items.push(Item::Text(TextItem {
                    word: Some(word.index),
                    ..text(
                        line_box(px, cy, cw, size),
                        &s,
                        size,
                        Weight::Medium,
                        color.scaled(alpha),
                    )
                }));
            }
        }
        cx += ww;
    }
}

fn pill_weight(kind: ButtonKind) -> Weight {
    if kind == ButtonKind::Primary {
        Weight::SemiBold
    } else {
        Weight::Regular
    }
}

fn push_pill(
    items: &mut Vec<Item>,
    hits: &mut Vec<Hit>,
    p: &Pill,
    x: f32,
    y: f32,
    m: &dyn Measure,
) {
    let w = pill_width(p, m);
    let primary = p.kind == ButtonKind::Primary;
    let index = hits.len();
    let frame = rect(x, y, w, t::PILL_HEIGHT);
    hits.push(Hit {
        rect: frame,
        action: p.action,
    });
    items.push(Item::Rect(RectItem {
        hit: Some(index),
        hover: Some(Rgba::hex(if primary {
            t::PRIMARY_HOVER
        } else {
            t::PILL_HOVER
        })),
        ..plain(
            frame,
            Rgba::hex(if primary { t::PRIMARY } else { t::PILL }),
            t::PILL_HEIGHT / 2.0,
        )
    }));
    let cy = y + t::PILL_HEIGHT / 2.0;
    let weight = pill_weight(p.kind);
    let label_w = m.width(&p.label, t::PILL_TEXT_SIZE, weight);
    let ink = if primary {
        t::PRIMARY_INK
    } else {
        t::PILL_TEXT
    };
    let mut cx = x + t::PILL_PADDING_X;
    items.push(Item::Text(text(
        line_box(cx, cy, label_w, t::PILL_TEXT_SIZE),
        &p.label,
        t::PILL_TEXT_SIZE,
        weight,
        Rgba::hex(ink),
    )));
    cx += label_w + t::PILL_GAP;
    if let Some(key) = &p.key {
        if primary {
            keycap(
                items,
                cx,
                cy,
                keycap_width(key, m),
                key,
                Rgba::hex(t::PRIMARY_KEY_EDGE),
                Rgba::hex(t::PRIMARY_KEY_TEXT),
            );
        } else {
            let kw = m.width(key, t::PILL_HINT_SIZE, Weight::Regular);
            items.push(Item::Text(text(
                line_box(cx, cy, kw, t::PILL_HINT_SIZE),
                key,
                t::PILL_HINT_SIZE,
                Weight::Regular,
                Rgba::hex(t::PILL_KEY_HINT),
            )));
        }
    }
}

fn toast_button_width(p: &Pill, m: &dyn Measure) -> f32 {
    let weight = if p.kind == ButtonKind::Accent {
        Weight::SemiBold
    } else {
        Weight::Regular
    };
    2.0 * t::TOAST_BUTTON_PADDING_X + m.width(&p.label, t::TOAST_TEXT_SIZE, weight)
}

fn toast_width(label: &str, buttons: &[Pill], m: &dyn Measure) -> f32 {
    let mut w = t::TOAST_PADDING_LEFT
        + m.width(label, t::TOAST_TEXT_SIZE, Weight::Regular)
        + t::TOAST_GAP
        + 2.0;
    for b in buttons {
        w += t::TOAST_GAP + toast_button_width(b, m);
    }
    w + t::TOAST_PADDING
}

fn push_toast(
    items: &mut Vec<Item>,
    hits: &mut Vec<Hit>,
    label: &str,
    buttons: &[Pill],
    x: f32,
    y: f32,
    m: &dyn Measure,
) {
    let w = toast_width(label, buttons, m);
    items.push(Item::Rect(plain(
        rect(x, y, w, t::TOAST_HEIGHT),
        Rgba::hex(t::PILL),
        t::TOAST_HEIGHT / 2.0,
    )));
    let cy = y + t::TOAST_HEIGHT / 2.0;
    let label_w = m.width(label, t::TOAST_TEXT_SIZE, Weight::Regular);
    let mut cx = x + t::TOAST_PADDING_LEFT;
    items.push(Item::Text(text(
        line_box(cx, cy, label_w, t::TOAST_TEXT_SIZE),
        label,
        t::TOAST_TEXT_SIZE,
        Weight::Regular,
        Rgba::hex(t::PILL_TEXT),
    )));
    cx += label_w + t::TOAST_GAP + 2.0;
    for b in buttons {
        cx += t::TOAST_GAP;
        let bw = toast_button_width(b, m);
        let accent = b.kind == ButtonKind::Accent;
        let frame = rect(cx, y + t::TOAST_PADDING, bw, t::TOAST_BUTTON_HEIGHT);
        let index = hits.len();
        hits.push(Hit {
            rect: frame,
            action: b.action,
        });
        items.push(Item::Rect(RectItem {
            hit: Some(index),
            hover: Some(Rgba::hex(t::TOAST_BUTTON_HOVER)),
            ..plain(frame, Rgba::CLEAR, t::TOAST_BUTTON_HEIGHT / 2.0)
        }));
        let weight = if accent {
            Weight::SemiBold
        } else {
            Weight::Regular
        };
        let tw = m.width(&b.label, t::TOAST_TEXT_SIZE, weight);
        items.push(Item::Text(text(
            line_box(cx + t::TOAST_BUTTON_PADDING_X, cy, tw, t::TOAST_TEXT_SIZE),
            &b.label,
            t::TOAST_TEXT_SIZE,
            weight,
            Rgba::hex(if accent { t::FOCUS } else { t::PILL_TEXT }),
        )));
        cx += bw;
    }
}

trait PushRow<'a> {
    fn push_row(&mut self, row: Row<'a>, gap: f32, w: f32, h: f32);
}

impl<'a> PushRow<'a> for Vec<(Row<'a>, f32, f32, f32)> {
    fn push_row(&mut self, row: Row<'a>, gap: f32, w: f32, h: f32) {
        self.push((row, gap, w, h));
    }
}

enum Row<'a> {
    Chips(&'a [Chip]),
    Band(&'a Line),
    Toast(&'a str, &'a [Pill]),
    Pills(&'a [Pill]),
    Ticker(&'a Ticker),
}

/// Lays out `vm` for `cfg`. Rows stack bottom-up like the Slint column: chips, caption bands,
/// the toast, its note, then the pill rows, 10 pt apart (bands touch). Each row hugs the edge
/// the alignment names.
pub fn layout(vm: &ViewModel, cfg: &Captions, m: &dyn Measure) -> Plan {
    let size = text_size(cfg);
    let align = Placement::from_config(cfg).align;
    let band_fill = band_fill(cfg);
    let ink = text_color(cfg);
    let line_gap = line_gap(cfg);

    // (row, gap above it, width, height)
    let mut rows: Vec<(Row, f32, f32, f32)> = Vec::new();
    let band_h = size * t::BAND_LINE_HEIGHT;

    if let Some(tk) = &vm.ticker {
        rows.push_row(Row::Ticker(tk), 0.0, tk.width, ticker_height(size));
    }
    if !vm.chips.is_empty() {
        let w = vm.chips.iter().map(|c| chip_width(c, m)).sum::<f32>()
            + vm.chips.len().saturating_sub(1) as f32 * t::CHIP_ROW_GAP;
        rows.push_row(Row::Chips(&vm.chips), 0.0, w, t::CHIP_HEIGHT);
    }
    let mut group_start = !vm.lines.is_empty();
    for line in &vm.lines {
        let gap = if group_start {
            t::SECTION_GAP
        } else {
            line_gap
        };
        group_start = false;
        rows.push_row(Row::Band(line), gap, band_width(line, size, m), band_h);
    }
    if let Some(toast) = &vm.toast {
        let w = toast_width(&toast.label, &toast.buttons, m);
        rows.push_row(
            Row::Toast(&toast.label, &toast.buttons),
            t::SECTION_GAP,
            w,
            t::TOAST_HEIGHT,
        );
        let mut first = true;
        for line in &toast.note {
            let gap = if first { t::SECTION_GAP } else { line_gap };
            first = false;
            rows.push_row(Row::Band(line), gap, band_width(line, size, m), band_h);
        }
    }
    for row in &vm.pills {
        let w = row.iter().map(|p| pill_width(p, m)).sum::<f32>()
            + row.len().saturating_sub(1) as f32 * t::PILL_GAP;
        rows.push_row(Row::Pills(row), t::SECTION_GAP, w, t::PILL_HEIGHT);
    }

    let width = rows.iter().map(|r| r.2).fold(0.0, f32::max).ceil();
    let mut y = 0.0;
    let mut items = Vec::new();
    let mut hits = Vec::new();
    for (i, (row, gap, w, h)) in rows.iter().enumerate() {
        if i > 0 {
            y += gap;
        }
        let x = match align {
            CaptionAlign::Left => 0.0,
            CaptionAlign::Center => (width - w) / 2.0,
            CaptionAlign::Right => width - w,
        };
        match row {
            Row::Chips(chips) => {
                let mut cx = x;
                for c in *chips {
                    push_chip(&mut items, c, cx, y, m);
                    cx += chip_width(c, m) + t::CHIP_ROW_GAP;
                }
            }
            Row::Band(line) => push_band(&mut items, line, x, y, size, (band_fill, ink), m),
            Row::Ticker(tk) => push_ticker(&mut items, tk, x, y, size, (band_fill, ink), m),
            Row::Toast(label, buttons) => {
                push_toast(&mut items, &mut hits, label, buttons, x, y, m)
            }
            Row::Pills(pills) => {
                let mut cx = x;
                for p in *pills {
                    push_pill(&mut items, &mut hits, p, cx, y, m);
                    cx += pill_width(p, m) + t::PILL_GAP;
                }
            }
        }
        y += h;
    }
    Plan {
        width,
        height: y.ceil(),
        items,
        hits,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use hark_config::{CaptionCorner, CaptionPosition};

    use super::*;
    use crate::model;
    use crate::text::tests::Fixed;
    use crate::view::{Caption, Notice, NoticeAction, View};

    fn cfg(align: CaptionAlign) -> Captions {
        Captions {
            position: CaptionPosition::Bottom,
            corner: CaptionCorner::Left,
            align,
            size: 20,
            lines: 2,
            background: 0.8,
            line_gap: 0,
            text_color: "#FFFFFF".into(),
            background_color: "#080808".into(),
        }
    }

    fn plan(view: &View, align: CaptionAlign) -> Plan {
        let c = cfg(align);
        layout(&model::build(view, &c, false, &Fixed), &c, &Fixed)
    }

    fn listening(text: &str) -> View {
        View::Listening {
            elapsed: Duration::from_secs(5),
            warming: false,
            toggle: false,
            shortcut: "fn".into(),
            app: Some("Notes".into()),
            caption: Caption {
                text: text.into(),
                stable_words: 2,
            },
            levels: [0, 25, 50, 75, 100],
        }
    }

    fn review() -> View {
        View::Review {
            app: Some("Notes".into()),
            raw: "um so I think we should uh go".into(),
            cleaned: "I think we should go.".into(),
            fixes: 2,
            shortcut: "fn".into(),
            copied: false,
        }
    }

    fn inserted(note: Option<&str>) -> View {
        View::Inserted {
            app: "Notes".into(),
            raw: "um hello".into(),
            cleaned: "Hello.".into(),
            note: note.map(str::to_string),
        }
    }

    fn rects(p: &Plan) -> Vec<&RectItem> {
        p.items
            .iter()
            .filter_map(|i| match i {
                Item::Rect(r) => Some(r),
                _ => None,
            })
            .collect()
    }

    fn texts(p: &Plan) -> Vec<&TextItem> {
        p.items
            .iter()
            .filter_map(|i| match i {
                Item::Text(t) => Some(t),
                _ => None,
            })
            .collect()
    }

    fn inside(r: Rect, p: &Plan) -> bool {
        r.x >= -0.01 && r.y >= -0.01 && r.x + r.w <= p.width + 0.01 && r.y + r.h <= p.height + 0.01
    }

    fn every_state() -> Vec<View> {
        vec![
            listening("hello there my friend"),
            View::Listening {
                elapsed: Duration::ZERO,
                warming: true,
                toggle: true,
                shortcut: "fn".into(),
                app: None,
                caption: Caption::default(),
                levels: [0; 5],
            },
            View::Working {
                app: Some("Notes".into()),
                caption: Caption {
                    text: "one two three".into(),
                    stable_words: 3,
                },
            },
            review(),
            inserted(None),
            inserted(Some("Clean-up was skipped.")),
            View::NothingHeard {
                shortcut: "fn".into(),
                toggle: false,
            },
            View::Notice(Notice::MicDenied),
            View::Notice(Notice::Problem {
                title: "The speech model didn't load".into(),
                body: "Hark couldn't open the model files.".into(),
                actions: vec![NoticeAction::OpenHarkSettings, NoticeAction::ShowLog],
            }),
            View::Hint("Nothing to undo".into()),
        ]
    }

    #[test]
    fn everything_stays_inside_the_window() {
        for align in [
            CaptionAlign::Left,
            CaptionAlign::Center,
            CaptionAlign::Right,
        ] {
            for view in every_state() {
                let p = plan(&view, align);
                assert!(p.width > 0.0 && p.height > 0.0, "{view:?}");
                for item in &p.items {
                    let r = match item {
                        Item::Rect(r) => r.rect,
                        Item::Text(t) => t.rect,
                        Item::Check(c) => c.rect,
                    };
                    assert!(
                        inside(r, &p),
                        "{view:?} {item:?} in {}x{}",
                        p.width,
                        p.height
                    );
                }
                for h in &p.hits {
                    assert!(inside(h.rect, &p), "{view:?} hit {h:?}");
                }
            }
        }
    }

    #[test]
    fn hits_match_the_view_model_buttons() {
        let c = cfg(CaptionAlign::Center);
        for view in every_state() {
            let vm = model::build(&view, &c, false, &Fixed);
            let p = layout(&vm, &c, &Fixed);
            for (i, hit) in p.hits.iter().enumerate() {
                assert_eq!(Some(hit.action), vm.action(i), "{view:?} button {i}");
            }
            assert_eq!(vm.action(p.hits.len()), None, "{view:?}");
            assert_eq!(p.interactive(), vm.interactive(), "{view:?}");
        }
    }

    #[test]
    fn listening_has_a_chip_row_then_bands_with_a_gap() {
        let p = plan(&listening("hello there"), CaptionAlign::Left);
        let rs = rects(&p);
        let chip = rs[0];
        assert_eq!(chip.rect.y, 0.0);
        assert_eq!(chip.rect.h, 26.0);
        assert_eq!(chip.rect.x, 0.0);
        let band = rs
            .iter()
            .find(|r| (r.rect.h - 30.0).abs() < 0.01)
            .expect("a band 1.5 x 20 tall");
        assert_eq!(band.rect.y, 26.0 + 10.0);
        assert_eq!(
            band.fill,
            Rgba {
                r: 8,
                g: 8,
                b: 8,
                a: 204
            }
        );
        assert_eq!(p.height, 26.0 + 10.0 + 30.0);
    }

    #[test]
    fn target_chip_sits_8_pt_right_of_the_listening_chip() {
        let p = plan(&listening("hi"), CaptionAlign::Left);
        let chips: Vec<_> = rects(&p)
            .into_iter()
            .filter(|r| r.rect.h == 26.0 && r.rect.y == 0.0)
            .collect();
        assert_eq!(chips.len(), 2);
        assert_eq!(chips[1].rect.x, chips[0].rect.x + chips[0].rect.w + 8.0);
        assert_eq!(chips[0].radius, 6.0);
        assert_eq!(chips[1].fill, Rgba::hex(t::CHIP_SUBDUED));
    }

    #[test]
    fn alignment_pins_rows_to_an_edge() {
        let long = listening(
            "a much longer sentence that fills the width of the window nicely and keeps going on and on",
        );
        for (align, check) in [
            (CaptionAlign::Left, 0),
            (CaptionAlign::Center, 1),
            (CaptionAlign::Right, 2),
        ] {
            let p = plan(&long, align);
            let chip = rects(&p)[0].rect;
            match check {
                0 => assert_eq!(chip.x, 0.0),
                1 => assert!((chip.x - (p.width - chip_row(&p)) / 2.0).abs() < 0.01),
                _ => assert!((chip.x + chip_row(&p) - p.width).abs() < 0.01),
            }
        }
    }

    fn chip_row(p: &Plan) -> f32 {
        let chips: Vec<_> = rects(p)
            .into_iter()
            .filter(|r| r.rect.h == 26.0 && r.rect.y == 0.0)
            .collect();
        chips.last().unwrap().rect.x + chips.last().unwrap().rect.w - chips[0].rect.x
    }

    #[test]
    fn long_captions_wrap_into_stacked_bands_that_touch() {
        let words = vec!["word"; 80].join(" ");
        let c = cfg(CaptionAlign::Left);
        let vm = model::build(&listening(&words), &c, false, &Fixed);
        assert_eq!(vm.lines.len(), 2);
        let p = layout(&vm, &c, &Fixed);
        let bands: Vec<_> = rects(&p)
            .into_iter()
            .filter(|r| (r.rect.h - 30.0).abs() < 0.01)
            .collect();
        assert_eq!(bands.len(), 2);
        assert_eq!(bands[1].rect.y, bands[0].rect.y + 30.0);
        assert!(bands.iter().all(|b| b.rect.w <= 1100.0 + 0.01));
    }

    #[test]
    fn a_narrow_screen_wraps_instead_of_clipping() {
        use crate::placement::{Placement, Screen};
        let c = cfg(CaptionAlign::Center);
        let screen = Screen {
            frame: Rect {
                x: 0.0,
                y: 0.0,
                w: 1024.0,
                h: 768.0,
            },
            visible: Rect {
                x: 0.0,
                y: 24.0,
                w: 1024.0,
                h: 744.0,
            },
        };
        let placement = Placement::from_config(&c).on_screen(screen);
        let words = vec!["word"; 80].join(" ");
        let view = listening(&words);
        let vm = model::build_with(&view, &c, false, &Fixed, placement);
        let p = layout(&vm, &c, &Fixed);
        assert!(p.width <= 1024.0 - 96.0, "{}", p.width);
        let full = layout(&model::build(&view, &c, false, &Fixed), &c, &Fixed);
        assert!(full.width > 1024.0 - 96.0);
        let long = View::Notice(Notice::MicDenied);
        let vm = model::build_with(&long, &c, false, &Fixed, placement);
        assert!(layout(&vm, &c, &Fixed).width <= 1024.0 - 96.0);
    }

    fn plan_with(view: &View, c: &Captions) -> Plan {
        layout(&model::build(view, c, false, &Fixed), c, &Fixed)
    }

    fn band_ys(p: &Plan) -> Vec<f32> {
        rects(p)
            .iter()
            .filter(|r| (r.rect.h - 30.0).abs() < 0.01)
            .map(|r| r.rect.y)
            .collect()
    }

    #[test]
    fn line_gap_spaces_bands_apart() {
        let text = &"word ".repeat(60);
        let mut c = cfg(CaptionAlign::Left);
        let flat = band_ys(&plan_with(&listening(text), &c));
        assert!(flat.len() >= 2);
        assert_eq!(flat[1] - flat[0], 30.0);
        c.line_gap = 7;
        let p = plan_with(&listening(text), &c);
        let ys = band_ys(&p);
        assert_eq!(ys.len(), flat.len());
        assert_eq!(ys[1] - ys[0], 37.0);
        assert_eq!(
            p.height,
            plan_with(&listening(text), &cfg(CaptionAlign::Left)).height
                + 7.0 * (ys.len() - 1) as f32
        );
    }

    #[test]
    fn colours_come_from_the_config() {
        let mut c = cfg(CaptionAlign::Left);
        c.text_color = "#FFD60A".into();
        c.background_color = "#0A1F44".into();
        let p = plan_with(&listening("hello there friend and more"), &c);
        let band = rects(&p)
            .into_iter()
            .find(|r| (r.rect.h - 30.0).abs() < 0.01)
            .unwrap();
        assert_eq!(
            band.fill,
            Rgba {
                r: 0x0A,
                g: 0x1F,
                b: 0x44,
                a: 204
            }
        );
        let words: Vec<_> = texts(&p).into_iter().filter(|t| t.word.is_some()).collect();
        let ink = Rgba {
            r: 0xFF,
            g: 0xD6,
            b: 0x0A,
            a: 255,
        };
        assert_eq!(words[0].color, ink);
        let dim = words.iter().find(|w| w.color.a < 255).unwrap();
        assert_eq!((dim.color.r, dim.color.g, dim.color.b), (0xFF, 0xD6, 0x0A));
        assert_eq!(dim.color.a, (255.0 * t::DIM_OPACITY).round() as u8);
    }

    #[test]
    fn words_carry_their_index_and_dim_unsettled_ones() {
        let p = plan(&listening("one two three four"), CaptionAlign::Left);
        let words: Vec<_> = texts(&p).into_iter().filter(|t| t.word.is_some()).collect();
        assert_eq!(words.len(), 4);
        assert_eq!(
            words.iter().map(|w| w.word.unwrap()).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert_eq!(words[0].color.a, 255);
        assert_eq!(words[3].color.a, (255.0 * 0.55f32).round() as u8);
        assert!(words[1].rect.x + words[1].rect.w < words[2].rect.x);
    }

    #[test]
    fn struck_words_get_a_line_that_joins_neighbours() {
        let c = cfg(CaptionAlign::Left);
        let v = View::Inserted {
            app: "Notes".into(),
            raw: "um uh hello".into(),
            cleaned: "Hello".into(),
            note: None,
        };
        let vm = model::build(&v, &c, true, &Fixed);
        let p = layout(&vm, &c, &Fixed);
        let strikes: Vec<_> = rects(&p).into_iter().filter(|r| r.rect.h == 1.5).collect();
        assert_eq!(strikes.len(), 2);
        let words: Vec<_> = texts(&p).into_iter().filter(|t| t.word.is_some()).collect();
        assert_eq!(words[0].color, Rgba::hex(t::STRUCK));
        let gap = words[1].rect.x - (words[0].rect.x + words[0].rect.w);
        assert!((strikes[0].rect.w - (words[0].rect.w + gap)).abs() < 0.01);
        assert!((strikes[1].rect.w - words[1].rect.w).abs() < 0.01);
    }

    #[test]
    fn pulses_mark_the_dot_and_the_working_dots() {
        let p = plan(&listening("hi"), CaptionAlign::Left);
        assert_eq!(
            rects(&p)
                .iter()
                .filter(|r| r.pulse == Some(Pulse::Dot))
                .count(),
            1
        );
        let w = plan(
            &View::Working {
                app: None,
                caption: Caption::default(),
            },
            CaptionAlign::Left,
        );
        let phases: Vec<_> = texts(&w).iter().filter_map(|t| t.pulse).collect();
        assert_eq!(
            phases,
            vec![Pulse::Dots(0.0), Pulse::Dots(0.2), Pulse::Dots(0.4)]
        );
    }

    #[test]
    fn review_has_pill_hits_in_a_row_8_pt_apart() {
        let p = plan(&review(), CaptionAlign::Left);
        assert_eq!(p.hits.len(), 4);
        for h in &p.hits {
            assert_eq!(h.rect.h, 40.0);
        }
        assert_eq!(p.hits[1].rect.x, p.hits[0].rect.x + p.hits[0].rect.w + 8.0);
        let bands_bottom = 26.0 + 10.0 + 30.0 * 1.0;
        assert!(p.hits[0].rect.y >= bands_bottom + 10.0 - 0.01);
        assert_eq!(p.height, p.hits[0].rect.y + 40.0);
        let primary = rects(&p)
            .into_iter()
            .find(|r| r.hit == Some(0))
            .expect("primary pill");
        assert_eq!(primary.fill, Rgba::hex(t::PRIMARY));
        assert_eq!(primary.hover, Some(Rgba::hex(t::PRIMARY_HOVER)));
        assert_eq!(primary.radius, 20.0);
    }

    #[test]
    fn toast_buttons_sit_inside_the_toast() {
        let p = plan(&inserted(None), CaptionAlign::Left);
        assert_eq!(p.hits.len(), 2);
        assert_eq!(p.height, 44.0);
        let toast = rects(&p)[0].rect;
        for h in &p.hits {
            assert_eq!(h.rect.h, 36.0);
            assert_eq!(h.rect.y, 4.0);
            assert!(h.rect.x + h.rect.w <= toast.x + toast.w);
        }
        assert!(p.hits[1].rect.x >= p.hits[0].rect.x + p.hits[0].rect.w + 4.0 - 0.01);
    }

    #[test]
    fn a_toast_note_is_a_band_below_the_toast() {
        let p = plan(&inserted(Some("Clean-up was skipped.")), CaptionAlign::Left);
        assert_eq!(p.height, 44.0 + 10.0 + 30.0);
    }

    #[test]
    fn hint_has_no_hits_and_one_band() {
        let p = plan(&View::Hint("Nothing to undo".into()), CaptionAlign::Center);
        assert!(p.hits.is_empty());
        assert_eq!(p.height, 30.0);
        assert_eq!(p.hit_at(5.0, 5.0), None);
    }

    #[test]
    fn hit_at_finds_the_pill_under_the_pointer() {
        let p = plan(&review(), CaptionAlign::Left);
        for (i, h) in p.hits.iter().enumerate() {
            assert_eq!(p.hit_at(h.rect.x + 1.0, h.rect.y + 1.0), Some(i));
        }
        assert_eq!(p.hit_at(-1.0, -1.0), None);
    }

    #[test]
    fn many_pills_wrap_into_rows_10_pt_apart() {
        let p = plan(
            &View::Notice(Notice::Problem {
                title: "t".repeat(20),
                body: "b".into(),
                actions: vec![NoticeAction::OpenHarkSettings; 12],
            }),
            CaptionAlign::Left,
        );
        let ys: Vec<f32> = p.hits.iter().map(|h| h.rect.y).collect();
        let mut rows: Vec<f32> = ys.clone();
        rows.dedup();
        assert!(rows.len() >= 2, "{rows:?}");
        assert_eq!(rows[1] - rows[0], 40.0 + 10.0);
    }

    #[test]
    fn rgba_from_token() {
        assert_eq!(
            Rgba::hex(0xFF5A5FFF),
            Rgba {
                r: 255,
                g: 90,
                b: 95,
                a: 255
            }
        );
        assert_eq!(Rgba::hex(0x080808C7).scaled(0.5).a, 100);
    }

    fn compact_cfg() -> Captions {
        Captions {
            position: CaptionPosition::Compact,
            ..cfg(CaptionAlign::Left)
        }
    }

    fn compact_plan(view: &View) -> Plan {
        let c = compact_cfg();
        layout(&model::build(view, &c, false, &Fixed), &c, &Fixed)
    }

    fn meter_bars(p: &Plan) -> Vec<&RectItem> {
        rects(p)
            .into_iter()
            .filter(|r| (r.rect.w - 3.0).abs() < 0.01 && r.fill == Rgba::hex(t::CHIP_TEXT))
            .collect()
    }

    #[test]
    fn listening_chip_ends_with_five_meter_bars() {
        let p = plan(&listening("hello"), CaptionAlign::Left);
        let bars = meter_bars(&p);
        assert_eq!(bars.len(), 5);
        let heights: Vec<f32> = bars.iter().map(|b| b.rect.h).collect();
        assert_eq!(heights, vec![4.0, 6.0, 8.0, 10.0, 12.0]);
        for pair in bars.windows(2) {
            assert_eq!(pair[1].rect.x - pair[0].rect.x, 5.0);
        }
        let chip = rects(&p)[0];
        let last = bars[4].rect;
        assert!(last.x + last.w <= chip.rect.x + chip.rect.w - 10.0 + 0.01);
        let cy = chip.rect.y + chip.rect.h / 2.0;
        for b in &bars {
            assert!((b.rect.y + b.rect.h / 2.0 - cy).abs() < 0.01);
        }
    }

    #[test]
    fn the_meter_is_absent_while_warming_and_after_listening() {
        let warming = View::Listening {
            elapsed: Duration::ZERO,
            warming: true,
            toggle: false,
            shortcut: "fn".into(),
            app: None,
            caption: Caption::default(),
            levels: [100; 5],
        };
        assert!(meter_bars(&plan(&warming, CaptionAlign::Left)).is_empty());
        assert!(meter_bars(&plan(&review(), CaptionAlign::Left)).is_empty());
    }

    #[test]
    fn compact_listening_is_one_pill_line_without_chips() {
        let p = compact_plan(&listening("hello there my friend"));
        assert_eq!(p.width, 380.0);
        assert_eq!(p.height, 37.0);
        let rs = rects(&p);
        assert_eq!(rs.len(), 1, "only the pill");
        assert_eq!(rs[0].radius, 37.0 / 2.0);
        assert!(meter_bars(&p).is_empty());
        assert!(!p.interactive());
    }

    #[test]
    fn compact_newest_word_ends_at_the_right_padding() {
        let p = compact_plan(&listening("hello there my friend"));
        let last = texts(&p).into_iter().next_back().unwrap();
        assert_eq!(last.text, "friend");
        assert_eq!(last.rect.x + last.rect.w, 380.0 - 16.0);
        assert_eq!(last.color.a, 140, "unsettled words are dim");
    }

    #[test]
    fn compact_clips_and_fades_older_words_on_the_left() {
        let long = (0..30)
            .map(|i| format!("word{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let p = compact_plan(&listening(&long));
        assert!(inside(
            p.items.iter().map(item_rect).fold(None, union).unwrap(),
            &p
        ));
        let ts = texts(&p);
        assert!(ts.iter().all(|t| t.rect.x >= 0.0));
        let newest = ts.last().unwrap();
        assert_eq!(newest.text, "word29");
        assert!(
            ts.iter().all(|t| !t.text.starts_with("word0")),
            "oldest dropped"
        );
        let faded: Vec<&&TextItem> = ts.iter().filter(|t| t.rect.x < 40.0).collect();
        assert!(faded.len() > 1);
        assert!(
            faded
                .iter()
                .all(|t| t.text.chars().count() == 1 && t.color.a < 255)
        );
        let alphas: Vec<u8> = faded.iter().map(|t| t.color.a).collect();
        assert!(alphas.windows(2).all(|w| w[0] <= w[1]), "{alphas:?}");
        assert!(
            ts.iter()
                .filter(|t| t.rect.x >= 40.0)
                .all(|t| t.color.a >= 140)
        );
    }

    #[test]
    fn compact_with_no_words_shows_a_dim_placeholder() {
        let v = View::Listening {
            elapsed: Duration::ZERO,
            warming: false,
            toggle: false,
            shortcut: "fn".into(),
            app: None,
            caption: Caption::default(),
            levels: [0; 5],
        };
        let p = compact_plan(&v);
        let ts = texts(&p);
        assert_eq!(ts.len(), 1);
        assert_eq!(ts[0].text, "Listening");
        assert!(ts[0].color.a < 255);
    }

    #[test]
    fn compact_falls_back_to_the_normal_layout_for_other_states() {
        for view in [review(), inserted(None), View::Notice(Notice::MicDenied)] {
            let c = compact_cfg();
            let vm = model::build(&view, &c, false, &Fixed);
            assert!(vm.ticker.is_none(), "{view:?}");
            let normal = Captions {
                position: CaptionPosition::Bottom,
                align: CaptionAlign::Center,
                ..c.clone()
            };
            assert_eq!(
                layout(&vm, &c, &Fixed),
                layout(
                    &model::build(&view, &normal, false, &Fixed),
                    &normal,
                    &Fixed
                ),
                "{view:?}"
            );
        }
    }

    fn item_rect(i: &Item) -> Rect {
        match i {
            Item::Rect(r) => r.rect,
            Item::Text(t) => t.rect,
            Item::Check(c) => c.rect,
        }
    }

    fn union(a: Option<Rect>, b: Rect) -> Option<Rect> {
        Some(a.map_or(b, |a| {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            Rect {
                x,
                y,
                w: (a.x + a.w).max(b.x + b.w) - x,
                h: (a.y + a.h).max(b.y + b.h) - y,
            }
        }))
    }
}
