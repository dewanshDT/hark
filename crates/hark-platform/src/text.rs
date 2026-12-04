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
    /// No text field had focus, so nothing was typed; the text is on the clipboard.
    NoField,
}

/// Whether the focused UI element takes text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    /// A text field, text area or anything whose value can be set.
    Editable,
    /// Something is focused (or nothing is) and it is not a text input.
    NotEditable,
    /// The app does not answer accessibility queries; try anyway.
    Unknown,
}

const TEXT_ROLES: [&str; 4] = ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"];

/// Classifies the focused element from its role and whether its `AXValue` can be set.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn classify(role: Option<&str>, value_settable: bool) -> Field {
    if value_settable || role.is_some_and(|r| TEXT_ROLES.contains(&r)) {
        Field::Editable
    } else {
        Field::NotEditable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plan {
    Copy,
    NoField,
    Paste,
    Type,
}

pub(crate) fn plan(
    trusted: bool,
    target: Option<i32>,
    frontmost: Option<i32>,
    method: InsertMethod,
    field: Field,
) -> Plan {
    let target_lost = matches!((target, frontmost), (Some(t), f) if f != Some(t));
    if !trusted {
        return Plan::Copy;
    }
    if field == Field::NotEditable {
        return if target_lost {
            Plan::Copy
        } else {
            Plan::NoField
        };
    }
    // The user moved on: the text goes where the cursor is now, but only if that is surely a
    // text field, never blindly into whatever else took focus.
    if target_lost && field != Field::Editable {
        return Plan::Copy;
    }
    match method {
        InsertMethod::Paste => Plan::Paste,
        InsertMethod::Type => Plan::Type,
    }
}

/// One way of getting text into the focused app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Strategy {
    /// Unicode key events posted straight to the focused app's process.
    Unicode,
    /// Accessibility: replace the focused element's selection.
    Accessibility,
    /// Clipboard and ⌘V.
    Clipboard,
}

/// The strategies to try, in order, until one works.
pub(crate) fn strategies(method: InsertMethod) -> &'static [Strategy] {
    match method {
        InsertMethod::Paste => &[
            Strategy::Unicode,
            Strategy::Accessibility,
            Strategy::Clipboard,
        ],
        InsertMethod::Type => &[Strategy::Unicode],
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
    fn chunks_of_200_never_exceed_the_limit() {
        let text = "😀a".repeat(150);
        let chunks = utf16_chunks(&text, 200);
        assert!(chunks.iter().all(|c| c.len() <= 200));
        assert_eq!(String::from_utf16(&chunks.concat()).unwrap(), text);
    }

    #[test]
    fn insertion_order() {
        assert_eq!(
            strategies(InsertMethod::Paste),
            [
                Strategy::Unicode,
                Strategy::Accessibility,
                Strategy::Clipboard
            ]
        );
        assert_eq!(strategies(InsertMethod::Type), [Strategy::Unicode]);
    }

    #[test]
    fn chunks_empty() {
        assert!(utf16_chunks("", 20).is_empty());
    }

    #[test]
    fn plan_mapping() {
        use InsertMethod::*;
        assert_eq!(
            plan(false, None, Some(1), Paste, Field::Editable),
            Plan::Copy
        );
        assert_eq!(
            plan(true, Some(2), Some(1), Paste, Field::Editable),
            Plan::Paste,
            "the cursor moved to another text field"
        );
        assert_eq!(
            plan(true, Some(2), Some(1), Paste, Field::Unknown),
            Plan::Copy
        );
        assert_eq!(
            plan(true, Some(2), Some(1), Paste, Field::NotEditable),
            Plan::Copy
        );
        assert_eq!(
            plan(true, Some(1), None, Paste, Field::Editable),
            Plan::Paste
        );
        assert_eq!(
            plan(true, Some(1), Some(1), Paste, Field::Editable),
            Plan::Paste
        );
        assert_eq!(plan(true, None, Some(1), Type, Field::Unknown), Plan::Type);
        assert_eq!(
            plan(true, Some(1), Some(1), Paste, Field::NotEditable),
            Plan::NoField
        );
        assert_eq!(
            plan(false, None, None, Paste, Field::NotEditable),
            Plan::Copy
        );
    }

    #[test]
    fn focused_element_classes() {
        assert_eq!(classify(Some("AXTextArea"), false), Field::Editable);
        assert_eq!(classify(Some("AXSearchField"), false), Field::Editable);
        assert_eq!(classify(Some("AXGroup"), true), Field::Editable);
        assert_eq!(classify(Some("AXScrollArea"), false), Field::NotEditable);
        assert_eq!(classify(None, false), Field::NotEditable);
    }
}
