//! Turns a [`View`] into the flat view model the renderer draws: status chips, caption bands,
//! action pills and the inserted toast. All text is wrapped here, so the renderer needs no
//! measuring.

use std::time::Duration;

use hark_config::{CaptionPosition, Captions};

use crate::diff::original_tokens;
use crate::placement::{COMPACT_WIDTH, Placement};
use crate::text::{Measure, Weight, wrap};
use crate::tokens::{
    BAND_PADDING_X, KEYCAP_MIN_WIDTH, KEYCAP_PADDING_X, KEYCAP_TEXT_SIZE, PILL_GAP, PILL_HINT_SIZE,
    PILL_PADDING_X, PILL_TEXT_SIZE,
};
use crate::view::{Caption, Levels, Notice, NoticeAction, OverlayAction, View};

/// How long the inserted toast stays.
pub const TOAST_TIMEOUT: Duration = Duration::from_secs(5);
/// How long "Didn't catch that" stays.
pub const NOTHING_HEARD_TIMEOUT: Duration = Duration::from_secs(2);

/// How long a [`View::Hint`] stays.
pub const HINT_TIMEOUT: Duration = Duration::from_millis(2500);

const MAX_LINES: u32 = 4;

/// One piece of a status chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChipPart {
    /// Pulsing red dot: the mic is live.
    Dot,
    /// Green check: done.
    Check,
    /// Three pulsing dots: working.
    Dots,
    /// Full-strength text.
    Text(String),
    /// Dimmed text.
    Dim(String),
    /// Shortcut drawn as a keycap.
    Key(String),
    /// Level meter: five bars, each 0 to 100.
    Meter(Levels),
}

/// A status chip above the captions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// Contents, left to right.
    pub parts: Vec<ChipPart>,
    /// Quieter chip, used for the target app.
    pub subdued: bool,
}

/// How a word is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegStyle {
    /// Full strength.
    Normal,
    /// 55% opacity: not settled yet.
    Dim,
    /// Removed by clean-up: grey and struck through.
    Struck,
}

/// One word of a caption band.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    /// The word.
    pub text: String,
    /// Drawing style.
    pub style: SegStyle,
    /// Space in px before this word (zero for the first word of a line).
    pub gap: f32,
    /// Position in the whole text, used to fade in new words.
    pub index: usize,
    /// The strike-through continues into the next word.
    pub joined: bool,
}

/// One wrapped line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    /// Words left to right.
    pub words: Vec<Word>,
}

/// Pill emphasis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Black pill.
    Normal,
    /// The one primary action (white).
    Primary,
    /// Blue text inside the toast.
    Accent,
}

/// What a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    /// Report an action to the caller.
    Emit(OverlayAction),
    /// Switch between cleaned and original text, inside the overlay.
    ToggleOriginal,
}

/// An action pill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pill {
    /// Label.
    pub label: String,
    /// Shortcut hint, such as `fn` or `esc`.
    pub key: Option<String>,
    /// Emphasis.
    pub kind: ButtonKind,
    /// What it does.
    pub action: ButtonAction,
}

/// The one-pill confirmation after inserting.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// "Inserted into Notes".
    pub label: String,
    /// Undo and Show original.
    pub buttons: Vec<Pill>,
    /// A band under the pill, such as why clean-up was skipped.
    pub note: Vec<Line>,
}

/// The compact caption: every word on one line inside a fixed-width pill.
#[derive(Debug, Clone, PartialEq)]
pub struct Ticker {
    /// All words, left to right; the layout clips the oldest.
    pub line: Line,
    /// Pill width.
    pub width: f32,
}

/// Everything the renderer draws.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModel {
    /// The one-line compact caption; replaces chips and bands.
    pub ticker: Option<Ticker>,
    /// Status chips, one row.
    pub chips: Vec<Chip>,
    /// Caption band lines, oldest first.
    pub lines: Vec<Line>,
    /// Action pills, wrapped into rows.
    pub pills: Vec<Vec<Pill>>,
    /// Inserted confirmation; replaces everything else.
    pub toast: Option<Toast>,
    /// Hide after this long.
    pub timeout: Option<Duration>,
}

impl ViewModel {
    /// Buttons need clicks; otherwise the window is click-through.
    pub fn interactive(&self) -> bool {
        self.toast.is_some() || !self.pills.is_empty()
    }

    /// The action of the button with flat `index`: toast buttons first, then pills row by row.
    pub fn action(&self, index: usize) -> Option<ButtonAction> {
        self.toast
            .iter()
            .flat_map(|t| t.buttons.iter())
            .chain(self.pills.iter().flatten())
            .nth(index)
            .map(|p| p.action)
    }
}

/// Visible caption lines for a `[captions]` section, clamped to the supported 1 to 4.
pub fn visible_lines(cfg: &Captions) -> usize {
    cfg.lines.clamp(1, MAX_LINES) as usize
}

/// Caption text size in px, clamped to the supported 14 to 40.
pub fn text_size(cfg: &Captions) -> f32 {
    cfg.size.clamp(14, 40) as f32
}

/// Group words into wrapped lines.
fn style_lines(
    words: &[(&str, SegStyle)],
    width: f32,
    size: f32,
    measure: &dyn Measure,
) -> Vec<Line> {
    let plain: Vec<&str> = words.iter().map(|(w, _)| *w).collect();
    let space = measure.width(" ", size, Weight::Medium);
    wrap(&plain, width, size, Weight::Medium, measure)
        .into_iter()
        .map(|range| {
            let last = range.end;
            let line = range
                .clone()
                .map(|i| Word {
                    text: words[i].0.to_string(),
                    style: words[i].1,
                    gap: if i == range.start { 0.0 } else { space },
                    index: i,
                    joined: i + 1 < last
                        && words[i].1 == SegStyle::Struck
                        && words[i + 1].1 == SegStyle::Struck,
                })
                .collect();
            Line { words: line }
        })
        .collect()
}

fn caption_lines(
    caption: &Caption,
    cfg: &Captions,
    placement: Placement,
    measure: &dyn Measure,
) -> Vec<Line> {
    let words: Vec<(&str, SegStyle)> = caption
        .text
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| {
            let style = if i < caption.stable_words {
                SegStyle::Normal
            } else {
                SegStyle::Dim
            };
            (w, style)
        })
        .collect();
    let width = placement.max_width - 2.0 * BAND_PADDING_X;
    let mut lines = style_lines(&words, width, text_size(cfg), measure);
    let skip = lines.len().saturating_sub(visible_lines(cfg));
    lines.drain(..skip);
    lines
}

fn plain_lines(
    text: &str,
    cfg: &Captions,
    placement: Placement,
    measure: &dyn Measure,
) -> Vec<Line> {
    let words: Vec<(&str, SegStyle)> = text
        .split_whitespace()
        .map(|w| (w, SegStyle::Normal))
        .collect();
    let width = placement.max_width - 2.0 * BAND_PADDING_X;
    style_lines(&words, width, text_size(cfg), measure)
}

fn original_lines(
    raw: &str,
    cleaned: &str,
    cfg: &Captions,
    placement: Placement,
    measure: &dyn Measure,
) -> Vec<Line> {
    let tokens = original_tokens(raw, cleaned);
    let words: Vec<(&str, SegStyle)> = tokens
        .iter()
        .map(|t| {
            let style = if t.removed {
                SegStyle::Struck
            } else {
                SegStyle::Normal
            };
            (t.text.as_str(), style)
        })
        .collect();
    let width = placement.max_width - 2.0 * BAND_PADDING_X;
    style_lines(&words, width, text_size(cfg), measure)
}

fn pill(label: &str, kind: ButtonKind, action: ButtonAction, key: Option<&str>) -> Pill {
    Pill {
        label: label.to_string(),
        key: key.map(str::to_string),
        kind,
        action,
    }
}

fn emit(label: &str, kind: ButtonKind, action: OverlayAction, key: Option<&str>) -> Pill {
    pill(label, kind, ButtonAction::Emit(action), key)
}

pub(crate) fn pill_width(p: &Pill, measure: &dyn Measure) -> f32 {
    let weight = if p.kind == ButtonKind::Primary {
        Weight::SemiBold
    } else {
        Weight::Regular
    };
    let mut w = 2.0 * PILL_PADDING_X + measure.width(&p.label, PILL_TEXT_SIZE, weight);
    if let Some(key) = &p.key {
        w += PILL_GAP;
        w += if p.kind == ButtonKind::Primary {
            (measure.width(key, KEYCAP_TEXT_SIZE, Weight::SemiBold) + 2.0 * KEYCAP_PADDING_X)
                .max(KEYCAP_MIN_WIDTH)
        } else {
            measure.width(key, PILL_HINT_SIZE, Weight::Regular)
        };
    }
    w
}

fn pill_rows(pills: Vec<Pill>, max_width: f32, measure: &dyn Measure) -> Vec<Vec<Pill>> {
    let mut rows: Vec<Vec<Pill>> = Vec::new();
    let mut used = 0.0;
    for p in pills {
        let w = pill_width(&p, measure);
        match rows.last_mut() {
            Some(row) if used + PILL_GAP + w <= max_width => {
                row.push(p);
                used += PILL_GAP + w;
            }
            _ => {
                rows.push(vec![p]);
                used = w;
            }
        }
    }
    rows
}

fn minutes_seconds(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

fn chip(parts: Vec<ChipPart>) -> Chip {
    Chip {
        parts,
        subdued: false,
    }
}

fn target_chip(app: &Option<String>) -> Option<Chip> {
    app.as_ref().map(|a| Chip {
        parts: vec![ChipPart::Text(format!("\u{2192} {a}"))],
        subdued: true,
    })
}

fn chips(first: Chip, app: &Option<String>) -> Vec<Chip> {
    std::iter::once(first).chain(target_chip(app)).collect()
}

fn listening_chip(
    elapsed: Duration,
    warming: bool,
    toggle: bool,
    shortcut: &str,
    levels: Levels,
) -> Chip {
    let timer = ChipPart::Dim(minutes_seconds(elapsed));
    if warming {
        return chip(vec![
            ChipPart::Dot,
            ChipPart::Text("Listening \u{b7} getting ready".into()),
            timer,
        ]);
    }
    let how = if toggle {
        "\u{b7} tap"
    } else {
        "\u{b7} release"
    };
    chip(vec![
        ChipPart::Dot,
        ChipPart::Text("Listening".into()),
        timer,
        ChipPart::Dim(how.into()),
        ChipPart::Key(shortcut.to_string()),
        ChipPart::Dim("to finish".into()),
        ChipPart::Meter(levels),
    ])
}

fn dismiss() -> Pill {
    emit(
        "Dismiss",
        ButtonKind::Normal,
        OverlayAction::Dismiss,
        Some("esc"),
    )
}

fn sentence(title: &str, body: &str) -> String {
    format!("{}. {body}", title.trim_end_matches('.'))
}

fn notice_parts(notice: &Notice) -> (String, Vec<Pill>) {
    use ButtonKind::{Normal, Primary};
    match notice {
        Notice::MicDenied => (
            "Hark can't use the microphone. Turn on access in System Settings.".into(),
            vec![
                emit("Open Settings", Primary, OverlayAction::OpenSettings, None),
                dismiss(),
            ],
        ),
        Notice::CannotType { app } => (
            format!(
                "Hark can't type into {app} until Accessibility is on. The text is on your clipboard."
            ),
            vec![
                emit("Open Settings", Primary, OverlayAction::OpenSettings, None),
                dismiss(),
            ],
        ),
        Notice::Problem {
            title,
            body,
            actions,
        } => {
            let mut pills: Vec<Pill> = actions
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let (label, action) = match a {
                        NoticeAction::OpenHarkSettings => {
                            ("Open Hark Settings", OverlayAction::OpenHarkSettings)
                        }
                        NoticeAction::ShowLog => ("Show log", OverlayAction::ShowLog),
                    };
                    emit(label, if i == 0 { Primary } else { Normal }, action, None)
                })
                .collect();
            pills.push(dismiss());
            (sentence(title, body), pills)
        }
        Notice::Message { title, body } => (sentence(title, body), vec![dismiss()]),
    }
}

fn ticker(
    caption: &Caption,
    placeholder: &str,
    cfg: &Captions,
    placement: Placement,
    measure: &dyn Measure,
) -> Ticker {
    let size = text_size(cfg);
    let space = measure.width(" ", size, Weight::Medium);
    let mut words: Vec<(&str, SegStyle)> = caption
        .text
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| {
            let style = if i < caption.stable_words {
                SegStyle::Normal
            } else {
                SegStyle::Dim
            };
            (w, style)
        })
        .collect();
    if words.is_empty() {
        words.push((placeholder, SegStyle::Dim));
    }
    let words = words
        .iter()
        .enumerate()
        .map(|(i, (w, style))| Word {
            text: (*w).to_string(),
            style: *style,
            gap: if i == 0 { 0.0 } else { space },
            index: i,
            joined: false,
        })
        .collect();
    Ticker {
        line: Line { words },
        width: COMPACT_WIDTH.min(placement.max_width),
    }
}

/// Build the view model for `view`. `showing_original` swaps the cleaned text for the raw text
/// in the inserted toast and review.
pub fn build(
    view: &View,
    cfg: &Captions,
    showing_original: bool,
    measure: &dyn Measure,
) -> ViewModel {
    build_with(
        view,
        cfg,
        showing_original,
        measure,
        Placement::from_config(cfg),
    )
}

/// Like [`build`] with an explicit `placement`, for example one limited to the screen width.
pub fn build_with(
    view: &View,
    cfg: &Captions,
    showing_original: bool,
    measure: &dyn Measure,
    placement: Placement,
) -> ViewModel {
    let showing_chip = || chip(vec![ChipPart::Text("Showing what you said".into())]);
    if cfg.position == CaptionPosition::Compact {
        let compact = match view {
            View::Listening {
                caption, warming, ..
            } => Some((
                caption,
                if *warming {
                    "Getting ready"
                } else {
                    "Listening"
                },
            )),
            View::Working { caption, .. } => Some((caption, "Tidying up")),
            _ => None,
        };
        if let Some((caption, placeholder)) = compact {
            return ViewModel {
                ticker: Some(ticker(caption, placeholder, cfg, placement, measure)),
                ..ViewModel::default()
            };
        }
    }
    match view {
        View::Listening {
            elapsed,
            warming,
            toggle,
            shortcut,
            app,
            caption,
            levels,
        } => {
            let mut lines = caption_lines(caption, cfg, placement, measure);
            if *warming && lines.is_empty() {
                lines = plain_lines("\u{2022} \u{2022} \u{2022}", cfg, placement, measure);
            }
            ViewModel {
                chips: chips(
                    listening_chip(*elapsed, *warming, *toggle, shortcut, *levels),
                    app,
                ),
                lines,
                ..ViewModel::default()
            }
        }
        View::Working { app, caption } => ViewModel {
            chips: chips(
                chip(vec![ChipPart::Text("Tidying up".into()), ChipPart::Dots]),
                app,
            ),
            lines: caption_lines(caption, cfg, placement, measure),
            ..ViewModel::default()
        },
        View::NothingHeard { shortcut, toggle } => {
            let text = if *toggle {
                format!("Didn't catch anything. Tap {shortcut} and talk.")
            } else {
                format!("Didn't catch anything. Hold {shortcut} while you talk.")
            };
            ViewModel {
                lines: plain_lines(&text, cfg, placement, measure),
                timeout: Some(NOTHING_HEARD_TIMEOUT),
                ..ViewModel::default()
            }
        }
        View::Inserted {
            app,
            raw,
            cleaned,
            note,
        } => {
            if showing_original {
                let pills = vec![
                    emit("Undo", ButtonKind::Normal, OverlayAction::Undo, None),
                    pill(
                        "Show cleaned",
                        ButtonKind::Normal,
                        ButtonAction::ToggleOriginal,
                        None,
                    ),
                ];
                return ViewModel {
                    chips: vec![showing_chip()],
                    lines: original_lines(raw, cleaned, cfg, placement, measure),
                    pills: pill_rows(pills, placement.max_width, measure),
                    ..ViewModel::default()
                };
            }
            ViewModel {
                toast: Some(Toast {
                    label: format!("Inserted into {app}"),
                    buttons: vec![
                        emit("Undo", ButtonKind::Accent, OverlayAction::Undo, None),
                        pill(
                            "Show original",
                            ButtonKind::Normal,
                            ButtonAction::ToggleOriginal,
                            None,
                        ),
                    ],
                    note: note
                        .as_deref()
                        .map(|n| plain_lines(n, cfg, placement, measure))
                        .unwrap_or_default(),
                }),
                timeout: Some(TOAST_TIMEOUT),
                ..ViewModel::default()
            }
        }
        View::Review {
            app,
            raw,
            cleaned,
            fixes,
            shortcut,
            copied,
        } => {
            let (first, lines, toggle) = if showing_original {
                (
                    showing_chip(),
                    original_lines(raw, cleaned, cfg, placement, measure),
                    "Show cleaned",
                )
            } else {
                let label = match fixes {
                    0 => "Cleaned up".to_string(),
                    1 => "Cleaned up \u{b7} 1 fix".to_string(),
                    n => format!("Cleaned up \u{b7} {n} fixes"),
                };
                (
                    chip(vec![ChipPart::Check, ChipPart::Text(label)]),
                    plain_lines(cleaned, cfg, placement, measure),
                    "Show original",
                )
            };
            let pills = vec![
                emit(
                    "Insert",
                    ButtonKind::Primary,
                    OverlayAction::Insert,
                    Some(shortcut),
                ),
                emit(
                    if *copied { "Copied" } else { "Copy" },
                    ButtonKind::Normal,
                    OverlayAction::Copy,
                    None,
                ),
                pill(
                    toggle,
                    ButtonKind::Normal,
                    ButtonAction::ToggleOriginal,
                    None,
                ),
                dismiss(),
            ];
            ViewModel {
                chips: if showing_original {
                    vec![first]
                } else {
                    chips(first, app)
                },
                lines,
                pills: pill_rows(pills, placement.max_width, measure),
                ..ViewModel::default()
            }
        }
        View::Hint(text) => ViewModel {
            lines: plain_lines(text, cfg, placement, measure),
            timeout: Some(HINT_TIMEOUT),
            ..ViewModel::default()
        },
        View::Notice(notice) => {
            let (text, pills) = notice_parts(notice);
            ViewModel {
                lines: plain_lines(&text, cfg, placement, measure),
                pills: pill_rows(pills, placement.max_width, measure),
                ..ViewModel::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition};

    use super::*;
    use crate::text::tests::Fixed;

    fn cfg(lines: u32) -> Captions {
        Captions {
            position: CaptionPosition::Corner,
            corner: CaptionCorner::Left,
            align: CaptionAlign::Center,
            size: 20,
            lines,
            background: 0.8,
            line_gap: 0,
            text_color: "#FFFFFF".into(),
            background_color: "#080808".into(),
        }
    }

    fn listening(text: &str, stable: usize, warming: bool, toggle: bool, secs: u64) -> View {
        View::Listening {
            elapsed: Duration::from_secs(secs),
            warming,
            toggle,
            shortcut: "fn".into(),
            app: Some("Notes".into()),
            caption: Caption {
                text: text.to_string(),
                stable_words: stable,
            },
            levels: [0; 5],
        }
    }

    fn working(text: &str) -> View {
        View::Working {
            app: Some("Notes".into()),
            caption: Caption {
                text: text.to_string(),
                stable_words: 99,
            },
        }
    }

    fn review(raw: &str, cleaned: &str, fixes: usize) -> View {
        View::Review {
            app: Some("Notes".into()),
            raw: raw.into(),
            cleaned: cleaned.into(),
            fixes,
            shortcut: "fn".into(),
            copied: false,
        }
    }

    fn words(line: &Line) -> Vec<(&str, SegStyle)> {
        line.words
            .iter()
            .map(|w| (w.text.as_str(), w.style))
            .collect()
    }

    fn chip_text(c: &Chip) -> String {
        c.parts
            .iter()
            .map(|p| match p {
                ChipPart::Text(t) | ChipPart::Dim(t) | ChipPart::Key(t) => t.as_str(),
                ChipPart::Dot | ChipPart::Check | ChipPart::Dots | ChipPart::Meter(_) => "",
            })
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn line_text(vm: &ViewModel) -> String {
        vm.lines
            .iter()
            .map(|l| {
                l.words
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn labels(vm: &ViewModel) -> Vec<&str> {
        vm.pills
            .iter()
            .flatten()
            .map(|p| p.label.as_str())
            .collect()
    }

    #[test]
    fn listening_chip_and_target() {
        let c = cfg(2);
        let vm = build(&listening("", 0, false, false, 5), &c, false, &Fixed);
        assert_eq!(
            chip_text(&vm.chips[0]),
            "Listening 0:05 \u{b7} release fn to finish"
        );
        assert_eq!(vm.chips[0].parts[0], ChipPart::Dot);
        assert_eq!(chip_text(&vm.chips[1]), "\u{2192} Notes");
        assert!(vm.chips[1].subdued);
        let vm = build(&listening("", 0, false, true, 65), &c, false, &Fixed);
        assert_eq!(
            chip_text(&vm.chips[0]),
            "Listening 1:05 \u{b7} tap fn to finish"
        );
    }

    #[test]
    fn warming_shows_dots_band() {
        let vm = build(&listening("", 0, true, false, 1), &cfg(2), false, &Fixed);
        assert_eq!(
            chip_text(&vm.chips[0]),
            "Listening \u{b7} getting ready 0:01"
        );
        assert_eq!(line_text(&vm), "\u{2022} \u{2022} \u{2022}");
    }

    #[test]
    fn no_target_chip_without_an_app() {
        let v = View::Working {
            app: None,
            caption: Caption::default(),
        };
        assert_eq!(build(&v, &cfg(2), false, &Fixed).chips.len(), 1);
    }

    #[test]
    fn tidying_up_keeps_the_raw_captions() {
        let vm = build(&working("um so hi"), &cfg(2), false, &Fixed);
        assert_eq!(chip_text(&vm.chips[0]), "Tidying up");
        assert_eq!(vm.chips[0].parts[1], ChipPart::Dots);
        assert_eq!(line_text(&vm), "um so hi");
        assert!(!vm.interactive());
    }

    #[test]
    fn unsettled_words_are_dim() {
        let vm = build(
            &listening("um so I think", 2, false, false, 1),
            &cfg(2),
            false,
            &Fixed,
        );
        assert_eq!(vm.lines.len(), 1);
        assert_eq!(
            words(&vm.lines[0]),
            [
                ("um", SegStyle::Normal),
                ("so", SegStyle::Normal),
                ("I", SegStyle::Dim),
                ("think", SegStyle::Dim)
            ]
        );
        assert_eq!(vm.lines[0].words[0].gap, 0.0);
        assert!(vm.lines[0].words[1].gap > 0.0);
        let idx: Vec<_> = vm.lines[0].words.iter().map(|w| w.index).collect();
        assert_eq!(idx, [0, 1, 2, 3]);
    }

    #[test]
    fn older_lines_roll_away() {
        let words: Vec<String> = (0..60).map(|i| format!("w{i:02}")).collect();
        let text = words.join(" ");
        for lines in 1..=4 {
            let vm = build(
                &listening(&text, 60, false, false, 1),
                &cfg(lines),
                false,
                &Fixed,
            );
            assert!(vm.lines.len() <= lines as usize);
            assert_eq!(vm.lines.last().unwrap().words.last().unwrap().text, "w59");
        }
        let vm = build(
            &listening(&text, 60, false, false, 1),
            &cfg(2),
            false,
            &Fixed,
        );
        assert_eq!(vm.lines.len(), 2);
        assert_ne!(vm.lines[0].words[0].text, "w00");
    }

    #[test]
    fn lines_are_clamped() {
        assert_eq!(visible_lines(&cfg(0)), 1);
        assert_eq!(visible_lines(&cfg(9)), 4);
    }

    #[test]
    fn toast_is_one_pill_with_undo_and_original() {
        let v = View::Inserted {
            app: "Notes".into(),
            raw: "um hi".into(),
            cleaned: "Hi".into(),
            note: None,
        };
        let vm = build(&v, &cfg(2), false, &Fixed);
        let toast = vm.toast.as_ref().unwrap();
        assert_eq!(toast.label, "Inserted into Notes");
        assert_eq!(vm.timeout, Some(TOAST_TIMEOUT));
        assert!(vm.chips.is_empty() && vm.lines.is_empty() && vm.pills.is_empty());
        assert_eq!(toast.buttons[0].label, "Undo");
        assert_eq!(toast.buttons[0].kind, ButtonKind::Accent);
        assert_eq!(toast.buttons[1].label, "Show original");
        assert_eq!(
            vm.action(1),
            Some(ButtonAction::ToggleOriginal),
            "flat indices start at the toast"
        );

        let vm = build(&v, &cfg(2), true, &Fixed);
        assert_eq!(vm.timeout, None);
        assert_eq!(chip_text(&vm.chips[0]), "Showing what you said");
        let struck: Vec<_> = vm
            .lines
            .iter()
            .flat_map(|l| &l.words)
            .filter(|w| w.style == SegStyle::Struck)
            .map(|w| w.text.as_str())
            .collect();
        assert_eq!(struck, ["um"]);
    }

    #[test]
    fn a_toast_note_is_a_band_under_the_pill() {
        let v = |note: Option<&str>| View::Inserted {
            app: "Notes".into(),
            raw: "a".into(),
            cleaned: "a".into(),
            note: note.map(str::to_owned),
        };
        assert!(
            build(&v(None), &cfg(2), false, &Fixed)
                .toast
                .unwrap()
                .note
                .is_empty()
        );
        let toast = build(&v(Some("Clean-up isn't ready")), &cfg(2), false, &Fixed)
            .toast
            .unwrap();
        assert_eq!(toast.note[0].words[0].text, "Clean-up");
    }

    #[test]
    fn review_copy_button_confirms() {
        let label = |copied| {
            let v = View::Review {
                app: None,
                raw: "r".into(),
                cleaned: "c".into(),
                fixes: 0,
                shortcut: "fn".into(),
                copied,
            };
            labels(&build(&v, &cfg(2), false, &Fixed))[1].to_string()
        };
        assert_eq!(label(false), "Copy");
        assert_eq!(label(true), "Copied");
    }

    #[test]
    fn a_hint_is_one_band_that_fades_and_is_click_through() {
        let vm = build(&View::Hint("Hark is paused".into()), &cfg(2), false, &Fixed);
        assert_eq!(line_text(&vm), "Hark is paused");
        assert!(vm.chips.is_empty());
        assert_eq!(vm.timeout, Some(HINT_TIMEOUT));
        assert!(!vm.interactive());
    }

    #[test]
    fn struck_runs_join() {
        let vm = build(&review("um so hi", "Hi", 1), &cfg(2), true, &Fixed);
        let w = &vm.lines[0].words;
        assert!(w[0].joined);
        assert!(!w[1].joined);
    }

    #[test]
    fn review_has_one_primary_and_key_hints() {
        let vm = build(&review("raw", "Cleaned text.", 4), &cfg(2), false, &Fixed);
        assert!(vm.interactive());
        assert_eq!(chip_text(&vm.chips[0]), "Cleaned up \u{b7} 4 fixes");
        assert_eq!(vm.chips[0].parts[0], ChipPart::Check);
        assert_eq!(chip_text(&vm.chips[1]), "\u{2192} Notes");
        assert_eq!(labels(&vm), ["Insert", "Copy", "Show original", "Dismiss"]);
        let pills: Vec<_> = vm.pills.iter().flatten().collect();
        assert_eq!(
            pills
                .iter()
                .filter(|p| p.kind == ButtonKind::Primary)
                .count(),
            1
        );
        assert_eq!(pills[0].key.as_deref(), Some("fn"));
        assert_eq!(pills[3].key.as_deref(), Some("esc"));
        assert_eq!(line_text(&vm), "Cleaned text.");
    }

    #[test]
    fn fix_count_wording() {
        let chip = |n| chip_text(&build(&review("a", "b", n), &cfg(2), false, &Fixed).chips[0]);
        assert_eq!(chip(0), "Cleaned up");
        assert_eq!(chip(1), "Cleaned up \u{b7} 1 fix");
    }

    #[test]
    fn review_original_swaps_text_and_toggle() {
        let vm = build(&review("um hi", "Hi", 1), &cfg(2), true, &Fixed);
        assert_eq!(vm.chips.len(), 1);
        assert_eq!(chip_text(&vm.chips[0]), "Showing what you said");
        assert!(labels(&vm).contains(&"Show cleaned"));
    }

    #[test]
    fn pills_wrap_into_rows() {
        let vm = build(&review("raw", "Cleaned text.", 4), &cfg(2), false, &Fixed);
        assert!(!vm.pills.is_empty());
        assert_eq!(
            vm.action(0),
            Some(ButtonAction::Emit(OverlayAction::Insert))
        );
    }

    #[test]
    fn notices_are_one_sentence_and_offer_their_fix() {
        let c = cfg(2);
        let build_n = |n| build(&View::Notice(n), &c, false, &Fixed);
        let mic = build_n(Notice::MicDenied);
        assert_eq!(
            line_text(&mic),
            "Hark can't use the microphone. Turn on access in System Settings."
        );
        assert_eq!(
            mic.pills[0][0].action,
            ButtonAction::Emit(OverlayAction::OpenSettings)
        );
        let msg = build_n(Notice::Message {
            title: "Couldn't transcribe that".into(),
            body: "Hold fn and try again.".into(),
        });
        assert_eq!(
            line_text(&msg),
            "Couldn't transcribe that. Hold fn and try again."
        );
        assert_eq!(labels(&msg), ["Dismiss"]);
        let problem = build_n(Notice::Problem {
            title: "The speech model didn't load".into(),
            body: "Hold fn to try again.".into(),
            actions: vec![NoticeAction::OpenHarkSettings, NoticeAction::ShowLog],
        });
        assert_eq!(
            labels(&problem),
            ["Open Hark Settings", "Show log", "Dismiss"]
        );
        assert_eq!(
            line_text(&problem),
            "The speech model didn't load. Hold fn to try again."
        );
        assert!(
            !build_n(Notice::CannotType {
                app: "Notes".into()
            })
            .lines
            .is_empty()
        );
    }

    #[test]
    fn nothing_heard_names_the_shortcut() {
        let v = View::NothingHeard {
            shortcut: "fn".into(),
            toggle: false,
        };
        let vm = build(&v, &cfg(2), false, &Fixed);
        assert_eq!(
            line_text(&vm),
            "Didn't catch anything. Hold fn while you talk."
        );
        assert_eq!(vm.timeout, Some(NOTHING_HEARD_TIMEOUT));
        assert!(!vm.interactive());
    }

    #[test]
    fn click_through_unless_buttons() {
        let c = cfg(2);
        assert!(!build(&listening("a", 0, false, false, 1), &c, false, &Fixed).interactive());
        assert!(!build(&working("a"), &c, false, &Fixed).interactive());
    }
}
