//! Maps a [`ViewModel`] onto the Slint component.

use std::rc::Rc;

use hark_config::{CaptionAlign, Captions};
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::layout;
use crate::model::{self, ButtonKind, ChipPart, Line, Pill, SegStyle, ViewModel};

slint::include_modules!();

fn model_of<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn line_data(line: &Line, alpha: &dyn Fn(usize) -> f32) -> LineData {
    let words: Vec<WordData> = line
        .words
        .iter()
        .enumerate()
        .map(|(i, w)| WordData {
            text: SharedString::from(w.text.as_str()),
            style: match w.style {
                SegStyle::Normal => 0,
                SegStyle::Dim => 1,
                SegStyle::Struck => 2,
            },
            gap: w.gap,
            join: if w.joined { line.words[i + 1].gap } else { 0.0 },
            alpha: alpha(w.index),
        })
        .collect();
    LineData {
        words: model_of(words),
    }
}

fn pill_data(p: &Pill, index: usize) -> PillData {
    PillData {
        label: p.label.as_str().into(),
        key: p.key.as_deref().unwrap_or("").into(),
        kind: match p.kind {
            ButtonKind::Normal => 0,
            ButtonKind::Primary => 1,
            ButtonKind::Accent => 2,
        },
        index: index as i32,
    }
}

/// Push `vm` and the style settings of `cfg` into the window. `alpha` gives the opacity of the
/// word at an index, for fading new words in.
pub fn apply(ui: &OverlayWindow, vm: &ViewModel, cfg: &Captions, alpha: &dyn Fn(usize) -> f32) {
    let chips: Vec<ChipData> = vm
        .chips
        .iter()
        .map(|c| {
            let parts: Vec<PartData> = c
                .parts
                .iter()
                .map(|p| {
                    let (kind, text) = match p {
                        ChipPart::Dot => (0, ""),
                        ChipPart::Check => (1, ""),
                        ChipPart::Dots => (2, ""),
                        ChipPart::Text(t) => (3, t.as_str()),
                        ChipPart::Dim(t) => (4, t.as_str()),
                        ChipPart::Key(t) => (5, t.as_str()),
                    };
                    PartData {
                        kind,
                        text: text.into(),
                    }
                })
                .collect();
            ChipData {
                parts: model_of(parts),
                subdued: c.subdued,
            }
        })
        .collect();
    ui.set_chips(model_of(chips));
    ui.set_lines(model_of(
        vm.lines.iter().map(|l| line_data(l, alpha)).collect(),
    ));

    let mut next = 0;
    ui.set_has_toast(vm.toast.is_some());
    if let Some(toast) = &vm.toast {
        ui.set_toast_label(toast.label.as_str().into());
        let buttons: Vec<PillData> = toast
            .buttons
            .iter()
            .map(|b| {
                next += 1;
                pill_data(b, next - 1)
            })
            .collect();
        ui.set_toast_buttons(model_of(buttons));
        ui.set_toast_note(model_of(
            toast.note.iter().map(|l| line_data(l, alpha)).collect(),
        ));
    } else {
        ui.set_toast_note(model_of(Vec::new()));
    }
    let rows: Vec<PillRowData> = vm
        .pills
        .iter()
        .map(|row| {
            let pills: Vec<PillData> = row
                .iter()
                .map(|p| {
                    next += 1;
                    pill_data(p, next - 1)
                })
                .collect();
            PillRowData {
                pills: model_of(pills),
            }
        })
        .collect();
    ui.set_pill_rows(model_of(rows));

    ui.set_align(match crate::placement::Placement::from_config(cfg).align {
        CaptionAlign::Left => 0,
        CaptionAlign::Center => 1,
        CaptionAlign::Right => 2,
    });
    ui.set_caption_size(model::text_size(cfg));
    let fill = layout::band_fill(cfg);
    ui.set_band_fill(Color::from_argb_u8(fill.a, fill.r, fill.g, fill.b));
    let ink = layout::text_color(cfg);
    ui.set_text_color(Color::from_rgb_u8(ink.r, ink.g, ink.b));
    ui.set_line_gap(layout::line_gap(cfg));
}

/// Size the window to its content. Returns the logical size.
pub fn fit(ui: &OverlayWindow) -> (f32, f32) {
    let size = (
        ui.get_content_width().ceil(),
        ui.get_content_height().ceil(),
    );
    ui.set_window_width(size.0);
    ui.set_window_height(size.1);
    size
}
