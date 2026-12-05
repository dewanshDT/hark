//! An XKB keymap that can type arbitrary Unicode: each distinct character of the text gets its
//! own keycode, bound to the matching `U+XXXX` keysym. The compositor receives the keymap, then
//! the key events, and the focused client decodes the text itself.

/// Most characters one keymap holds; xkb keycodes run 9..=255 and the protocol sends `code - 8`.
pub const MAX_KEYS: usize = 200;

const FIRST_KEYCODE: u32 = 9;

/// A keymap and the key events that type one chunk of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// The keymap in XKB text format.
    pub keymap: String,
    /// Evdev key codes (`xkb keycode - 8`) in typing order.
    pub keys: Vec<u32>,
}

fn keysym(c: char) -> String {
    match c {
        '\n' | '\r' => "Return".into(),
        '\t' => "Tab".into(),
        c => format!("U{:04X}", c as u32),
    }
}

/// Splits `text` into chunks of at most [`MAX_KEYS`] distinct characters. Control characters other
/// than newline and tab are dropped.
pub fn chunks(text: &str) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut chars: Vec<char> = Vec::new();
    let mut keys: Vec<u32> = Vec::new();
    for c in text
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
    {
        let idx = match chars.iter().position(|&x| x == c) {
            Some(i) => i,
            None if chars.len() == MAX_KEYS => {
                out.push(build(&chars, std::mem::take(&mut keys)));
                chars.clear();
                chars.push(c);
                0
            }
            None => {
                chars.push(c);
                chars.len() - 1
            }
        };
        keys.push(FIRST_KEYCODE - 8 + idx as u32);
    }
    if !keys.is_empty() {
        out.push(build(&chars, keys));
    }
    out
}

fn build(chars: &[char], keys: Vec<u32>) -> Chunk {
    let last = FIRST_KEYCODE as usize + chars.len() - 1;
    let mut s = String::from("xkb_keymap {\nxkb_keycodes \"hark\" {\n minimum = 8;\n");
    s.push_str(&format!(" maximum = {last};\n"));
    for i in 0..chars.len() {
        s.push_str(&format!(" <K{i}> = {};\n", FIRST_KEYCODE as usize + i));
    }
    s.push_str("};\nxkb_types \"hark\" { include \"complete\" };\n");
    s.push_str("xkb_compat \"hark\" { include \"complete\" };\nxkb_symbols \"hark\" {\n");
    for (i, c) in chars.iter().enumerate() {
        s.push_str(&format!(" key <K{i}> {{ [ {} ] }};\n", keysym(*c)));
    }
    s.push_str("};\n};\n");
    Chunk { keymap: s, keys }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_characters_share_a_key() {
        let c = chunks("aab");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].keys, vec![1, 1, 2]);
        assert!(c[0].keymap.contains("key <K0> { [ U0061 ] }"));
        assert!(c[0].keymap.contains("key <K1> { [ U0062 ] }"));
    }

    #[test]
    fn emoji_use_their_codepoint() {
        let c = chunks("\u{1F600}");
        assert!(c[0].keymap.contains("U1F600"));
    }

    #[test]
    fn newline_is_return_and_controls_are_dropped() {
        let c = chunks("a\n\u{7}b");
        assert_eq!(c[0].keys.len(), 3);
        assert!(c[0].keymap.contains("Return"));
    }

    #[test]
    fn long_text_is_split() {
        let text: String = (0x4E00..0x4E00 + 450).filter_map(char::from_u32).collect();
        let c = chunks(&text);
        assert_eq!(c.len(), 3);
        assert!(c.iter().all(|c| c.keys.len() <= MAX_KEYS));
        assert_eq!(c.iter().map(|c| c.keys.len()).sum::<usize>(), 450);
    }

    #[test]
    fn empty_text_has_no_chunks() {
        assert!(chunks("").is_empty());
    }
}
