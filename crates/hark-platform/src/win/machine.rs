//! The hold-to-talk state machine behind the low-level keyboard hook. Pure logic over virtual-key
//! codes so it is testable anywhere; the hook feeds it and obeys its verdict.

use std::time::Instant;

use hark_core::shortcut::{Capture, Modifier, RightModifier, Shortcut};

use crate::{KeyEvent, KeyMsg};

pub(crate) const VK_ESCAPE: u32 = 0x1B;
pub(crate) const VK_LSHIFT: u32 = 0xA0;
pub(crate) const VK_RSHIFT: u32 = 0xA1;
pub(crate) const VK_LCONTROL: u32 = 0xA2;
pub(crate) const VK_RCONTROL: u32 = 0xA3;
pub(crate) const VK_LMENU: u32 = 0xA4;
pub(crate) const VK_RMENU: u32 = 0xA5;
pub(crate) const VK_LWIN: u32 = 0x5B;
pub(crate) const VK_RWIN: u32 = 0x5C;

/// The virtual key a [`Shortcut`] watches. fn does not exist on Windows, so it maps to the default,
/// right ctrl; chords need a platform-neutral key table and are not supported yet.
pub(crate) fn target_vk(shortcut: &Shortcut) -> Option<u32> {
    match shortcut {
        Shortcut::Fn => Some(VK_RCONTROL),
        Shortcut::Modifier(RightModifier::Ctrl) => Some(VK_RCONTROL),
        Shortcut::Modifier(RightModifier::Option) => Some(VK_RMENU),
        Shortcut::Modifier(RightModifier::Cmd) => Some(VK_RWIN),
        Shortcut::Key(code) => match code {
            105 => Some(0x7C),
            107 => Some(0x7D),
            113 => Some(0x7E),
            106 => Some(0x7F),
            64 => Some(0x80),
            79 => Some(0x81),
            80 => Some(0x82),
            _ => None,
        },
        Shortcut::Chord(..) => None,
    }
}

fn modifier_capture(vk: u32) -> Option<Capture> {
    Some(match vk {
        VK_RCONTROL => Capture::Right(RightModifier::Ctrl),
        VK_RMENU => Capture::Right(RightModifier::Option),
        VK_RWIN => Capture::Right(RightModifier::Cmd),
        VK_LCONTROL => Capture::Left(Modifier::Ctrl),
        VK_LMENU => Capture::Left(Modifier::Option),
        VK_LWIN => Capture::Left(Modifier::Cmd),
        VK_LSHIFT | VK_RSHIFT => Capture::Left(Modifier::Shift),
        _ => return None,
    })
}

/// What the hook does with one key event.
#[derive(Debug, PartialEq)]
pub(crate) struct Verdict {
    pub event: Option<KeyEvent>,
    /// Swallow the event so the focused app never sees it.
    pub suppress: bool,
}

const PASS: Verdict = Verdict {
    event: None,
    suppress: false,
};

#[derive(Debug)]
pub(crate) struct Machine {
    target: u32,
    held: bool,
    chorded: bool,
    esc_swallowed: bool,
    recording: bool,
    lone: Option<Capture>,
    spoiled: bool,
}

impl Machine {
    pub(crate) fn new(target: u32) -> Self {
        Self {
            target,
            held: false,
            chorded: false,
            esc_swallowed: false,
            recording: false,
            lone: None,
            spoiled: false,
        }
    }

    pub(crate) fn set_target(&mut self, vk: u32) {
        self.target = vk;
        self.held = false;
    }

    pub(crate) fn set_recording(&mut self, on: bool) {
        self.recording = on;
        self.lone = None;
        self.spoiled = false;
    }

    /// Whether the dictation shortcut is down: the only time its key repeats are swallowed.
    #[cfg(test)]
    pub(crate) fn held(&self) -> bool {
        self.held
    }

    pub(crate) fn on_key(&mut self, vk: u32, down: bool, capture_esc: bool) -> Verdict {
        if self.recording {
            return self.record(vk, down);
        }
        if vk == self.target {
            return self.on_target(down);
        }
        if vk == VK_ESCAPE {
            if down && capture_esc {
                self.esc_swallowed = true;
                return Verdict {
                    event: Some(KeyEvent::Esc),
                    suppress: true,
                };
            }
            if !down && self.esc_swallowed {
                self.esc_swallowed = false;
                return Verdict {
                    event: None,
                    suppress: true,
                };
            }
        }
        if self.held && down && !self.chorded {
            self.chorded = true;
            return Verdict {
                event: Some(KeyEvent::FnChord),
                suppress: false,
            };
        }
        PASS
    }

    fn on_target(&mut self, down: bool) -> Verdict {
        match (down, self.held) {
            (true, false) => {
                self.held = true;
                self.chorded = false;
                Verdict {
                    event: Some(KeyEvent::FnDown),
                    suppress: false,
                }
            }
            (true, true) => Verdict {
                event: None,
                suppress: true,
            },
            (false, true) => {
                self.held = false;
                Verdict {
                    event: Some(KeyEvent::FnUp),
                    suppress: false,
                }
            }
            (false, false) => PASS,
        }
    }

    fn record(&mut self, vk: u32, down: bool) -> Verdict {
        let swallow = |event| Verdict {
            event,
            suppress: true,
        };
        match modifier_capture(vk) {
            Some(cap) if down => {
                if self.lone.is_none() && !self.spoiled {
                    self.lone = Some(cap);
                }
                swallow(None)
            }
            Some(_) => {
                let done = self.lone.take().filter(|_| !self.spoiled);
                self.spoiled = false;
                swallow(done.map(KeyEvent::Captured))
            }
            None if vk == VK_ESCAPE && down => swallow(Some(KeyEvent::Captured(Capture::Escape))),
            None => {
                if down {
                    self.spoiled = true;
                }
                swallow(None)
            }
        }
    }
}

pub(crate) fn msg(event: KeyEvent) -> KeyMsg {
    KeyMsg {
        event,
        at: Instant::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut Machine, keys: &[(u32, bool)]) -> Vec<(Option<KeyEvent>, bool)> {
        keys.iter()
            .map(|&(vk, down)| {
                let v = m.on_key(vk, down, false);
                (v.event, v.suppress)
            })
            .collect()
    }

    #[test]
    fn hold_gives_press_and_release_and_swallows_repeats() {
        let mut m = Machine::new(VK_RCONTROL);
        let out = run(
            &mut m,
            &[
                (VK_RCONTROL, true),
                (VK_RCONTROL, true),
                (VK_RCONTROL, true),
                (VK_RCONTROL, false),
            ],
        );
        assert_eq!(out[0], (Some(KeyEvent::FnDown), false));
        assert_eq!(out[1], (None, true));
        assert_eq!(out[2], (None, true));
        assert_eq!(out[3], (Some(KeyEvent::FnUp), false));
        assert!(!m.held());
    }

    #[test]
    fn another_key_while_held_is_one_chord() {
        let mut m = Machine::new(VK_RCONTROL);
        let out = run(
            &mut m,
            &[
                (VK_RCONTROL, true),
                (0x43, true),
                (0x43, false),
                (0x56, true),
            ],
        );
        assert_eq!(out[1], (Some(KeyEvent::FnChord), false));
        assert_eq!(out[3], (None, false));
    }

    #[test]
    fn other_keys_pass_when_idle() {
        let mut m = Machine::new(VK_RCONTROL);
        assert_eq!(
            run(&mut m, &[(0x41, true), (VK_LCONTROL, true)]),
            vec![(None, false); 2]
        );
    }

    #[test]
    fn esc_is_swallowed_only_while_dictating() {
        let mut m = Machine::new(VK_RCONTROL);
        assert_eq!(m.on_key(VK_ESCAPE, true, false), PASS);
        let down = m.on_key(VK_ESCAPE, true, true);
        assert_eq!(down.event, Some(KeyEvent::Esc));
        assert!(down.suppress);
        let up = m.on_key(VK_ESCAPE, false, false);
        assert!(up.suppress && up.event.is_none());
        assert_eq!(m.on_key(VK_ESCAPE, false, false), PASS);
    }

    #[test]
    fn recording_captures_a_lone_modifier_on_release() {
        let mut m = Machine::new(VK_RCONTROL);
        m.set_recording(true);
        let out = run(&mut m, &[(VK_RMENU, true), (VK_RMENU, false)]);
        assert_eq!(out[0], (None, true));
        assert_eq!(
            out[1],
            (
                Some(KeyEvent::Captured(Capture::Right(RightModifier::Option))),
                true
            )
        );
    }

    #[test]
    fn recording_ignores_a_modifier_used_in_a_chord() {
        let mut m = Machine::new(VK_RCONTROL);
        m.set_recording(true);
        let out = run(
            &mut m,
            &[(VK_LCONTROL, true), (0x43, true), (VK_LCONTROL, false)],
        );
        assert!(out.iter().all(|(e, s)| e.is_none() && *s));
    }

    #[test]
    fn shortcut_mapping() {
        assert_eq!(target_vk(&Shortcut::Fn), Some(VK_RCONTROL));
        assert_eq!(
            target_vk(&Shortcut::Modifier(RightModifier::Cmd)),
            Some(VK_RWIN)
        );
        assert_eq!(target_vk(&Shortcut::Key(105)), Some(0x7C));
        assert_eq!(target_vk(&Shortcut::Chord(vec![Modifier::Ctrl], 49)), None);
    }
}
