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
    /// Something is focused and it is not a recognisable text input. Terminal views look like
    /// this, so text is still typed into them.
    NotEditable,
    /// Nothing at all has focus.
    NoFocus,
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

/// Bundle ids where typing blindly would do harm: Hark itself and the Finder (desktop).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn is_no_type_app(bundle_id: Option<&str>) -> bool {
    bundle_id.is_some_and(|b| {
        b.starts_with("dev.dewansh.hark")
            || matches!(
                b,
                "com.apple.finder" | "hark-agent.exe" | "hark_settings.exe" | "explorer.exe"
            )
    })
}

pub(crate) fn plan(
    trusted: bool,
    target: Option<i32>,
    frontmost: Option<i32>,
    no_type_app: bool,
    method: InsertMethod,
    field: Field,
) -> Plan {
    let target_lost = matches!((target, frontmost), (Some(t), f) if f != Some(t));
    if !trusted {
        return Plan::Copy;
    }
    if field == Field::NoFocus {
        return if target_lost {
            Plan::Copy
        } else {
            Plan::NoField
        };
    }
    if field != Field::Editable && (no_type_app || target_lost) {
        return if target_lost {
            Plan::Copy
        } else {
            Plan::NoField
        };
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
        use Field::*;
        use InsertMethod::*;
        let p = |trusted, target, front, no_type, field| {
            plan(trusted, target, front, no_type, Paste, field)
        };
        assert_eq!(p(false, None, Some(1), false, Editable), Plan::Copy);
        assert_eq!(p(true, Some(1), Some(1), false, Editable), Plan::Paste);
        assert_eq!(p(true, Some(2), Some(1), false, Editable), Plan::Paste);
        assert_eq!(p(true, Some(1), None, false, Editable), Plan::Paste);
        assert_eq!(p(true, Some(2), Some(1), false, Unknown), Plan::Copy);
        assert_eq!(p(true, Some(2), Some(1), false, NotEditable), Plan::Copy);
        assert_eq!(p(true, Some(1), Some(1), false, NotEditable), Plan::Paste);
        assert_eq!(p(true, Some(1), Some(1), false, Unknown), Plan::Paste);
        assert_eq!(p(true, None, Some(1), false, NotEditable), Plan::Paste);
        assert_eq!(p(true, Some(1), Some(1), false, NoFocus), Plan::NoField);
        assert_eq!(p(true, Some(1), Some(1), true, NotEditable), Plan::NoField);
        assert_eq!(p(true, Some(1), Some(1), true, Editable), Plan::Paste);
        assert_eq!(p(false, None, None, false, NoFocus), Plan::Copy);
        assert_eq!(plan(true, None, Some(1), false, Type, Unknown), Plan::Type);
    }

    #[test]
    fn no_type_apps() {
        assert!(is_no_type_app(Some("com.apple.finder")));
        assert!(is_no_type_app(Some("dev.dewansh.hark.settings")));
        assert!(is_no_type_app(Some("hark_settings.exe")));
        assert!(is_no_type_app(Some("explorer.exe")));
        assert!(!is_no_type_app(Some("notepad.exe")));
        assert!(!is_no_type_app(Some("com.apple.Terminal")));
        assert!(!is_no_type_app(None));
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
