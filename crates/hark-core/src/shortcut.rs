//! The dictation shortcut: how `[shortcut] key` is written in the config and which keys are allowed.
//!
//! Format: tokens joined with `+`, lower case. `fn`; one of `right_option`, `right_cmd`,
//! `right_ctrl`; `f13`..`f19`; or modifiers (`ctrl`, `option`, `cmd`, `shift`) followed by a key
//! (`ctrl+option+space`, `cmd+shift+d`). Bare letters, digits and esc are refused.

use std::fmt;

/// Why a shortcut string is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShortcutError {
    /// Nothing to parse.
    #[error("the shortcut is empty")]
    Empty,
    /// esc cancels dictation, so it cannot start it.
    #[error("esc cancels dictation, so it can't be the shortcut")]
    Esc,
    /// A token is not a known key.
    #[error("`{0}` is not a key Hark can use")]
    Unknown(String),
    /// A plain key with no modifier would break typing.
    #[error("a letter, digit or arrow on its own would stop you typing; add ⌃, ⌥ or ⌘")]
    BareKey,
    /// Chords need a ctrl, option or cmd, not just shift.
    #[error("shift alone isn't enough; add ⌃, ⌥ or ⌘")]
    ShiftOnly,
    /// fn and right-hand modifiers stand alone.
    #[error("`{0}` can't be combined with other keys")]
    Alone(String),
    /// The same modifier twice, or more than one non-modifier key.
    #[error("the shortcut has one key and each modifier at most once")]
    Shape,
    /// A left-hand modifier on its own would fire all the time.
    #[error("left {0} on its own would get in the way; use the right-hand one, or add a key")]
    LeftModifier(&'static str),
}

/// Which of the four modifiers are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    /// Control.
    pub ctrl: bool,
    /// Option.
    pub option: bool,
    /// Command.
    pub cmd: bool,
    /// Shift.
    pub shift: bool,
}

impl Mods {
    fn list(self) -> Vec<Modifier> {
        Modifier::ALL
            .iter()
            .filter(|(_, m)| match m {
                Modifier::Ctrl => self.ctrl,
                Modifier::Option => self.option,
                Modifier::Cmd => self.cmd,
                Modifier::Shift => self.shift,
            })
            .map(|(_, m)| *m)
            .collect()
    }
}

/// What the key tap saw the user press while recording a new shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    /// fn / globe on its own.
    Fn,
    /// A right-hand modifier on its own.
    Right(RightModifier),
    /// A left-hand modifier (or shift) on its own.
    Left(Modifier),
    /// A key with the modifiers held at that moment.
    Chord {
        /// Modifiers held.
        mods: Mods,
        /// macOS virtual keycode.
        code: u16,
    },
    /// esc.
    Escape,
}

/// A modifier held together with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    /// Control.
    Ctrl,
    /// Option / alt.
    Option,
    /// Command.
    Cmd,
    /// Shift.
    Shift,
}

impl Modifier {
    const ALL: [(&'static str, Modifier); 4] = [
        ("ctrl", Modifier::Ctrl),
        ("option", Modifier::Option),
        ("cmd", Modifier::Cmd),
        ("shift", Modifier::Shift),
    ];

    /// Config token.
    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(_, m)| *m == self).unwrap().0
    }
}

/// A modifier used alone, on its right-hand side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightModifier {
    /// Right option.
    Option,
    /// Right command.
    Cmd,
    /// Right control.
    Ctrl,
}

impl RightModifier {
    const ALL: [(&'static str, RightModifier); 3] = [
        ("right_option", RightModifier::Option),
        ("right_cmd", RightModifier::Cmd),
        ("right_ctrl", RightModifier::Ctrl),
    ];
}

/// What starts dictation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Shortcut {
    /// The fn / globe key.
    #[default]
    Fn,
    /// A right-hand modifier on its own.
    Modifier(RightModifier),
    /// One key (F13..F19) on its own: macOS virtual keycode.
    Key(u16),
    /// Modifiers plus a key: modifiers in canonical order, macOS virtual keycode.
    Chord(Vec<Modifier>, u16),
}

const KEYS: &[(&str, u16)] = &[
    ("a", 0),
    ("s", 1),
    ("d", 2),
    ("f", 3),
    ("h", 4),
    ("g", 5),
    ("z", 6),
    ("x", 7),
    ("c", 8),
    ("v", 9),
    ("b", 11),
    ("q", 12),
    ("w", 13),
    ("e", 14),
    ("r", 15),
    ("y", 16),
    ("t", 17),
    ("1", 18),
    ("2", 19),
    ("3", 20),
    ("4", 21),
    ("6", 22),
    ("5", 23),
    ("9", 25),
    ("7", 26),
    ("8", 28),
    ("0", 29),
    ("o", 31),
    ("u", 32),
    ("i", 34),
    ("p", 35),
    ("return", 36),
    ("l", 37),
    ("j", 38),
    ("k", 40),
    ("n", 45),
    ("m", 46),
    ("tab", 48),
    ("space", 49),
    ("left", 123),
    ("right", 124),
    ("down", 125),
    ("up", 126),
    ("f1", 122),
    ("f2", 120),
    ("f3", 99),
    ("f4", 118),
    ("f5", 96),
    ("f6", 97),
    ("f7", 98),
    ("f8", 100),
    ("f9", 101),
    ("f10", 109),
    ("f11", 103),
    ("f12", 111),
    ("f13", 105),
    ("f14", 107),
    ("f15", 113),
    ("f16", 106),
    ("f17", 64),
    ("f18", 79),
    ("f19", 80),
];

fn keycode(name: &str) -> Option<u16> {
    KEYS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

fn key_name(code: u16) -> Option<&'static str> {
    KEYS.iter().find(|(_, c)| *c == code).map(|(n, _)| *n)
}

fn is_standalone_key(name: &str) -> bool {
    matches!(name, "f13" | "f14" | "f15" | "f16" | "f17" | "f18" | "f19")
}

impl Shortcut {
    /// Parses and validates a config value.
    pub fn parse(s: &str) -> Result<Shortcut, ShortcutError> {
        let s = s.trim().to_ascii_lowercase();
        if s.is_empty() {
            return Err(ShortcutError::Empty);
        }
        let tokens: Vec<&str> = s.split('+').map(str::trim).collect();
        if tokens.contains(&"esc") || tokens.contains(&"escape") {
            return Err(ShortcutError::Esc);
        }
        if tokens.len() == 1 {
            let t = tokens[0];
            if t == "fn" {
                return Ok(Shortcut::Fn);
            }
            if let Some((_, m)) = RightModifier::ALL.iter().find(|(n, _)| *n == t) {
                return Ok(Shortcut::Modifier(*m));
            }
            if is_standalone_key(t) {
                return Ok(Shortcut::Key(keycode(t).unwrap()));
            }
            if Modifier::ALL.iter().any(|(n, _)| *n == t) || keycode(t).is_none() {
                return Err(ShortcutError::Unknown(t.to_owned()));
            }
            return Err(ShortcutError::BareKey);
        }
        let mut mods = Vec::new();
        let mut key = None;
        for t in &tokens {
            if *t == "fn" || RightModifier::ALL.iter().any(|(n, _)| n == t) {
                return Err(ShortcutError::Alone((*t).to_owned()));
            }
            if let Some((_, m)) = Modifier::ALL.iter().find(|(n, _)| n == t) {
                if mods.contains(m) {
                    return Err(ShortcutError::Shape);
                }
                mods.push(*m);
            } else if let Some(code) = keycode(t) {
                if key.replace(code).is_some() {
                    return Err(ShortcutError::Shape);
                }
            } else {
                return Err(ShortcutError::Unknown((*t).to_owned()));
            }
        }
        let key = key.ok_or(ShortcutError::Shape)?;
        if mods.iter().all(|m| *m == Modifier::Shift) {
            return Err(ShortcutError::ShiftOnly);
        }
        mods.sort_by_key(|m| Modifier::ALL.iter().position(|(_, x)| x == m));
        Ok(Shortcut::Chord(mods, key))
    }
}

impl Modifier {
    fn symbol(self) -> &'static str {
        match self {
            Modifier::Ctrl => "\u{2303}",
            Modifier::Option => "\u{2325}",
            Modifier::Cmd => "\u{2318}",
            Modifier::Shift => "\u{21e7}",
        }
    }
}

fn key_label(code: u16) -> String {
    match key_name(code) {
        Some("return") => "\u{21b5}".into(),
        Some("tab") => "\u{21e5}".into(),
        Some("left") => "\u{2190}".into(),
        Some("right") => "\u{2192}".into(),
        Some("up") => "\u{2191}".into(),
        Some("down") => "\u{2193}".into(),
        Some("space") => "Space".into(),
        Some(n) => n.to_uppercase(),
        None => "?".into(),
    }
}

impl Shortcut {
    /// The shortcut as keycaps read in sentences: `fn`, `right ⌥`, `F13`, `⌃ ⌥ Space`.
    pub fn label(&self) -> String {
        match self {
            Shortcut::Fn => "fn".into(),
            Shortcut::Modifier(m) => format!(
                "right {}",
                match m {
                    RightModifier::Option => Modifier::Option,
                    RightModifier::Cmd => Modifier::Cmd,
                    RightModifier::Ctrl => Modifier::Ctrl,
                }
                .symbol()
            ),
            Shortcut::Key(c) => key_label(*c),
            Shortcut::Chord(mods, c) => {
                let mut parts: Vec<String> = mods.iter().map(|m| m.symbol().to_owned()).collect();
                parts.push(key_label(*c));
                parts.join(" ")
            }
        }
    }
}

impl Shortcut {
    /// Validates what the key tap captured, with the same rules as [`Shortcut::parse`].
    pub fn from_capture(capture: Capture) -> Result<Shortcut, ShortcutError> {
        match capture {
            Capture::Fn => Ok(Shortcut::Fn),
            Capture::Right(m) => Ok(Shortcut::Modifier(m)),
            Capture::Left(m) => Err(if m == Modifier::Shift {
                ShortcutError::ShiftOnly
            } else {
                ShortcutError::LeftModifier(m.name())
            }),
            Capture::Escape => Err(ShortcutError::Esc),
            Capture::Chord { mods, code } => {
                let name =
                    key_name(code).ok_or_else(|| ShortcutError::Unknown("that key".into()))?;
                let mods = mods.list();
                if mods.is_empty() {
                    return if is_standalone_key(name) {
                        Ok(Shortcut::Key(code))
                    } else {
                        Err(ShortcutError::BareKey)
                    };
                }
                if mods.iter().all(|m| *m == Modifier::Shift) {
                    return Err(ShortcutError::ShiftOnly);
                }
                Ok(Shortcut::Chord(mods, code))
            }
        }
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Shortcut::Fn => f.write_str("fn"),
            Shortcut::Modifier(m) => {
                f.write_str(RightModifier::ALL.iter().find(|(_, x)| x == m).unwrap().0)
            }
            Shortcut::Key(c) => f.write_str(key_name(*c).unwrap_or("?")),
            Shortcut::Chord(mods, c) => {
                for m in mods {
                    write!(f, "{}+", m.name())?;
                }
                f.write_str(key_name(*c).unwrap_or("?"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_allowed_set() {
        assert_eq!(Shortcut::parse("fn"), Ok(Shortcut::Fn));
        assert_eq!(
            Shortcut::parse("right_option"),
            Ok(Shortcut::Modifier(RightModifier::Option))
        );
        assert_eq!(Shortcut::parse("F13"), Ok(Shortcut::Key(105)));
        assert_eq!(
            Shortcut::parse("option+ctrl+space"),
            Ok(Shortcut::Chord(vec![Modifier::Ctrl, Modifier::Option], 49))
        );
        assert_eq!(
            Shortcut::parse("shift+cmd+d"),
            Ok(Shortcut::Chord(vec![Modifier::Cmd, Modifier::Shift], 2))
        );
        assert!(Shortcut::parse("ctrl+f5").is_ok());
    }

    #[test]
    fn refuses_the_rest() {
        assert_eq!(Shortcut::parse(""), Err(ShortcutError::Empty));
        assert_eq!(Shortcut::parse("esc"), Err(ShortcutError::Esc));
        assert_eq!(Shortcut::parse("cmd+esc"), Err(ShortcutError::Esc));
        assert_eq!(Shortcut::parse("a"), Err(ShortcutError::BareKey));
        assert_eq!(Shortcut::parse("5"), Err(ShortcutError::BareKey));
        assert_eq!(Shortcut::parse("f5"), Err(ShortcutError::BareKey));
        assert_eq!(Shortcut::parse("shift+a"), Err(ShortcutError::ShiftOnly));
        assert_eq!(
            Shortcut::parse("fn+space"),
            Err(ShortcutError::Alone("fn".into()))
        );
        assert_eq!(Shortcut::parse("cmd+cmd+a"), Err(ShortcutError::Shape));
        assert_eq!(Shortcut::parse("cmd+a+b"), Err(ShortcutError::Shape));
        assert_eq!(Shortcut::parse("cmd+ctrl"), Err(ShortcutError::Shape));
        assert!(matches!(
            Shortcut::parse("banana"),
            Err(ShortcutError::Unknown(_))
        ));
    }

    fn chord(mods: Mods, code: u16) -> Result<Shortcut, ShortcutError> {
        Shortcut::from_capture(Capture::Chord { mods, code })
    }

    #[test]
    fn captures_follow_the_same_rules_as_parsing() {
        let none = Mods::default();
        let ctrl = Mods { ctrl: true, ..none };
        let shift = Mods {
            shift: true,
            ..none
        };
        assert_eq!(Shortcut::from_capture(Capture::Fn), Ok(Shortcut::Fn));
        assert_eq!(
            Shortcut::from_capture(Capture::Right(RightModifier::Ctrl)),
            Shortcut::parse("right_ctrl")
        );
        assert_eq!(
            Shortcut::from_capture(Capture::Left(Modifier::Ctrl)),
            Err(ShortcutError::LeftModifier("ctrl"))
        );
        assert_eq!(
            Shortcut::from_capture(Capture::Left(Modifier::Shift)),
            Err(ShortcutError::ShiftOnly)
        );
        assert_eq!(
            Shortcut::from_capture(Capture::Escape),
            Err(ShortcutError::Esc)
        );
        assert_eq!(chord(none, 105), Shortcut::parse("f13"));
        assert_eq!(chord(none, 0), Err(ShortcutError::BareKey));
        assert_eq!(chord(shift, 0), Err(ShortcutError::ShiftOnly));
        assert_eq!(chord(ctrl, 49), Shortcut::parse("ctrl+space"));
        let all = Mods {
            ctrl: true,
            option: true,
            cmd: true,
            shift: true,
        };
        assert_eq!(chord(all, 2), Shortcut::parse("shift+cmd+option+ctrl+d"));
        assert!(matches!(chord(ctrl, 999), Err(ShortcutError::Unknown(_))));
    }

    #[test]
    fn labels_match_the_keycaps() {
        let label = |s: &str| Shortcut::parse(s).unwrap().label();
        assert_eq!(label("fn"), "fn");
        assert_eq!(label("right_option"), "right \u{2325}");
        assert_eq!(label("f13"), "F13");
        assert_eq!(label("option+ctrl+space"), "\u{2303} \u{2325} Space");
        assert_eq!(label("cmd+shift+d"), "\u{2318} \u{21e7} D");
    }

    #[test]
    fn display_round_trips() {
        for s in ["fn", "right_cmd", "f19", "ctrl+option+space", "cmd+shift+d"] {
            assert_eq!(Shortcut::parse(s).unwrap().to_string(), s);
        }
    }
}
