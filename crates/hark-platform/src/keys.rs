use std::time::Instant;

use hark_core::shortcut::{Modifier, RightModifier, Shortcut};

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
    /// Another key was pressed while a modifier shortcut (fn, right ⌥...) was held (fn+arrow, fn+F-key...); sent once per hold.
    FnChord,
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

/// Turns raw tap callbacks into [`KeyEvent`]s for the configured shortcut and decides what to swallow.
#[derive(Debug, Clone)]
pub(crate) struct Tracker {
    shortcut: Shortcut,
    held: bool,
    chorded: bool,
    esc_swallowed: bool,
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
        }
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
        let hit = match &self.shortcut {
            Shortcut::Key(code) => *code == keycode,
            Shortcut::Chord(mods, code) => {
                *code == keycode && flags & MODIFIERS == chord_flags(mods)
            }
            _ => false,
        };
        if hit {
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

    fn tracker(s: &str) -> Tracker {
        Tracker::new(Shortcut::parse(s).unwrap())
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
}
