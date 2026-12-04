//! Turns a [`View`] into the flat view model the renderer draws: status chip, caption lines and
//! an optional card with buttons. All text is wrapped here, so the renderer needs no measuring.

use std::time::Duration;

use hark_config::Captions;

use crate::diff::original_tokens;
use crate::placement::Placement;
use crate::text::{Measure, Weight, wrap};
use crate::view::{Notice, NoticeAction, OverlayAction, View};

/// How long the inserted toast stays.
pub const TOAST_TIMEOUT: Duration = Duration::from_secs(5);
/// How long "Didn't catch that" stays.
pub const NOTHING_HEARD_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a [`View::Hint`] stays.
pub const HINT_TIMEOUT: Duration = Duration::from_millis(2500);

const MAX_LINES: u32 = 4;
const BAND_PADDING_X: f32 = 12.0;
const CARD_MAX_WIDTH: f32 = 600.0;
const CARD_PADDING: f32 = 16.0;
const CARD_BODY_SIZE: f32 = 16.0;
const NOTICE_BODY_SIZE: f32 = 14.0;

/// The colour meaning of the status chip's dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// No dot.
    Plain,
    /// Red: the mic is live.
    Live,
    /// Working bars.
    Working,
}

/// The status line above the captions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// Status sentence.
    pub text: String,
    /// Dot style.
    pub tone: Tone,
}

/// How a run of words is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegStyle {
    /// Full strength.
    Normal,
    /// 55% opacity: not settled yet.
    Dim,
    /// Removed by clean-up: dim and struck through.
    Struck,
}

/// A run of words in one style.
#[derive(Debug, Clone, PartialEq)]
pub struct Seg {
    /// The words, single-space separated.
    pub text: String,
    /// Drawing style.
    pub style: SegStyle,
    /// Space in px before this run (zero for the first run of a line).
    pub gap: f32,
}

/// One wrapped line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    /// Runs left to right.
    pub segs: Vec<Seg>,
}

/// The icon in a card header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// None.
    None,
    /// Green check: done.
    Check,
    /// Amber mark: needs action.
    Alert,
}

/// Button emphasis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Quiet button.
    Normal,
    /// The one primary action (white).
    Primary,
    /// Text-only action.
    Link,
}

/// What a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    /// Report an action to the caller.
    Emit(OverlayAction),
    /// Switch between cleaned and original text, inside the overlay.
    ToggleOriginal,
}

/// An action button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    /// Label.
    pub label: String,
    /// Keycap hint, such as `fn` or `esc`.
    pub key: Option<&'static str>,
    /// Emphasis.
    pub kind: ButtonKind,
    /// What it does.
    pub action: ButtonAction,
}

/// The card under the chip: toast, review, original text or a notice.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Card {
    /// Header icon.
    pub icon: Option<Icon>,
    /// Header text; empty for none.
    pub title: String,
    /// Wrapped body.
    pub body: Vec<Line>,
    /// Body text size in px.
    pub body_size: f32,
    /// Body in the muted colour.
    pub body_muted: bool,
    /// Buttons, left to right.
    pub buttons: Vec<Button>,
    /// Header and buttons share one row (the toast).
    pub compact: bool,
}

/// Everything the renderer draws.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModel {
    /// Status chip.
    pub chip: Option<Chip>,
    /// Caption lines, oldest first.
    pub lines: Vec<Line>,
    /// Card.
    pub card: Option<Card>,
    /// Hide after this long.
    pub timeout: Option<Duration>,
}

impl ViewModel {
    /// Buttons need clicks; otherwise the window is click-through.
    pub fn interactive(&self) -> bool {
        self.card.as_ref().is_some_and(|c| !c.buttons.is_empty())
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

/// Group words into wrapped lines of same-style runs.
fn style_lines(
    words: &[(&str, SegStyle)],
    width: f32,
    size: f32,
    weight: Weight,
    measure: &dyn Measure,
) -> Vec<Line> {
    let plain: Vec<&str> = words.iter().map(|(w, _)| *w).collect();
    let space = measure.width(" ", size, weight);
    wrap(&plain, width, size, weight, measure)
        .into_iter()
        .map(|range| {
            let mut segs: Vec<Seg> = Vec::new();
            for &(word, style) in &words[range] {
                if let Some(last) = segs.last_mut().filter(|l| l.style == style) {
                    last.text.push(' ');
                    last.text.push_str(word);
                } else {
                    let gap = if segs.is_empty() { 0.0 } else { space };
                    segs.push(Seg {
                        text: word.to_string(),
                        style,
                        gap,
                    });
                }
            }
            Line { segs }
        })
        .collect()
}

fn caption_lines(
    view_caption: &crate::view::Caption,
    cfg: &Captions,
    placement: Placement,
    measure: &dyn Measure,
) -> Vec<Line> {
    let size = text_size(cfg);
    let words: Vec<(&str, SegStyle)> = view_caption
        .text
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| {
            let style = if i < view_caption.stable_words {
                SegStyle::Normal
            } else {
                SegStyle::Dim
            };
            (w, style)
        })
        .collect();
    let width = placement.max_width - 2.0 * BAND_PADDING_X;
    let mut lines = style_lines(&words, width, size, Weight::Medium, measure);
    let skip = lines.len().saturating_sub(visible_lines(cfg));
    lines.drain(..skip);
    lines
}

fn body_lines(text: &str, size: f32, width: f32, measure: &dyn Measure) -> Vec<Line> {
    let words: Vec<(&str, SegStyle)> = text
        .split_whitespace()
        .map(|w| (w, SegStyle::Normal))
        .collect();
    style_lines(&words, width, size, Weight::Regular, measure)
}

fn original_lines(raw: &str, cleaned: &str, width: f32, measure: &dyn Measure) -> Vec<Line> {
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
    style_lines(&words, width, CARD_BODY_SIZE, Weight::Regular, measure)
}

fn button(
    label: &str,
    kind: ButtonKind,
    action: ButtonAction,
    key: Option<&'static str>,
) -> Button {
    Button {
        label: label.to_string(),
        key,
        kind,
        action,
    }
}

fn emit(label: &str, kind: ButtonKind, action: OverlayAction, key: Option<&'static str>) -> Button {
    button(label, kind, ButtonAction::Emit(action), key)
}

fn minutes_seconds(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

fn notice_card(notice: &Notice, width: f32, measure: &dyn Measure) -> Card {
    use ButtonKind::{Normal, Primary};
    let (title, body, buttons) = match notice {
        Notice::MicDenied => (
            "Hark can't use the microphone".to_string(),
            "Allow it in System Settings, then hold fn again.".to_string(),
            vec![
                emit("Open Settings", Primary, OverlayAction::OpenSettings, None),
                emit("Dismiss", Normal, OverlayAction::Dismiss, Some("esc")),
            ],
        ),
        Notice::CannotType { app } => (
            "Copied to clipboard".to_string(),
            format!(
                "Hark can't type into {app} until Accessibility is allowed. Paste with \u{2318}V."
            ),
            vec![
                emit("Open Settings", Primary, OverlayAction::OpenSettings, None),
                emit("Dismiss", Normal, OverlayAction::Dismiss, Some("esc")),
            ],
        ),
        Notice::Problem {
            title,
            body,
            actions,
        } => {
            let mut buttons: Vec<Button> = actions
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
            buttons.push(emit("Dismiss", Normal, OverlayAction::Dismiss, Some("esc")));
            (title.clone(), body.clone(), buttons)
        }
        Notice::Message { title, body } => (
            title.clone(),
            body.clone(),
            vec![emit("Dismiss", Normal, OverlayAction::Dismiss, Some("esc"))],
        ),
    };
    Card {
        icon: Some(Icon::Alert),
        title,
        body: body_lines(&body, NOTICE_BODY_SIZE, width, measure),
        body_size: NOTICE_BODY_SIZE,
        body_muted: true,
        buttons,
        compact: false,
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
    let placement = Placement::from_config(cfg);
    let card_width = placement.max_width.min(CARD_MAX_WIDTH) - 2.0 * CARD_PADDING;
    match view {
        View::Listening {
            elapsed,
            warming,
            toggle,
            caption,
        } => {
            let text = if *warming {
                "Listening \u{b7} getting ready".to_string()
            } else {
                let finish = if *toggle {
                    "tap fn to finish"
                } else {
                    "release fn to finish"
                };
                format!("Listening {} \u{b7} {finish}", minutes_seconds(*elapsed))
            };
            ViewModel {
                chip: Some(Chip {
                    text,
                    tone: Tone::Live,
                }),
                lines: caption_lines(caption, cfg, placement, measure),
                ..ViewModel::default()
            }
        }
        View::Working => ViewModel {
            chip: Some(Chip {
                text: "Tidying up".to_string(),
                tone: Tone::Working,
            }),
            ..ViewModel::default()
        },
        View::NothingHeard => ViewModel {
            chip: Some(Chip {
                text: "Didn't catch that".to_string(),
                tone: Tone::Plain,
            }),
            timeout: Some(NOTHING_HEARD_TIMEOUT),
            ..ViewModel::default()
        },
        View::Inserted {
            app,
            raw,
            cleaned,
            note,
        } => {
            let card = if showing_original {
                Card {
                    icon: Some(Icon::Check),
                    title: "Original".to_string(),
                    body: original_lines(raw, cleaned, card_width, measure),
                    body_size: CARD_BODY_SIZE,
                    buttons: vec![
                        emit("Undo", ButtonKind::Link, OverlayAction::Undo, None),
                        button(
                            "Show cleaned",
                            ButtonKind::Link,
                            ButtonAction::ToggleOriginal,
                            None,
                        ),
                    ],
                    ..Card::default()
                }
            } else {
                Card {
                    icon: Some(Icon::Check),
                    title: format!("Inserted into {app}"),
                    body: note
                        .as_deref()
                        .map(|n| body_lines(n, NOTICE_BODY_SIZE, card_width, measure))
                        .unwrap_or_default(),
                    body_size: NOTICE_BODY_SIZE,
                    body_muted: true,
                    buttons: vec![
                        emit("Undo", ButtonKind::Link, OverlayAction::Undo, None),
                        button(
                            "Show original",
                            ButtonKind::Link,
                            ButtonAction::ToggleOriginal,
                            None,
                        ),
                    ],
                    compact: note.is_none(),
                }
            };
            ViewModel {
                card: Some(card),
                timeout: (!showing_original).then_some(TOAST_TIMEOUT),
                ..ViewModel::default()
            }
        }
        View::Review {
            raw,
            cleaned,
            copied,
        } => {
            let (body, toggle) = if showing_original {
                (
                    original_lines(raw, cleaned, card_width, measure),
                    "Show cleaned",
                )
            } else {
                (
                    body_lines(cleaned, CARD_BODY_SIZE, card_width, measure),
                    "Show original",
                )
            };
            ViewModel {
                card: Some(Card {
                    icon: None,
                    title: if showing_original {
                        "Original".to_string()
                    } else {
                        String::new()
                    },
                    body,
                    body_size: CARD_BODY_SIZE,
                    buttons: vec![
                        emit(
                            "Insert",
                            ButtonKind::Primary,
                            OverlayAction::Insert,
                            Some("fn"),
                        ),
                        emit(
                            if *copied { "Copied" } else { "Copy" },
                            ButtonKind::Normal,
                            OverlayAction::Copy,
                            None,
                        ),
                        button(
                            toggle,
                            ButtonKind::Normal,
                            ButtonAction::ToggleOriginal,
                            None,
                        ),
                        emit(
                            "Dismiss",
                            ButtonKind::Normal,
                            OverlayAction::Dismiss,
                            Some("esc"),
                        ),
                    ],
                    ..Card::default()
                }),
                ..ViewModel::default()
            }
        }
        View::Hint(text) => ViewModel {
            chip: Some(Chip {
                text: text.clone(),
                tone: Tone::Plain,
            }),
            timeout: Some(HINT_TIMEOUT),
            ..ViewModel::default()
        },
        View::Notice(notice) => ViewModel {
            card: Some(notice_card(notice, card_width, measure)),
            ..ViewModel::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition};

    use super::*;
    use crate::text::tests::Fixed;
    use crate::view::Caption;

    fn cfg(lines: u32) -> Captions {
        Captions {
            position: CaptionPosition::Corner,
            corner: CaptionCorner::Left,
            align: CaptionAlign::Center,
            size: 20,
            lines,
            background: 0.8,
        }
    }

    fn listening(text: &str, stable: usize, warming: bool, toggle: bool, secs: u64) -> View {
        View::Listening {
            elapsed: Duration::from_secs(secs),
            warming,
            toggle,
            caption: Caption {
                text: text.to_string(),
                stable_words: stable,
            },
        }
    }

    fn texts(line: &Line) -> Vec<(&str, SegStyle)> {
        line.segs
            .iter()
            .map(|s| (s.text.as_str(), s.style))
            .collect()
    }

    #[test]
    fn chip_texts() {
        let c = cfg(2);
        let chip = |v| build(&v, &c, false, &Fixed).chip.unwrap().text;
        assert_eq!(
            chip(listening("", 0, true, false, 0)),
            "Listening \u{b7} getting ready"
        );
        assert_eq!(
            chip(listening("", 0, false, false, 5)),
            "Listening 0:05 \u{b7} release fn to finish"
        );
        assert_eq!(
            chip(listening("", 0, false, true, 65)),
            "Listening 1:05 \u{b7} tap fn to finish"
        );
        assert_eq!(chip(View::Working), "Tidying up");
        assert_eq!(chip(View::NothingHeard), "Didn't catch that");
    }

    #[test]
    fn only_the_listening_chip_is_live() {
        let c = cfg(2);
        let tone = |v| build(&v, &c, false, &Fixed).chip.unwrap().tone;
        assert_eq!(tone(listening("a", 0, false, false, 1)), Tone::Live);
        assert_eq!(tone(View::Working), Tone::Working);
        assert_eq!(tone(View::NothingHeard), Tone::Plain);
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
            texts(&vm.lines[0]),
            [("um so", SegStyle::Normal), ("I think", SegStyle::Dim)]
        );
        assert!(vm.lines[0].segs[1].gap > 0.0);
        assert_eq!(vm.lines[0].segs[0].gap, 0.0);
    }

    #[test]
    fn older_lines_roll_away() {
        // Corner width 520 - 24 = 496 px; Fixed is 10 px per char: 49 chars per line.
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
            let last = vm.lines.last().unwrap().segs.last().unwrap();
            assert!(last.text.ends_with("w59"));
        }
        let vm = build(
            &listening(&text, 60, false, false, 1),
            &cfg(2),
            false,
            &Fixed,
        );
        assert_eq!(vm.lines.len(), 2);
        assert!(!vm.lines[0].segs[0].text.starts_with("w00"));
    }

    #[test]
    fn lines_are_clamped() {
        assert_eq!(visible_lines(&cfg(0)), 1);
        assert_eq!(visible_lines(&cfg(9)), 4);
    }

    #[test]
    fn toast_has_undo_and_original_and_times_out() {
        let v = View::Inserted {
            app: "Notes".into(),
            raw: "um hi".into(),
            cleaned: "Hi".into(),
            note: None,
        };
        let vm = build(&v, &cfg(2), false, &Fixed);
        let card = vm.card.unwrap();
        assert_eq!(card.title, "Inserted into Notes");
        assert_eq!(vm.timeout, Some(TOAST_TIMEOUT));
        let labels: Vec<_> = card.buttons.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["Undo", "Show original"]);

        let vm = build(&v, &cfg(2), true, &Fixed);
        assert_eq!(vm.timeout, None);
        let card = vm.card.unwrap();
        assert_eq!(card.title, "Original");
        let struck: Vec<_> = card
            .body
            .iter()
            .flat_map(|l| &l.segs)
            .filter(|s| s.style == SegStyle::Struck)
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(struck, ["um"]);
    }

    #[test]
    fn a_toast_note_becomes_the_body_and_the_toast_stops_being_compact() {
        let v = |note: Option<&str>| View::Inserted {
            app: "Notes".into(),
            raw: "a".into(),
            cleaned: "a".into(),
            note: note.map(str::to_owned),
        };
        let plain = build(&v(None), &cfg(2), false, &Fixed).card.unwrap();
        assert!(plain.compact && plain.body.is_empty());
        let noted = build(&v(Some("Clean-up isn't ready")), &cfg(2), false, &Fixed)
            .card
            .unwrap();
        assert!(!noted.compact);
        assert_eq!(noted.body[0].segs[0].text, "Clean-up isn't ready");
    }

    #[test]
    fn review_has_one_primary_and_key_hints() {
        let v = View::Review {
            raw: "raw".into(),
            cleaned: "Cleaned text.".into(),
            copied: false,
        };
        let vm = build(&v, &cfg(2), false, &Fixed);
        assert!(vm.interactive());
        let card = vm.card.unwrap();
        let labels: Vec<_> = card.buttons.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["Insert", "Copy", "Show original", "Dismiss"]);
        let primaries = card
            .buttons
            .iter()
            .filter(|b| b.kind == ButtonKind::Primary)
            .count();
        assert_eq!(primaries, 1);
        assert_eq!(card.buttons[0].key, Some("fn"));
        assert_eq!(card.buttons[3].key, Some("esc"));
        assert_eq!(card.body[0].segs[0].text, "Cleaned text.");
    }

    #[test]
    fn notices_offer_their_fix() {
        let c = cfg(2);
        let buttons = |n| {
            build(&View::Notice(n), &c, false, &Fixed)
                .card
                .unwrap()
                .buttons
                .into_iter()
                .map(|b| b.action)
                .collect::<Vec<_>>()
        };
        use ButtonAction::Emit;
        assert_eq!(
            buttons(Notice::MicDenied)[0],
            Emit(OverlayAction::OpenSettings)
        );
        assert_eq!(
            buttons(Notice::CannotType {
                app: "Notes".into()
            })[0],
            Emit(OverlayAction::OpenSettings)
        );
        assert_eq!(
            buttons(Notice::Message {
                title: "t".into(),
                body: "b".into()
            }),
            vec![Emit(OverlayAction::Dismiss)]
        );
        let problem = buttons(Notice::Problem {
            title: "t".into(),
            body: "b".into(),
            actions: vec![NoticeAction::OpenHarkSettings, NoticeAction::ShowLog],
        });
        assert_eq!(
            problem,
            vec![
                Emit(OverlayAction::OpenHarkSettings),
                Emit(OverlayAction::ShowLog),
                Emit(OverlayAction::Dismiss)
            ]
        );
    }

    #[test]
    fn review_copy_button_confirms() {
        let label = |copied| {
            let v = View::Review {
                raw: "r".into(),
                cleaned: "c".into(),
                copied,
            };
            build(&v, &cfg(2), false, &Fixed).card.unwrap().buttons[1]
                .label
                .clone()
        };
        assert_eq!(label(false), "Copy");
        assert_eq!(label(true), "Copied");
    }

    #[test]
    fn a_hint_is_a_chip_that_fades_and_is_click_through() {
        let vm = build(&View::Hint("Hark is paused".into()), &cfg(2), false, &Fixed);
        assert_eq!(vm.chip.as_ref().unwrap().text, "Hark is paused");
        assert_eq!(vm.timeout, Some(HINT_TIMEOUT));
        assert!(!vm.interactive());
    }

    #[test]
    fn click_through_unless_buttons() {
        let c = cfg(2);
        assert!(!build(&listening("a", 0, false, false, 1), &c, false, &Fixed).interactive());
        assert!(!build(&View::Working, &c, false, &Fixed).interactive());
        assert!(!build(&View::NothingHeard, &c, false, &Fixed).interactive());
    }
}
