use std::time::Instant;

use hark_core::shortcut::{Capture, Modifier, Mods, RightModifier, Shortcut};

/// `kCGEventFlagMaskSecondaryFn`.
pub(crate) const FN_FLAG: u64 = 0x0080_0000;
pub(crate) const KEYCODE_ESCAPE: u16 = 0x35;

/// What the tap saw, reduced to what the agent cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    /// The shortcut went down (fn by default).
    FnDown,
    /// The shortcut came up.
    FnUp,
    /// esc went down.
    Esc,
    /// The paste-last chord went down while there was something to paste.
    PasteLast,
    /// Another key was pressed while a modifier shortcut (fn, right ⌥...) was held (fn+arrow, fn+F-key...); sent once per hold.
    FnChord,
    /// The user pressed a shortcut while [`Hotkey::set_recording`](crate::Hotkey::set_recording) was on.
    Captured(Capture),
}

/// A key event with the instant the tap callback saw it.
#[derive(Debug, Clone, Copy)]
pub struct KeyMsg {
    /// The event.
    pub event: KeyEvent,
    /// When it was seen.
    pub at: Instant,
}

const DEVICE_RIGHT_OPTION: u64 = 0x0000_0040;
const DEVICE_RIGHT_CMD: u64 = 0x0000_0010;
const DEVICE_RIGHT_CTRL: u64 = 0x0000_2000;
const FLAG_SHIFT: u64 = 0x0002_0000;
const FLAG_CTRL: u64 = 0x0004_0000;
const FLAG_OPTION: u64 = 0x0008_0000;
const FLAG_CMD: u64 = 0x0010_0000;
const MODIFIERS: u64 = FLAG_SHIFT | FLAG_CTRL | FLAG_OPTION | FLAG_CMD;

/// Stamped on every event Hark posts itself so its own tap lets them through untouched.
pub(crate) const SYNTHETIC_MARK: i64 = 0x4841_524B;

/// Whether an event's `kCGEventSourceUserData` says Hark posted it.
pub(crate) fn is_synthetic(user_data: i64) -> bool {
    user_data == SYNTHETIC_MARK
}

/// Whether no ctrl, option, shift or command key is physically down in `flags`.
pub(crate) fn modifiers_clear(flags: u64) -> bool {
    flags & MODIFIERS == 0
}

fn held_flag(m: &RightModifier) -> u64 {
    match m {
        RightModifier::Option => DEVICE_RIGHT_OPTION,
        RightModifier::Cmd => DEVICE_RIGHT_CMD,
        RightModifier::Ctrl => DEVICE_RIGHT_CTRL,
    }
}

fn chord_flags(mods: &[Modifier]) -> u64 {
    mods.iter().fold(0, |acc, m| {
        acc | match m {
            Modifier::Ctrl => FLAG_CTRL,
            Modifier::Option => FLAG_OPTION,
            Modifier::Cmd => FLAG_CMD,
            Modifier::Shift => FLAG_SHIFT,
        }
    })
}

/// Watches the raw tap events while the user records a new shortcut and reports the first
/// complete press: a lone modifier (on release), or a key with the modifiers held.
#[derive(Debug, Clone, Default)]
pub(crate) struct Recorder {
    lone: Option<Capture>,
    spoiled: bool,
}

fn held_modifiers(flags: u64) -> usize {
    [FN_FLAG, FLAG_CTRL, FLAG_OPTION, FLAG_CMD, FLAG_SHIFT]
        .iter()
        .filter(|f| flags & **f != 0)
        .count()
}

fn lone_modifier(flags: u64) -> Capture {
    if flags & FN_FLAG != 0 {
        Capture::Fn
    } else if flags & FLAG_CTRL != 0 {
        side(
            flags,
            DEVICE_RIGHT_CTRL,
            RightModifier::Ctrl,
            Modifier::Ctrl,
        )
    } else if flags & FLAG_OPTION != 0 {
        side(
            flags,
            DEVICE_RIGHT_OPTION,
            RightModifier::Option,
            Modifier::Option,
        )
    } else if flags & FLAG_CMD != 0 {
        side(flags, DEVICE_RIGHT_CMD, RightModifier::Cmd, Modifier::Cmd)
    } else {
        Capture::Left(Modifier::Shift)
    }
}

fn side(flags: u64, right_bit: u64, right: RightModifier, left: Modifier) -> Capture {
    if flags & right_bit != 0 {
        Capture::Right(right)
    } else {
        Capture::Left(left)
    }
}

impl Recorder {
    pub(crate) fn on_flags_changed(&mut self, flags: u64) -> Option<Capture> {
        match held_modifiers(flags) {
            0 => {
                let done = self.lone.take().filter(|_| !self.spoiled);
                self.spoiled = false;
                done
            }
            1 if self.lone.is_none() && !self.spoiled => {
                self.lone = Some(lone_modifier(flags));
                None
            }
            1 => None,
            _ => {
                self.spoiled = true;
                self.lone = None;
                None
            }
        }
    }

    /// Returns the capture, if this key completes one; every key is swallowed while recording.
    pub(crate) fn on_key_down(
        &mut self,
        keycode: u16,
        autorepeat: bool,
        flags: u64,
    ) -> Option<Capture> {
        self.spoiled = true;
        self.lone = None;
        if autorepeat {
            return None;
        }
        if keycode == KEYCODE_ESCAPE {
            return Some(Capture::Escape);
        }
        Some(Capture::Chord {
            mods: Mods {
                ctrl: flags & FLAG_CTRL != 0,
                option: flags & FLAG_OPTION != 0,
                cmd: flags & FLAG_CMD != 0,
                shift: flags & FLAG_SHIFT != 0,
            },
            code: keycode,
        })
    }
}

fn hits(shortcut: Option<&Shortcut>, keycode: u16, flags: u64) -> bool {
    match shortcut {
        Some(Shortcut::Key(code)) => *code == keycode,
        Some(Shortcut::Chord(mods, code)) => {
            *code == keycode && flags & MODIFIERS == chord_flags(mods)
        }
        _ => false,
    }
}

/// Turns raw tap callbacks into [`KeyEvent`]s for the configured shortcut and decides what to swallow.
#[derive(Debug, Clone)]
pub(crate) struct Tracker {
    shortcut: Shortcut,
    held: bool,
    chorded: bool,
    esc_swallowed: bool,
    paste: Option<Shortcut>,
    can_paste: bool,
    paste_swallowed: bool,
}

impl Default for Tracker {
    fn default() -> Self {
        Self::new(Shortcut::Fn)
    }
}

impl Tracker {
    pub(crate) fn new(shortcut: Shortcut) -> Self {
        Self {
            shortcut,
            held: false,
            chorded: false,
            esc_swallowed: false,
            paste: None,
            can_paste: false,
            paste_swallowed: false,
        }
    }

    pub(crate) fn set_shortcut(&mut self, shortcut: Shortcut) {
        *self = Self {
            paste: self.paste.take(),
            can_paste: self.can_paste,
            ..Self::new(shortcut)
        };
    }

    pub(crate) fn set_paste_shortcut(&mut self, shortcut: Option<Shortcut>) {
        self.paste = shortcut;
        self.paste_swallowed = false;
    }

    pub(crate) fn set_can_paste(&mut self, can: bool) {
        self.can_paste = can;
    }

    pub(crate) fn on_flags_changed(&mut self, flags: u64) -> Option<KeyEvent> {
        let mask = match &self.shortcut {
            Shortcut::Fn => FN_FLAG,
            Shortcut::Modifier(m) => held_flag(m),
            _ => return None,
        };
        let down = flags & mask != 0;
        if down == self.held {
            return None;
        }
        self.held = down;
        self.chorded = false;
        Some(if down {
            KeyEvent::FnDown
        } else {
            KeyEvent::FnUp
        })
    }

    /// Returns the event to emit and whether the key must be consumed.
    pub(crate) fn on_key_down(
        &mut self,
        keycode: u16,
        autorepeat: bool,
        capture_esc: bool,
        flags: u64,
    ) -> (Option<KeyEvent>, bool) {
        if keycode == KEYCODE_ESCAPE {
            self.esc_swallowed = capture_esc;
            let event = (!autorepeat).then_some(KeyEvent::Esc);
            return (event, capture_esc);
        }
        if hits(self.paste.as_ref(), keycode, flags) {
            if autorepeat {
                return (None, self.paste_swallowed);
            }
            self.paste_swallowed = self.can_paste;
            return (
                self.can_paste.then_some(KeyEvent::PasteLast),
                self.can_paste,
            );
        }
        if hits(Some(&self.shortcut), keycode, flags) {
            if autorepeat || self.held {
                return (None, true);
            }
            self.held = true;
            return (Some(KeyEvent::FnDown), true);
        }
        if self.held && !self.chorded && self.is_modifier_shortcut() {
            self.chorded = true;
            return (Some(KeyEvent::FnChord), false);
        }
        (None, false)
    }

    /// Returns the event to emit and whether the key-up must be consumed (the matching down was).
    pub(crate) fn on_key_up(&mut self, keycode: u16) -> (Option<KeyEvent>, bool) {
        if keycode == KEYCODE_ESCAPE && self.esc_swallowed {
            self.esc_swallowed = false;
            return (None, true);
        }
        if self.paste_swallowed
            && matches!(&self.paste, Some(Shortcut::Key(c) | Shortcut::Chord(_, c)) if *c == keycode)
        {
            self.paste_swallowed = false;
            return (None, true);
        }
        let code = match &self.shortcut {
            Shortcut::Key(code) | Shortcut::Chord(_, code) => *code,
            _ => return (None, false),
        };
        if keycode == code && self.held {
            self.held = false;
            return (Some(KeyEvent::FnUp), true);
        }
        (None, false)
    }

    fn is_modifier_shortcut(&self) -> bool {
        matches!(self.shortcut, Shortcut::Fn | Shortcut::Modifier(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fn_transitions_only() {
        let mut t = Tracker::default();
        assert_eq!(t.on_flags_changed(FN_FLAG), Some(KeyEvent::FnDown));
        assert_eq!(t.on_flags_changed(FN_FLAG | 0x0002_0000), None);
        assert_eq!(t.on_flags_changed(0x0002_0000), Some(KeyEvent::FnUp));
        assert_eq!(t.on_flags_changed(0), None);
    }

    #[test]
    fn chord_once_per_hold() {
        let mut t = Tracker::default();
        assert_eq!(t.on_key_down(0x7B, false, false, 0), (None, false));
        t.on_flags_changed(FN_FLAG);
        assert_eq!(
            t.on_key_down(0x7B, false, false, 0),
            (Some(KeyEvent::FnChord), false)
        );
        assert_eq!(t.on_key_down(0x7C, false, false, 0), (None, false));
        t.on_flags_changed(0);
        t.on_flags_changed(FN_FLAG);
        assert_eq!(
            t.on_key_down(0x7A, false, false, 0),
            (Some(KeyEvent::FnChord), false)
        );
    }

    #[test]
    fn esc_swallow_follows_flag_and_pairs_with_key_up() {
        let mut t = Tracker::default();
        assert_eq!(
            t.on_key_down(KEYCODE_ESCAPE, false, false, 0),
            (Some(KeyEvent::Esc), false)
        );
        assert!(!t.on_key_up(KEYCODE_ESCAPE).1);
        assert_eq!(
            t.on_key_down(KEYCODE_ESCAPE, false, true, 0),
            (Some(KeyEvent::Esc), true)
        );
        assert_eq!(t.on_key_down(KEYCODE_ESCAPE, true, true, 0), (None, true));
        assert!(t.on_key_up(KEYCODE_ESCAPE).1);
        assert!(!t.on_key_up(KEYCODE_ESCAPE).1);
    }

    #[test]
    fn esc_down_swallowed_then_flag_cleared_still_swallows_up() {
        let mut t = Tracker::default();
        t.on_key_down(KEYCODE_ESCAPE, false, true, 0);
        assert!(t.on_key_up(KEYCODE_ESCAPE).1);
    }

    const KEY_V: u16 = 9;
    const CTRL_OPT: u64 = FLAG_CTRL | FLAG_OPTION;

    fn with_paste(can: bool) -> Tracker {
        let mut t = Tracker::default();
        t.set_paste_shortcut(Shortcut::parse("ctrl+option+v").ok());
        t.set_can_paste(can);
        t
    }

    #[test]
    fn paste_chord_is_swallowed_only_when_there_is_something_to_paste() {
        let mut t = with_paste(true);
        assert_eq!(
            t.on_key_down(KEY_V, false, false, CTRL_OPT),
            (Some(KeyEvent::PasteLast), true)
        );
        assert_eq!(t.on_key_down(KEY_V, true, false, CTRL_OPT), (None, true));
        assert_eq!(t.on_key_up(KEY_V), (None, true));
        assert_eq!(t.on_key_up(KEY_V), (None, false));

        let mut t = with_paste(false);
        assert_eq!(t.on_key_down(KEY_V, false, false, CTRL_OPT), (None, false));
        assert_eq!(t.on_key_up(KEY_V), (None, false));
    }

    #[test]
    fn paste_chord_needs_exactly_its_modifiers() {
        let mut t = with_paste(true);
        assert_eq!(t.on_key_down(KEY_V, false, false, FLAG_CTRL), (None, false));
        assert_eq!(t.on_key_down(KEY_V, false, false, 0), (None, false));
        assert_eq!(
            t.on_key_down(KEY_V, false, false, CTRL_OPT | FLAG_SHIFT),
            (None, false)
        );
    }

    #[test]
    fn a_key_up_after_the_gate_closes_is_still_swallowed() {
        let mut t = with_paste(true);
        t.on_key_down(KEY_V, false, false, CTRL_OPT);
        t.set_can_paste(false);
        assert_eq!(t.on_key_up(KEY_V), (None, true));
    }

    #[test]
    fn changing_the_dictation_key_keeps_the_paste_chord() {
        let mut t = with_paste(true);
        t.set_shortcut(Shortcut::parse("right_option").unwrap());
        assert_eq!(
            t.on_key_down(KEY_V, false, false, CTRL_OPT),
            (Some(KeyEvent::PasteLast), true)
        );
    }

    #[test]
    fn no_paste_chord_means_no_paste_event() {
        let mut t = Tracker::default();
        t.set_can_paste(true);
        assert_eq!(t.on_key_down(KEY_V, false, false, CTRL_OPT), (None, false));
    }

    fn tracker(s: &str) -> Tracker {
        Tracker::new(Shortcut::parse(s).unwrap())
    }

    #[test]
    fn only_marked_events_are_synthetic() {
        assert!(is_synthetic(SYNTHETIC_MARK));
        assert!(!is_synthetic(0));
        assert!(!is_synthetic(SYNTHETIC_MARK + 1));
    }

    #[test]
    fn modifiers_clear_ignores_device_bits_and_fn() {
        assert!(modifiers_clear(0));
        assert!(modifiers_clear(FN_FLAG));
        assert!(modifiers_clear(DEVICE_RIGHT_CMD));
        assert!(!modifiers_clear(FLAG_CMD | DEVICE_RIGHT_CMD));
        assert!(!modifiers_clear(FLAG_SHIFT));
    }

    #[test]
    fn modifier_shortcut_flags_changed_are_only_observed() {
        let mut t = tracker("right_cmd");
        assert_eq!(
            t.on_flags_changed(FLAG_CMD | DEVICE_RIGHT_CMD),
            Some(KeyEvent::FnDown)
        );
        assert_eq!(t.on_flags_changed(0), Some(KeyEvent::FnUp));
    }

    #[test]
    fn fn_tracker_ignores_other_shortcuts_flags() {
        let mut t = tracker("right_option");
        assert_eq!(t.on_flags_changed(FN_FLAG), None);
        assert_eq!(t.on_flags_changed(FLAG_OPTION), None);
        assert_eq!(
            t.on_flags_changed(FLAG_OPTION | DEVICE_RIGHT_OPTION),
            Some(KeyEvent::FnDown)
        );
        assert_eq!(t.on_flags_changed(FLAG_OPTION), Some(KeyEvent::FnUp));
    }

    #[test]
    fn right_modifier_chord_cancels_once() {
        let mut t = tracker("right_cmd");
        t.on_flags_changed(DEVICE_RIGHT_CMD | FLAG_CMD);
        assert_eq!(
            t.on_key_down(0x08, false, false, FLAG_CMD),
            (Some(KeyEvent::FnChord), false)
        );
        assert_eq!(t.on_key_down(0x09, false, false, FLAG_CMD), (None, false));
    }

    #[test]
    fn standalone_key_swallows_and_pairs() {
        let mut t = tracker("f13");
        assert_eq!(t.on_flags_changed(FN_FLAG), None);
        assert_eq!(
            t.on_key_down(105, false, false, 0),
            (Some(KeyEvent::FnDown), true)
        );
        assert_eq!(t.on_key_down(105, true, false, 0), (None, true));
        assert_eq!(t.on_key_up(105), (Some(KeyEvent::FnUp), true));
        assert_eq!(t.on_key_up(105), (None, false));
        assert_eq!(t.on_key_down(0, false, false, 0), (None, false));
    }

    #[test]
    fn chord_needs_exact_modifiers() {
        let mut t = tracker("ctrl+option+space");
        let both = FLAG_CTRL | FLAG_OPTION;
        assert_eq!(t.on_key_down(49, false, false, FLAG_CTRL), (None, false));
        assert_eq!(
            t.on_key_down(49, false, false, both | FLAG_CMD),
            (None, false)
        );
        assert_eq!(
            t.on_key_down(49, false, false, both),
            (Some(KeyEvent::FnDown), true)
        );
        assert_eq!(t.on_key_up(49), (Some(KeyEvent::FnUp), true));
    }

    #[test]
    fn chord_key_up_after_modifier_release_still_ends() {
        let mut t = tracker("cmd+shift+d");
        t.on_key_down(2, false, false, FLAG_CMD | FLAG_SHIFT);
        assert_eq!(t.on_key_up(2), (Some(KeyEvent::FnUp), true));
    }

    #[test]
    fn esc_still_cancels_with_any_shortcut() {
        let mut t = tracker("f13");
        assert_eq!(
            t.on_key_down(KEYCODE_ESCAPE, false, true, 0),
            (Some(KeyEvent::Esc), true)
        );
    }

    fn lone(flags: &[u64]) -> Option<Capture> {
        let mut r = Recorder::default();
        flags.iter().fold(None, |_, f| r.on_flags_changed(*f))
    }

    #[test]
    fn recorder_reports_a_lone_modifier_on_release() {
        assert_eq!(lone(&[FN_FLAG]), None);
        assert_eq!(lone(&[FN_FLAG, 0]), Some(Capture::Fn));
        assert_eq!(
            lone(&[FLAG_CTRL | DEVICE_RIGHT_CTRL, 0]),
            Some(Capture::Right(RightModifier::Ctrl))
        );
        assert_eq!(
            lone(&[FLAG_OPTION | DEVICE_RIGHT_OPTION, 0]),
            Some(Capture::Right(RightModifier::Option))
        );
        assert_eq!(
            lone(&[FLAG_CMD | DEVICE_RIGHT_CMD, 0]),
            Some(Capture::Right(RightModifier::Cmd))
        );
        assert_eq!(
            lone(&[FLAG_CTRL | 0x1, 0]),
            Some(Capture::Left(Modifier::Ctrl))
        );
        assert_eq!(
            lone(&[FLAG_SHIFT | 0x2, 0]),
            Some(Capture::Left(Modifier::Shift))
        );
    }

    #[test]
    fn recorder_ignores_a_modifier_that_became_a_combination() {
        assert_eq!(
            lone(&[FLAG_CTRL | DEVICE_RIGHT_CTRL, FLAG_CTRL | FLAG_CMD, 0]),
            None
        );
        let mut r = Recorder::default();
        r.on_flags_changed(FLAG_CTRL | DEVICE_RIGHT_CTRL);
        r.on_flags_changed(FLAG_CTRL | FLAG_CMD | DEVICE_RIGHT_CTRL);
        r.on_flags_changed(FLAG_CTRL | DEVICE_RIGHT_CTRL);
        assert_eq!(r.on_flags_changed(0), None);
        assert_eq!(r.on_flags_changed(FN_FLAG), None);
        assert_eq!(r.on_flags_changed(0), Some(Capture::Fn));
    }

    #[test]
    fn recorder_reports_keys_with_the_modifiers_held() {
        let mut r = Recorder::default();
        r.on_flags_changed(FLAG_CTRL);
        r.on_flags_changed(FLAG_CTRL | FLAG_OPTION);
        assert_eq!(
            r.on_key_down(49, false, FLAG_CTRL | FLAG_OPTION),
            Some(Capture::Chord {
                mods: Mods {
                    ctrl: true,
                    option: true,
                    ..Mods::default()
                },
                code: 49
            })
        );
        assert_eq!(r.on_key_down(49, true, FLAG_CTRL | FLAG_OPTION), None);
        assert_eq!(r.on_flags_changed(0), None);
    }

    #[test]
    fn recorder_reports_esc_and_ignores_fn_flag_on_arrows() {
        let mut r = Recorder::default();
        assert_eq!(
            r.on_key_down(KEYCODE_ESCAPE, false, 0),
            Some(Capture::Escape)
        );
        assert_eq!(
            r.on_key_down(123, false, FN_FLAG),
            Some(Capture::Chord {
                mods: Mods::default(),
                code: 123
            })
        );
    }
}
