/// How to put text into the focused app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertMethod {
    /// Clipboard + ⌘V, clipboard restored afterwards.
    Paste,
    /// Synthesised Unicode key events, for apps that block paste.
    Type,
}

/// What actually happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertOutcome {
    /// Pasted with ⌘V; the previous clipboard was restored.
    Pasted,
    /// Typed as key events.
    Typed,
    /// Could not type (no Accessibility, or the target app lost focus); the text is on the clipboard.
    Copied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plan {
    Copy,
    Paste,
    Type,
}

pub(crate) fn plan(
    trusted: bool,
    target: Option<i32>,
    frontmost: Option<i32>,
    method: InsertMethod,
) -> Plan {
    let target_lost = matches!((target, frontmost), (Some(t), f) if f != Some(t));
    if !trusted || target_lost {
        return Plan::Copy;
    }
    match method {
        InsertMethod::Paste => Plan::Paste,
        InsertMethod::Type => Plan::Type,
    }
}

/// Splits `text` into UTF-16 chunks of at most `max` units, never separating a surrogate pair.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn utf16_chunks(text: &str, max: usize) -> Vec<Vec<u16>> {
    let mut chunks = Vec::new();
    let mut cur: Vec<u16> = Vec::new();
    let mut buf = [0u16; 2];
    for ch in text.chars() {
        let units = ch.encode_utf16(&mut buf);
        if cur.len() + units.len() > max {
            chunks.push(std::mem::take(&mut cur));
        }
        cur.extend_from_slice(units);
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_respect_limit_and_roundtrip() {
        let text = "Hark test ✓ — héllo wörld, this is a longer sentence.";
        let chunks = utf16_chunks(text, 20);
        assert!(chunks.iter().all(|c| !c.is_empty() && c.len() <= 20));
        let joined: Vec<u16> = chunks.concat();
        assert_eq!(String::from_utf16(&joined).unwrap(), text);
    }

    #[test]
    fn chunks_keep_surrogate_pairs_whole() {
        let text = "a😀😀😀";
        let chunks = utf16_chunks(text, 3);
        for c in &chunks {
            assert!(String::from_utf16(c).is_ok(), "split pair: {c:?}");
        }
        assert_eq!(String::from_utf16(&chunks.concat()).unwrap(), text);
    }

    #[test]
    fn chunks_empty() {
        assert!(utf16_chunks("", 20).is_empty());
    }

    #[test]
    fn plan_mapping() {
        use InsertMethod::*;
        assert_eq!(plan(false, None, Some(1), Paste), Plan::Copy);
        assert_eq!(plan(true, Some(2), Some(1), Paste), Plan::Copy);
        assert_eq!(plan(true, Some(1), None, Paste), Plan::Copy);
        assert_eq!(plan(true, Some(1), Some(1), Paste), Plan::Paste);
        assert_eq!(plan(true, None, Some(1), Type), Plan::Type);
    }
}
