//! Maps a [`ViewModel`] onto the Slint component.

use std::rc::Rc;

use hark_config::{CaptionAlign, Captions};
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::model::{self, ButtonKind, Icon, Line, SegStyle, Tone, ViewModel};

slint::include_modules!();

fn seg_data(line: &Line) -> LineData {
    let segs: Vec<SegData> = line
        .segs
        .iter()
        .map(|s| SegData {
            text: SharedString::from(s.text.as_str()),
            style: match s.style {
                SegStyle::Normal => 0,
                SegStyle::Dim => 1,
                SegStyle::Struck => 2,
            },
            gap: s.gap,
        })
        .collect();
    LineData {
        segs: ModelRc::from(Rc::new(VecModel::from(segs))),
    }
}

fn lines_model(lines: &[Line]) -> ModelRc<LineData> {
    let data: Vec<LineData> = lines.iter().map(seg_data).collect();
    ModelRc::from(Rc::new(VecModel::from(data)))
}

/// Push `vm` and the style settings of `cfg` into the window.
pub fn apply(ui: &OverlayWindow, vm: &ViewModel, cfg: &Captions) {
    ui.set_has_chip(vm.chip.is_some());
    if let Some(chip) = &vm.chip {
        ui.set_chip(ChipData {
            text: chip.text.as_str().into(),
            tone: match chip.tone {
                Tone::Plain => 0,
                Tone::Live => 1,
                Tone::Working => 2,
            },
        });
    }
    ui.set_lines(lines_model(&vm.lines));
    ui.set_has_card(vm.card.is_some());
    if let Some(card) = &vm.card {
        let buttons: Vec<ButtonData> = card
            .buttons
            .iter()
            .map(|b| ButtonData {
                label: b.label.as_str().into(),
                key: b.key.unwrap_or("").into(),
                kind: match b.kind {
                    ButtonKind::Normal => 0,
                    ButtonKind::Primary => 1,
                    ButtonKind::Link => 2,
                },
            })
            .collect();
        ui.set_card(CardData {
            icon: match card.icon {
                None | Some(Icon::None) => 0,
                Some(Icon::Check) => 1,
                Some(Icon::Alert) => 2,
            },
            title: card.title.as_str().into(),
            body: lines_model(&card.body),
            body_size: card.body_size,
            body_muted: card.body_muted,
            buttons: ModelRc::from(Rc::new(VecModel::from(buttons))),
            compact: card.compact,
        });
    }
    ui.set_align(match crate::placement::Placement::from_config(cfg).align {
        CaptionAlign::Left => 0,
        CaptionAlign::Center => 1,
        CaptionAlign::Right => 2,
    });
    ui.set_caption_size(model::text_size(cfg));
    let alpha = (cfg.background.clamp(0.4, 1.0) * 255.0).round() as u8;
    ui.set_band_fill(Color::from_argb_u8(alpha, 8, 8, 8));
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
