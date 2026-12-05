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

const M_CTRL: u8 = 1;
const M_ALT: u8 = 2;
const M_WIN: u8 = 4;
const M_SHIFT: u8 = 8;

fn mod_bit(vk: u32) -> u8 {
    match vk {
        VK_LCONTROL | VK_RCONTROL => M_CTRL,
        VK_LMENU | VK_RMENU => M_ALT,
        VK_LWIN | VK_RWIN => M_WIN,
        VK_LSHIFT | VK_RSHIFT => M_SHIFT,
        _ => 0,
    }
}

/// Maps a macOS virtual keycode (the shortcut config's key space) to a Windows virtual key.
fn vk_from_mac(code: u16) -> Option<u32> {
    const LETTERS: [(u16, u8); 26] = [
        (0, b'A'),
        (11, b'B'),
        (8, b'C'),
        (2, b'D'),
        (14, b'E'),
        (3, b'F'),
        (5, b'G'),
        (4, b'H'),
        (34, b'I'),
        (38, b'J'),
        (40, b'K'),
        (37, b'L'),
        (46, b'M'),
        (45, b'N'),
        (31, b'O'),
        (35, b'P'),
        (12, b'Q'),
        (15, b'R'),
        (1, b'S'),
        (17, b'T'),
        (32, b'U'),
        (9, b'V'),
        (13, b'W'),
        (7, b'X'),
        (16, b'Y'),
        (6, b'Z'),
    ];
    const DIGITS: [(u16, u8); 10] = [
        (29, b'0'),
        (18, b'1'),
        (19, b'2'),
        (20, b'3'),
        (21, b'4'),
        (23, b'5'),
        (22, b'6'),
        (26, b'7'),
        (28, b'8'),
        (25, b'9'),
    ];
    const FKEYS: [(u16, u32); 12] = [
        (122, 0x70),
        (120, 0x71),
        (99, 0x72),
        (118, 0x73),
        (96, 0x74),
        (97, 0x75),
        (98, 0x76),
        (100, 0x77),
        (101, 0x78),
        (109, 0x79),
        (103, 0x7A),
        (111, 0x7B),
    ];
    if let Some((_, c)) = LETTERS
        .iter()
        .chain(DIGITS.iter())
        .find(|(m, _)| *m == code)
    {
        return Some(u32::from(*c));
    }
    if let Some((_, v)) = FKEYS.iter().find(|(m, _)| *m == code) {
        return Some(*v);
    }
    match code {
        49 => Some(0x20),
        36 => Some(0x0D),
        48 => Some(0x09),
        123 => Some(0x25),
        126 => Some(0x26),
        124 => Some(0x27),
        125 => Some(0x28),
        _ => target_vk(&Shortcut::Key(code)),
    }
}

/// The paste-last chord as modifier bits plus a virtual key.
fn paste_chord(shortcut: &Shortcut) -> Option<(u8, u32)> {
    let Shortcut::Chord(mods, code) = shortcut else {
        return None;
    };
    let bits = mods.iter().fold(0, |acc, m| {
        acc | match m {
            Modifier::Ctrl => M_CTRL,
            Modifier::Option => M_ALT,
            Modifier::Cmd => M_WIN,
            Modifier::Shift => M_SHIFT,
        }
    });
    Some((bits, vk_from_mac(*code)?))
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
    mods: u8,
    paste: Option<(u8, u32)>,
    can_paste: bool,
    paste_swallowed: bool,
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
            mods: 0,
            paste: None,
            can_paste: false,
            paste_swallowed: false,
        }
    }

    pub(crate) fn set_paste_shortcut(&mut self, shortcut: Option<&Shortcut>) {
        self.paste = shortcut.and_then(paste_chord);
        self.paste_swallowed = false;
    }

    pub(crate) fn set_can_paste(&mut self, can: bool) {
        self.can_paste = can;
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
        let bit = mod_bit(vk);
        if bit != 0 {
            if down {
                self.mods |= bit;
            } else {
                self.mods &= !bit;
            }
        }
        if self.recording {
            return self.record(vk, down);
        }
        if let Some((bits, key)) = self.paste.filter(|(_, key)| *key == vk) {
            if down && self.mods == bits {
                let repeat = self.paste_swallowed;
                self.paste_swallowed = self.can_paste;
                return Verdict {
                    event: (self.can_paste && !repeat).then_some(KeyEvent::PasteLast),
                    suppress: self.can_paste,
                };
            }
            if !down && self.paste_swallowed {
                self.paste_swallowed = false;
                let _ = key;
                return Verdict {
                    event: None,
                    suppress: true,
                };
            }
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
    fn paste_chord_fires_once_and_is_swallowed_only_when_allowed() {
        let mut m = Machine::new(VK_RCONTROL);
        m.set_paste_shortcut(Some(&Shortcut::Chord(
            vec![Modifier::Ctrl, Modifier::Option],
            9,
        )));
        let seq = [
            (VK_LCONTROL, true),
            (VK_LMENU, true),
            (0x56, true),
            (0x56, true),
            (0x56, false),
        ];
        let off = run(&mut m, &seq);
        assert!(off[2..].iter().all(|(e, s)| e.is_none() && !*s));
        run(&mut m, &[(VK_LCONTROL, false), (VK_LMENU, false)]);
        m.set_can_paste(true);
        let on = run(&mut m, &seq);
        assert_eq!(on[2], (Some(KeyEvent::PasteLast), true));
        assert_eq!(on[3], (None, true));
        assert_eq!(on[4], (None, true));
    }

    #[test]
    fn paste_chord_needs_exactly_its_modifiers() {
        let mut m = Machine::new(VK_RCONTROL);
        m.set_paste_shortcut(Some(&Shortcut::Chord(vec![Modifier::Ctrl], 9)));
        m.set_can_paste(true);
        let out = run(
            &mut m,
            &[(VK_LCONTROL, true), (VK_LSHIFT, true), (0x56, true)],
        );
        assert_eq!(out[2], (None, false));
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
