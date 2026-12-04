//! What the overlay can show, and what the user can do to it. Plain data: no toolkit types.

use std::time::Duration;

/// Live captions: the words heard so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Caption {
    /// Everything heard so far, whitespace separated.
    pub text: String,
    /// How many leading words the engine has settled. The rest render dim.
    pub stable_words: usize,
}

/// A problem the user has to act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The microphone is blocked.
    MicDenied,
    /// Accessibility is missing, so the text went to the clipboard instead of `app`.
    CannotType {
        /// The app the text was meant for.
        app: String,
    },
    /// Clean-up is too slow on this machine.
    CleanupTooSlow,
    /// Any other problem: a title, one sentence and a Dismiss button.
    Message {
        /// What went wrong, short.
        title: String,
        /// What to do about it.
        body: String,
    },
}

/// One screen of the overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// The mic is open.
    Listening {
        /// Time since the mic opened.
        elapsed: Duration,
        /// The speech model is still loading and audio is being buffered.
        warming: bool,
        /// Toggle mode ("tap fn to finish") instead of hold.
        toggle: bool,
        /// Display label of the configured shortcut, such as `fn`.
        shortcut: String,
        /// App the text will go into, when known.
        app: Option<String>,
        /// Captions so far.
        caption: Caption,
    },
    /// Released; the text is being cleaned up. The raw captions stay until the clean text swaps in.
    Working {
        /// App the text will go into, when known.
        app: Option<String>,
        /// What was heard.
        caption: Caption,
    },
    /// Text was typed into `app`; a toast with Undo and Show original.
    Inserted {
        /// App the text went into.
        app: String,
        /// The engine's raw text.
        raw: String,
        /// The cleaned text.
        cleaned: String,
    },
    /// Cleaned text waiting for the user (review mode).
    Review {
        /// App the text will go into, when known.
        app: Option<String>,
        /// The engine's raw text.
        raw: String,
        /// The cleaned text.
        cleaned: String,
        /// How many edits clean-up made.
        fixes: usize,
        /// Display label of the configured shortcut.
        shortcut: String,
    },
    /// Nothing was recognised; fades on its own.
    NothingHeard {
        /// Display label of the configured shortcut.
        shortcut: String,
        /// Toggle mode instead of hold.
        toggle: bool,
    },
    /// A problem needing action.
    Notice(Notice),
}

/// A button the user pressed, or a timer that ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayAction {
    /// Insert the cleaned text (review).
    Insert,
    /// Copy the cleaned text.
    Copy,
    /// Run clean-up again.
    Redo,
    /// Discard the result.
    Dismiss,
    /// Undo the insertion.
    Undo,
    /// Open the relevant System Settings pane.
    OpenSettings,
    /// Turn clean-up on despite it being slow.
    TurnOnCleanup,
    /// Switch to the lighter clean-up model.
    UseLighterModel,
    /// The view timed out and the overlay hid itself.
    Expired,
}
