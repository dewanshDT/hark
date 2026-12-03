use std::time::Instant;

/// `kCGEventFlagMaskSecondaryFn`.
pub(crate) const FN_FLAG: u64 = 0x0080_0000;
pub(crate) const KEYCODE_ESCAPE: u16 = 0x35;

/// What the tap saw, reduced to what the agent cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    /// fn went down.
    FnDown,
    /// fn came up.
    FnUp,
    /// esc went down.
    Esc,
    /// Another key was pressed while fn was held (fn+arrow, fn+F-key...); sent once per hold.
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

/// Turns raw tap callbacks into [`KeyEvent`]s and decides whether to swallow esc.
#[derive(Debug, Default, Clone)]
pub(crate) struct Tracker {
    fn_down: bool,
    chorded: bool,
    esc_swallowed: bool,
}

impl Tracker {
    pub(crate) fn on_flags_changed(&mut self, flags: u64) -> Option<KeyEvent> {
        let down = flags & FN_FLAG != 0;
        if down == self.fn_down {
            return None;
        }
        self.fn_down = down;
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
    ) -> (Option<KeyEvent>, bool) {
        if keycode == KEYCODE_ESCAPE {
            self.esc_swallowed = capture_esc;
            let event = (!autorepeat).then_some(KeyEvent::Esc);
            return (event, capture_esc);
        }
        if self.fn_down && !self.chorded {
            self.chorded = true;
            return (Some(KeyEvent::FnChord), false);
        }
        (None, false)
    }

    /// Returns whether the key-up must be consumed (the matching down was).
    pub(crate) fn on_key_up(&mut self, keycode: u16) -> bool {
        if keycode == KEYCODE_ESCAPE && self.esc_swallowed {
            self.esc_swallowed = false;
            return true;
        }
        false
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
        assert_eq!(t.on_key_down(0x7B, false, false), (None, false));
        t.on_flags_changed(FN_FLAG);
        assert_eq!(
            t.on_key_down(0x7B, false, false),
            (Some(KeyEvent::FnChord), false)
        );
        assert_eq!(t.on_key_down(0x7C, false, false), (None, false));
        t.on_flags_changed(0);
        t.on_flags_changed(FN_FLAG);
        assert_eq!(
            t.on_key_down(0x7A, false, false),
            (Some(KeyEvent::FnChord), false)
        );
    }

    #[test]
    fn esc_swallow_follows_flag_and_pairs_with_key_up() {
        let mut t = Tracker::default();
        assert_eq!(
            t.on_key_down(KEYCODE_ESCAPE, false, false),
            (Some(KeyEvent::Esc), false)
        );
        assert!(!t.on_key_up(KEYCODE_ESCAPE));
        assert_eq!(
            t.on_key_down(KEYCODE_ESCAPE, false, true),
            (Some(KeyEvent::Esc), true)
        );
        assert_eq!(t.on_key_down(KEYCODE_ESCAPE, true, true), (None, true));
        assert!(t.on_key_up(KEYCODE_ESCAPE));
        assert!(!t.on_key_up(KEYCODE_ESCAPE));
    }

    #[test]
    fn esc_down_swallowed_then_flag_cleared_still_swallows_up() {
        let mut t = Tracker::default();
        t.on_key_down(KEYCODE_ESCAPE, false, true);
        assert!(t.on_key_up(KEYCODE_ESCAPE));
    }
}
