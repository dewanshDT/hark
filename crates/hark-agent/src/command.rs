//! Things the user can ask Hark to do, whether by a menu row or a key. The controller runs each
//! one in exactly one place.

/// A request to the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Start listening without holding the shortcut.
    StartDictation,
    /// Stop listening and insert what was said.
    Finish,
    /// Stop and keep nothing.
    Cancel,
    /// Insert the newest history entry into the focused app again.
    PasteLast,
    /// Copy the n-th most recent dictation (0 is the newest) to the clipboard.
    CopyRecent(usize),
    /// Switch clean-up on or off.
    ToggleCleanup,
    /// Switch between inserting right away and reviewing first.
    ToggleAutoInsert,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Command {
    /// Stable id used by the native menu.
    pub fn id(self) -> String {
        match self {
            Command::StartDictation => "start".into(),
            Command::Finish => "finish".into(),
            Command::Cancel => "cancel".into(),
            Command::PasteLast => "paste-last".into(),
            Command::CopyRecent(n) => format!("recent-{n}"),
            Command::ToggleCleanup => "toggle-cleanup".into(),
            Command::ToggleAutoInsert => "toggle-auto-insert".into(),
        }
    }

    /// Inverse of [`Command::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        if let Some(n) = id.strip_prefix("recent-") {
            return n.parse().ok().map(Command::CopyRecent);
        }
        [
            Command::StartDictation,
            Command::Finish,
            Command::Cancel,
            Command::PasteLast,
            Command::ToggleCleanup,
            Command::ToggleAutoInsert,
        ]
        .into_iter()
        .find(|c| c.id() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for c in [
            Command::StartDictation,
            Command::Finish,
            Command::Cancel,
            Command::PasteLast,
            Command::CopyRecent(0),
            Command::CopyRecent(4),
            Command::ToggleCleanup,
            Command::ToggleAutoInsert,
        ] {
            assert_eq!(Command::from_id(&c.id()), Some(c));
        }
        assert_eq!(Command::from_id("recent-x"), None);
        assert_eq!(Command::from_id("nope"), None);
    }
}
