//! What the menu bar shows: the icon state and the menu, derived from plain facts so the logic
//! is testable without a Mac.

use hark_core::session::StateKind;
use hark_platform::{Permission, Permissions, SecureInput};

use crate::command::Command;

/// A click on a menu item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// Launch Hark Settings.
    OpenSettingsApp,
    /// Launch Hark Settings on History.
    OpenHistory,
    /// Stop or resume listening for fn.
    TogglePause,
    /// Look for a new release and show About.
    CheckForUpdates,
    /// Show About, where an available update is installed.
    OpenUpdate,
    /// Quit Hark.
    Quit,
    /// Download the speech model.
    DownloadModel,
    /// Fix the microphone permission.
    AllowMicrophone,
    /// Fix the Accessibility permission.
    AllowAccessibility,
    /// Run a command the keys can run too.
    Run(Command),
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl MenuAction {
    const PLAIN: [MenuAction; 9] = [
        MenuAction::OpenSettingsApp,
        MenuAction::OpenHistory,
        MenuAction::TogglePause,
        MenuAction::CheckForUpdates,
        MenuAction::OpenUpdate,
        MenuAction::Quit,
        MenuAction::DownloadModel,
        MenuAction::AllowMicrophone,
        MenuAction::AllowAccessibility,
    ];

    /// Stable id used by the native menu.
    pub fn id(self) -> String {
        match self {
            MenuAction::OpenSettingsApp => "settings".into(),
            MenuAction::OpenHistory => "history".into(),
            MenuAction::TogglePause => "pause".into(),
            MenuAction::CheckForUpdates => "check-update".into(),
            MenuAction::OpenUpdate => "open-update".into(),
            MenuAction::Quit => "quit".into(),
            MenuAction::DownloadModel => "download-model".into(),
            MenuAction::AllowMicrophone => "allow-microphone".into(),
            MenuAction::AllowAccessibility => "allow-accessibility".into(),
            MenuAction::Run(c) => c.id(),
        }
    }

    /// Inverse of [`MenuAction::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::PLAIN
            .into_iter()
            .find(|a| a.id() == id)
            .or_else(|| Command::from_id(id).map(MenuAction::Run))
    }
}

/// The icon states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconState {
    /// Monochrome caption band.
    Ready,
    /// Red dot: the mic is live.
    Listening,
    /// Words arriving on the caption band.
    Working,
    /// Amber dot: Hark needs the user.
    NeedsYou,
    /// Dimmed caption band: paused by the user.
    Paused,
}

/// State of the speech model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFact {
    /// Installed.
    Ready,
    /// Not installed.
    Missing,
    /// Downloading, percent done.
    Downloading(u8),
}

/// Everything the menu depends on: a snapshot of the controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// Dictation state.
    pub state: StateKind,
    /// Whole seconds spent listening in the current session.
    pub listening_s: u64,
    /// Paused by the user.
    pub paused: bool,
    /// Tap-to-toggle instead of hold.
    pub toggle: bool,
    /// Permissions.
    pub perms: Permissions,
    /// The fn key tap is running.
    pub hotkey_ok: bool,
    /// Speech model.
    pub model: ModelFact,
    /// Agent memory, MB.
    pub agent_mb: Option<u64>,
    /// Worker memory while it lives, MB.
    pub worker_mb: Option<u64>,
    /// Models stay loaded instead of unloading after a pause.
    pub load_always: bool,
    /// Seconds until idle models are unloaded.
    pub unload_after_s: u32,
    /// Hark Settings.app is installed.
    pub settings_available: bool,
    /// The config file failed to parse.
    pub config_error: bool,
    /// The shortcut as keycaps read, such as `fn` or `right ⌥`.
    pub shortcut: String,
    /// Secure keyboard input is on, so the shortcut cannot be heard.
    pub secure_input: Option<SecureInput>,
    /// A newer version that is available, downloading or ready to install.
    pub update_version: Option<String>,
    /// An update check is running.
    pub update_checking: bool,
    /// There is a dictation to paste and Hark can paste it now.
    pub can_paste: bool,
    /// The paste-last chord as the config spells it, when one is set.
    pub paste_chord: Option<String>,
    /// Text of the latest dictations, newest first.
    pub recent: Vec<String>,
    /// Clean-up is on.
    pub cleanup_on: bool,
    /// Text goes in right away instead of waiting for review.
    pub auto_insert: bool,
}

/// One row of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A line.
    Item {
        /// What a click does; `None` for plain text.
        action: Option<MenuAction>,
        /// Text.
        label: String,
        /// Greyed out when false.
        enabled: bool,
        /// A checkmark state, for toggles.
        checked: Option<bool>,
        /// Drawn to stand out: the fix for what stops Hark working.
        highlight: bool,
        /// Key equivalent in `muda` syntax, such as `cmd+q`.
        accel: Option<String>,
    },
    /// A row that opens more rows.
    Submenu {
        /// Text.
        label: String,
        /// Greyed out when false.
        enabled: bool,
        /// The rows inside.
        items: Vec<Entry>,
    },
    /// A divider.
    Separator,
}

/// The icon and the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuModel {
    /// Which icon.
    pub icon: IconState,
    /// Rows, top to bottom.
    pub entries: Vec<Entry>,
}

const RECENT_SHOWN: usize = 5;
const RECENT_CHARS: usize = 40;

fn text(label: impl Into<String>) -> Entry {
    Entry::Item {
        action: None,
        label: label.into(),
        enabled: false,
        checked: None,
        highlight: false,
        accel: None,
    }
}

fn item(action: MenuAction, label: impl Into<String>, enabled: bool) -> Entry {
    Entry::Item {
        action: Some(action),
        label: label.into(),
        enabled,
        checked: None,
        highlight: false,
        accel: None,
    }
}

fn run(command: Command, label: impl Into<String>, enabled: bool) -> Entry {
    item(MenuAction::Run(command), label, enabled)
}

fn toggle(command: Command, label: &str, on: bool) -> Entry {
    let mut e = run(command, label, true);
    if let Entry::Item { checked, .. } = &mut e {
        *checked = Some(on);
    }
    e
}

fn with_accel(mut e: Entry, key: Option<&str>) -> Entry {
    if let Entry::Item { accel, .. } = &mut e {
        *accel = key.map(str::to_owned);
    }
    e
}

fn highlighted(mut e: Entry) -> Entry {
    if let Entry::Item { highlight, .. } = &mut e {
        *highlight = true;
    }
    e
}

/// What to call the shortcut in a sentence: "the fn key" for one key, "your shortcut" for a chord.
fn the_key(f: &Facts) -> String {
    if f.shortcut.contains(' ') && !f.shortcut.to_lowercase().starts_with("right ") {
        "your shortcut".into()
    } else {
        format!("the {} key", f.shortcut)
    }
}

fn blocking_problem(f: &Facts) -> bool {
    f.secure_input.is_some()
        || f.model != ModelFact::Ready
        || f.perms.microphone != Permission::Granted
        || f.perms.accessibility != Permission::Granted
        || !f.hotkey_ok
}

fn idle_like(state: StateKind) -> bool {
    matches!(
        state,
        StateKind::Idle
            | StateKind::Inserted
            | StateKind::NothingHeard
            | StateKind::Cancelled
            | StateKind::Error
    )
}

fn can_start(f: &Facts) -> bool {
    idle_like(f.state)
        && !f.paused
        && f.model == ModelFact::Ready
        && f.perms.microphone == Permission::Granted
        && f.perms.accessibility == Permission::Granted
}

fn minutes_word(n: u64) -> String {
    const WORDS: [&str; 10] = [
        "a", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    match n {
        1..=10 => WORDS[(n - 1) as usize].to_owned(),
        _ => n.to_string(),
    }
}

/// A duration as it reads in "Back to 14 MB two minutes after you stop".
fn humanise(secs: u32) -> String {
    let secs = u64::from(secs);
    match secs {
        0 | 1 => "a second".into(),
        2..=59 => format!("{secs} seconds"),
        60..=3599 => {
            let m = (secs + 30) / 60;
            if m == 1 {
                "a minute".into()
            } else {
                format!("{} minutes", minutes_word(m))
            }
        }
        _ => {
            let h = (secs + 1800) / 3600;
            if h == 1 {
                "an hour".into()
            } else {
                format!("{h} hours")
            }
        }
    }
}

fn clock(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn verb(f: &Facts) -> &'static str {
    if f.toggle { "Tap" } else { "Hold" }
}

/// The title and, when there is more to say, one line under it.
fn header(f: &Facts) -> (String, Option<String>) {
    match f.state {
        StateKind::Listening => {
            return (format!("Listening \u{b7} {}", clock(f.listening_s)), None);
        }
        StateKind::Finishing | StateKind::Cleaning => return ("Tidying up\u{2026}".into(), None),
        _ => {}
    }
    if f.paused {
        return ("Hark is paused".into(), None);
    }
    if let Some(secure) = &f.secure_input {
        return (
            match &secure.owner {
                Some(app) => {
                    format!("Secure input is on ({app}) \u{2014} Hark can't hear your shortcut")
                }
                None => "Secure input is on \u{2014} Hark can't hear your shortcut".into(),
            },
            None,
        );
    }
    match f.model {
        ModelFact::Missing => return ("Hark needs a speech model".into(), None),
        ModelFact::Downloading(pct) => {
            return (format!("Downloading the speech model\u{2026} {pct}%"), None);
        }
        ModelFact::Ready => {}
    }
    if f.perms.microphone != Permission::Granted {
        return ("Hark can't use the microphone".into(), None);
    }
    if f.perms.accessibility != Permission::Granted || !f.hotkey_ok {
        return (
            format!("Hark can't see {}", the_key(f)),
            Some("It needs Accessibility access. Until then, text goes to the clipboard.".into()),
        );
    }
    if f.config_error {
        return (
            "config.toml has a problem, using the last good settings".into(),
            None,
        );
    }
    (
        "Hark is ready".into(),
        Some(format!("{} {} anywhere and talk", verb(f), f.shortcut)),
    )
}

fn memory_line(f: &Facts) -> String {
    let agent = f.agent_mb.map_or_else(|| "--".into(), |m| m.to_string());
    if f.state == StateKind::Listening {
        let total = f.agent_mb.map_or_else(
            || "--".into(),
            |a| (a + f.worker_mb.unwrap_or(0)).to_string(),
        );
        return if f.load_always {
            format!("Using {total} MB while listening. Models stay loaded.")
        } else {
            format!(
                "Using {total} MB while listening. Back to {agent} MB {} after you stop.",
                humanise(f.unload_after_s)
            )
        };
    }
    match f.worker_mb {
        Some(w) => format!("Using {agent} MB \u{b7} {w} MB while talking"),
        None if f.load_always => format!("Using {agent} MB \u{b7} models stay loaded"),
        None => format!("Using {agent} MB \u{b7} models load when you talk"),
    }
}

fn fixes(f: &Facts) -> Vec<Entry> {
    let mut out = Vec::new();
    match f.model {
        ModelFact::Missing => out.push(item(
            MenuAction::DownloadModel,
            "Download speech model\u{2026}",
            true,
        )),
        ModelFact::Downloading(pct) => out.push(item(
            MenuAction::DownloadModel,
            format!("Downloading speech model\u{2026} {pct}%"),
            false,
        )),
        ModelFact::Ready => {}
    }
    if f.perms.microphone != Permission::Granted {
        out.push(item(
            MenuAction::AllowMicrophone,
            "Allow the microphone\u{2026}",
            true,
        ));
    }
    if f.perms.accessibility != Permission::Granted || !f.hotkey_ok {
        out.push(item(
            MenuAction::AllowAccessibility,
            format!(
                "Allow Accessibility (for {} and typing)\u{2026}",
                if the_key(f) == "your shortcut" {
                    "your shortcut".to_owned()
                } else {
                    f.shortcut.clone()
                }
            ),
            true,
        ));
    }
    out.into_iter().map(highlighted).collect()
}

fn snippet(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= RECENT_CHARS {
        flat
    } else {
        let head: String = flat.chars().take(RECENT_CHARS - 1).collect();
        format!("{}\u{2026}", head.trim_end())
    }
}

fn recent(f: &Facts) -> Entry {
    if f.recent.is_empty() {
        return Entry::Submenu {
            label: "Recent".into(),
            enabled: false,
            items: Vec::new(),
        };
    }
    Entry::Submenu {
        label: "Recent".into(),
        enabled: true,
        items: f
            .recent
            .iter()
            .take(RECENT_SHOWN)
            .enumerate()
            .map(|(i, t)| run(Command::CopyRecent(i), snippet(t), true))
            .collect(),
    }
}

/// Builds the icon and menu for `facts`.
pub fn build(f: &Facts) -> MenuModel {
    let icon = match f.state {
        StateKind::Listening => IconState::Listening,
        StateKind::Finishing | StateKind::Cleaning => IconState::Working,
        _ if f.paused => IconState::Paused,
        _ if blocking_problem(f) => IconState::NeedsYou,
        _ => IconState::Ready,
    };
    let (title, detail) = header(f);
    let mut entries = vec![text(title)];
    entries.extend(detail.map(text));
    entries.push(Entry::Separator);
    match f.state {
        StateKind::Listening => {
            entries.push(run(Command::Finish, "Finish", true));
            entries.push(run(Command::Cancel, "Cancel, keep nothing", true));
            entries.push(Entry::Separator);
        }
        StateKind::Finishing | StateKind::Cleaning => {
            entries.push(run(Command::Cancel, "Cancel, keep nothing", true));
            entries.push(Entry::Separator);
        }
        _ => {
            let fixes = fixes(f);
            if !fixes.is_empty() {
                entries.extend(fixes);
                entries.push(Entry::Separator);
            }
            entries.push(run(
                Command::StartDictation,
                "Start dictation",
                can_start(f),
            ));
            entries.push(with_accel(
                run(Command::PasteLast, "Paste last dictation", f.can_paste),
                f.paste_chord.as_deref(),
            ));
            entries.push(recent(f));
            entries.push(Entry::Separator);
            entries.push(toggle(
                Command::ToggleCleanup,
                "Clean up text",
                f.cleanup_on,
            ));
            entries.push(toggle(
                Command::ToggleAutoInsert,
                "Insert automatically",
                f.auto_insert,
            ));
            entries.push(Entry::Separator);
        }
    }
    entries.push(text(memory_line(f)));
    entries.push(Entry::Separator);
    entries.push(with_accel(
        item(
            MenuAction::OpenSettingsApp,
            "Open Hark\u{2026}",
            f.settings_available,
        ),
        Some("cmd+,"),
    ));
    entries.push(item(
        MenuAction::OpenHistory,
        "History\u{2026}",
        f.settings_available,
    ));
    if let Some(v) = &f.update_version {
        entries.push(item(
            MenuAction::OpenUpdate,
            format!("Hark {v} is available \u{2014} Update\u{2026}"),
            f.settings_available,
        ));
    }
    entries.push(item(
        MenuAction::CheckForUpdates,
        if f.update_checking {
            "Checking for Updates\u{2026}"
        } else {
            "Check for Updates\u{2026}"
        },
        f.settings_available && !f.update_checking,
    ));
    entries.push(Entry::Separator);
    entries.push(item(
        MenuAction::TogglePause,
        if f.paused {
            "Resume Hark"
        } else {
            "Pause Hark"
        },
        true,
    ));
    entries.push(with_accel(
        item(MenuAction::Quit, "Quit Hark", true),
        Some("cmd+q"),
    ));
    MenuModel { icon, entries }
}

fn same_rows(a: &[Entry], b: &[Entry]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|pair| match pair {
            (Entry::Separator, Entry::Separator) => true,
            (
                Entry::Item {
                    action: x,
                    enabled: e,
                    checked: c,
                    highlight: h,
                    accel: k,
                    ..
                },
                Entry::Item {
                    action: y,
                    enabled: f,
                    checked: d,
                    highlight: i,
                    accel: l,
                    ..
                },
            ) => x == y && e == f && c == d && h == i && k == l,
            (
                Entry::Submenu {
                    enabled: e,
                    items: x,
                    ..
                },
                Entry::Submenu {
                    enabled: f,
                    items: y,
                    ..
                },
            ) => e == f && same_rows(x, y),
            _ => false,
        })
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// Whether two menus have the same rows, actions and flags, so only labels differ.
pub fn same_shape(a: &MenuModel, b: &MenuModel) -> bool {
    same_rows(&a.entries, &b.entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn granted() -> Permissions {
        Permissions {
            microphone: Permission::Granted,
            accessibility: Permission::Granted,
        }
    }

    fn facts() -> Facts {
        Facts {
            state: StateKind::Idle,
            listening_s: 0,
            paused: false,
            toggle: false,
            perms: granted(),
            hotkey_ok: true,
            model: ModelFact::Ready,
            agent_mb: Some(14),
            worker_mb: None,
            load_always: false,
            unload_after_s: 120,
            settings_available: true,
            config_error: false,
            shortcut: "fn".into(),
            secure_input: None,
            update_version: None,
            update_checking: false,
            can_paste: true,
            paste_chord: Some("ctrl+option+v".into()),
            recent: vec!["first thing".into(), "second thing".into()],
            cleanup_on: true,
            auto_insert: true,
        }
    }

    fn labels(m: &MenuModel) -> Vec<String> {
        m.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item { label, .. } | Entry::Submenu { label, .. } => Some(label.clone()),
                Entry::Separator => None,
            })
            .collect()
    }

    fn find<'a>(m: &'a MenuModel, wanted: &str) -> &'a Entry {
        m.entries
            .iter()
            .find(|e| match e {
                Entry::Item { label, .. } | Entry::Submenu { label, .. } => label == wanted,
                Entry::Separator => false,
            })
            .unwrap_or_else(|| panic!("no row {wanted:?} in {:?}", labels(m)))
    }

    fn enabled(m: &MenuModel, wanted: &str) -> bool {
        match find(m, wanted) {
            Entry::Item { enabled, .. } | Entry::Submenu { enabled, .. } => *enabled,
            Entry::Separator => unreachable!(),
        }
    }

    fn missing_accessibility() -> Facts {
        Facts {
            perms: Permissions {
                accessibility: Permission::Denied,
                ..granted()
            },
            ..facts()
        }
    }

    #[test]
    fn ready_menu_follows_the_canvas() {
        let m = build(&facts());
        assert_eq!(m.icon, IconState::Ready);
        assert_eq!(
            labels(&m),
            [
                "Hark is ready",
                "Hold fn anywhere and talk",
                "Start dictation",
                "Paste last dictation",
                "Recent",
                "Clean up text",
                "Insert automatically",
                "Using 14 MB \u{b7} models load when you talk",
                "Open Hark\u{2026}",
                "History\u{2026}",
                "Check for Updates\u{2026}",
                "Pause Hark",
                "Quit Hark"
            ]
        );
        for row in [
            "Start dictation",
            "Paste last dictation",
            "Recent",
            "Open Hark\u{2026}",
        ] {
            assert!(enabled(&m, row), "{row}");
        }
    }

    #[test]
    fn key_equivalents() {
        let m = build(&facts());
        let accel = |l: &str| match find(&m, l) {
            Entry::Item { accel, .. } => accel.clone(),
            _ => None,
        };
        assert_eq!(accel("Open Hark\u{2026}").as_deref(), Some("cmd+,"));
        assert_eq!(accel("Quit Hark").as_deref(), Some("cmd+q"));
        assert_eq!(
            accel("Paste last dictation").as_deref(),
            Some("ctrl+option+v")
        );
        let off = build(&Facts {
            paste_chord: None,
            ..facts()
        });
        assert!(matches!(
            find(&off, "Paste last dictation"),
            Entry::Item { accel: None, .. }
        ));
    }

    #[test]
    fn the_header_names_the_shortcut_and_the_mode() {
        let l = labels(&build(&Facts {
            shortcut: "\u{2303} \u{2325} Space".into(),
            toggle: true,
            ..facts()
        }));
        assert_eq!(l[1], "Tap \u{2303} \u{2325} Space anywhere and talk");
    }

    #[test]
    fn listening_menu_has_a_live_timer_finish_and_cancel() {
        let m = build(&Facts {
            state: StateKind::Listening,
            listening_s: 72,
            worker_mb: Some(468),
            ..facts()
        });
        assert_eq!(m.icon, IconState::Listening);
        assert_eq!(
            labels(&m),
            [
                "Listening \u{b7} 1:12",
                "Finish",
                "Cancel, keep nothing",
                "Using 482 MB while listening. Back to 14 MB two minutes after you stop.",
                "Open Hark\u{2026}",
                "History\u{2026}",
                "Check for Updates\u{2026}",
                "Pause Hark",
                "Quit Hark"
            ]
        );
        assert!(enabled(&m, "Finish") && enabled(&m, "Cancel, keep nothing"));
        let early = build(&Facts {
            state: StateKind::Listening,
            listening_s: 5,
            ..facts()
        });
        assert_eq!(labels(&early)[0], "Listening \u{b7} 0:05");
    }

    #[test]
    fn listening_memory_with_models_kept_loaded() {
        let m = build(&Facts {
            state: StateKind::Listening,
            worker_mb: Some(468),
            load_always: true,
            ..facts()
        });
        assert!(labels(&m).contains(&"Using 482 MB while listening. Models stay loaded.".into()));
    }

    #[test]
    fn working_menu_offers_only_cancel() {
        let m = build(&Facts {
            state: StateKind::Cleaning,
            ..facts()
        });
        assert_eq!(m.icon, IconState::Working);
        let l = labels(&m);
        assert_eq!(l[0], "Tidying up\u{2026}");
        assert!(l.contains(&"Cancel, keep nothing".into()));
        assert!(!l.contains(&"Start dictation".into()));
    }

    #[test]
    fn humanised_unload_times() {
        let cases = [
            (2, "2 seconds"),
            (30, "30 seconds"),
            (60, "a minute"),
            (120, "two minutes"),
            (600, "ten minutes"),
            (900, "15 minutes"),
            (3600, "an hour"),
            (7200, "2 hours"),
        ];
        for (secs, want) in cases {
            assert_eq!(humanise(secs), want, "{secs}");
        }
    }

    #[test]
    fn memory_while_idle() {
        let with_worker = build(&Facts {
            worker_mb: Some(480),
            ..facts()
        });
        assert!(labels(&with_worker).contains(&"Using 14 MB \u{b7} 480 MB while talking".into()));
        let always = build(&Facts {
            load_always: true,
            ..facts()
        });
        assert!(labels(&always).contains(&"Using 14 MB \u{b7} models stay loaded".into()));
        let unknown = build(&Facts {
            agent_mb: None,
            ..facts()
        });
        assert!(labels(&unknown).contains(&"Using -- MB \u{b7} models load when you talk".into()));
    }

    #[test]
    fn needs_you_puts_the_highlighted_fix_first_and_greys_the_rest() {
        let m = build(&missing_accessibility());
        assert_eq!(m.icon, IconState::NeedsYou);
        let l = labels(&m);
        assert_eq!(l[0], "Hark can't see the fn key");
        assert_eq!(
            l[1],
            "It needs Accessibility access. Until then, text goes to the clipboard."
        );
        assert_eq!(l[2], "Allow Accessibility (for fn and typing)\u{2026}");
        assert!(matches!(
            find(&m, "Allow Accessibility (for fn and typing)\u{2026}"),
            Entry::Item {
                highlight: true,
                enabled: true,
                action: Some(MenuAction::AllowAccessibility),
                ..
            }
        ));
        assert!(!enabled(&m, "Start dictation"));
        assert!(l.contains(&"Start dictation".into()), "greyed, not hidden");
        assert!(l.contains(&"Paste last dictation".into()));
        assert!(l.contains(&"Open Hark\u{2026}".into()));
        assert!(l.contains(&"Quit Hark".into()));
    }

    #[test]
    fn the_fix_row_is_the_first_enabled_action() {
        let m = build(&Facts {
            model: ModelFact::Missing,
            ..facts()
        });
        assert_eq!(m.icon, IconState::NeedsYou);
        assert_eq!(labels(&m)[0], "Hark needs a speech model");
        let first = m.entries.iter().find_map(|e| match e {
            Entry::Item {
                action: Some(a),
                enabled: true,
                ..
            } => Some(*a),
            _ => None,
        });
        assert_eq!(first, Some(MenuAction::DownloadModel));
        assert!(!enabled(&m, "Start dictation"));
    }

    #[test]
    fn download_progress_is_greyed() {
        let m = build(&Facts {
            model: ModelFact::Downloading(42),
            ..facts()
        });
        assert!(labels(&m)[0].contains("42%"));
        assert!(m.entries.iter().any(|e| matches!(
            e,
            Entry::Item {
                action: Some(MenuAction::DownloadModel),
                enabled: false,
                ..
            }
        )));
    }

    #[test]
    fn denied_mic_and_missing_accessibility() {
        let m = build(&Facts {
            perms: Permissions {
                microphone: Permission::Denied,
                accessibility: Permission::Denied,
            },
            hotkey_ok: false,
            ..facts()
        });
        assert_eq!(m.icon, IconState::NeedsYou);
        assert_eq!(labels(&m)[0], "Hark can't use the microphone");
        let l = labels(&m);
        assert!(l.contains(&"Allow the microphone\u{2026}".to_string()));
        assert!(l.contains(&"Allow Accessibility (for fn and typing)\u{2026}".to_string()));
    }

    #[test]
    fn the_shortcut_label_replaces_fn() {
        let right = Facts {
            shortcut: "right \u{2325}".into(),
            toggle: true,
            ..facts()
        };
        assert_eq!(
            labels(&build(&right))[1],
            "Tap right \u{2325} anywhere and talk"
        );
        let chord = Facts {
            shortcut: "\u{2303} \u{2325} Space".into(),
            ..missing_accessibility()
        };
        let l = labels(&build(&chord));
        assert_eq!(l[0], "Hark can't see your shortcut");
        assert!(
            l.contains(&"Allow Accessibility (for your shortcut and typing)\u{2026}".to_string())
        );
        let one = Facts {
            shortcut: "F13".into(),
            hotkey_ok: false,
            ..facts()
        };
        let l = labels(&build(&one));
        assert_eq!(l[0], "Hark can't see the F13 key");
        assert!(l.contains(&"Allow Accessibility (for F13 and typing)\u{2026}".to_string()));
    }

    #[test]
    fn secure_input_is_amber_and_names_the_owner() {
        let on = |owner: Option<&str>| {
            build(&Facts {
                secure_input: Some(SecureInput {
                    owner: owner.map(str::to_owned),
                }),
                ..facts()
            })
        };
        let m = on(Some("1Password"));
        assert_eq!(m.icon, IconState::NeedsYou);
        assert_eq!(
            labels(&m)[0],
            "Secure input is on (1Password) \u{2014} Hark can't hear your shortcut"
        );
        assert_eq!(
            labels(&on(None))[0],
            "Secure input is on \u{2014} Hark can't hear your shortcut"
        );
        assert!(
            enabled(&on(None), "Start dictation"),
            "the menu still starts dictation"
        );
    }

    #[test]
    fn pausing_dims_the_icon_and_greys_start() {
        let m = build(&Facts {
            paused: true,
            model: ModelFact::Missing,
            ..facts()
        });
        assert_eq!(m.icon, IconState::Paused);
        assert_eq!(labels(&m)[0], "Hark is paused");
        assert!(labels(&m).contains(&"Resume Hark".to_string()));
        assert!(!enabled(&m, "Start dictation"));
    }

    #[test]
    fn active_states_win_over_problems() {
        let m = build(&Facts {
            state: StateKind::Listening,
            model: ModelFact::Missing,
            ..facts()
        });
        assert_eq!(m.icon, IconState::Listening);
        assert!(labels(&m)[0].starts_with("Listening"));
    }

    #[test]
    fn start_is_greyed_while_a_review_is_waiting() {
        let m = build(&Facts {
            state: StateKind::Ready,
            ..facts()
        });
        assert!(!enabled(&m, "Start dictation"));
    }

    #[test]
    fn paste_follows_the_snapshot() {
        let m = build(&Facts {
            can_paste: false,
            ..facts()
        });
        assert!(!enabled(&m, "Paste last dictation"));
        assert!(labels(&m).contains(&"Paste last dictation".to_string()));
    }

    #[test]
    fn recent_lists_five_truncated_rows_that_copy() {
        let long = "word ".repeat(30);
        let m = build(&Facts {
            recent: (0..7).map(|i| format!("{i} {long}")).collect(),
            ..facts()
        });
        let Entry::Submenu { enabled, items, .. } = find(&m, "Recent") else {
            panic!("Recent is a submenu");
        };
        assert!(*enabled);
        assert_eq!(items.len(), 5);
        for (i, e) in items.iter().enumerate() {
            let Entry::Item { action, label, .. } = e else {
                panic!()
            };
            assert_eq!(*action, Some(MenuAction::Run(Command::CopyRecent(i))));
            assert!(label.chars().count() <= 40, "{label}");
            assert!(label.ends_with('\u{2026}'));
            assert!(label.starts_with(&i.to_string()));
        }
    }

    #[test]
    fn recent_collapses_whitespace_and_keeps_short_text() {
        assert_eq!(snippet("  hello \n\n there  "), "hello there");
    }

    #[test]
    fn no_recent_dictations_means_a_disabled_row() {
        let m = build(&Facts {
            recent: Vec::new(),
            can_paste: false,
            ..facts()
        });
        assert!(matches!(
            find(&m, "Recent"),
            Entry::Submenu {
                enabled: false,
                items,
                ..
            } if items.is_empty()
        ));
    }

    #[test]
    fn toggles_show_their_checkmarks() {
        let checked = |m: &MenuModel, l: &str| match find(m, l) {
            Entry::Item {
                checked, action, ..
            } => (*checked, *action),
            _ => panic!(),
        };
        let m = build(&facts());
        assert_eq!(
            checked(&m, "Clean up text"),
            (Some(true), Some(MenuAction::Run(Command::ToggleCleanup)))
        );
        assert_eq!(
            checked(&m, "Insert automatically"),
            (Some(true), Some(MenuAction::Run(Command::ToggleAutoInsert)))
        );
        let m = build(&Facts {
            cleanup_on: false,
            auto_insert: false,
            ..facts()
        });
        assert_eq!(checked(&m, "Clean up text").0, Some(false));
        assert_eq!(checked(&m, "Insert automatically").0, Some(false));
    }

    #[test]
    fn an_available_update_gets_its_own_line_above_the_check() {
        let m = build(&Facts {
            update_version: Some("0.4.0".into()),
            ..facts()
        });
        let l = labels(&m);
        let at = l
            .iter()
            .position(|x| x == "Hark 0.4.0 is available \u{2014} Update\u{2026}")
            .unwrap();
        assert_eq!(l[at + 1], "Check for Updates\u{2026}");
        assert!(matches!(
            find(&m, "Hark 0.4.0 is available \u{2014} Update\u{2026}"),
            Entry::Item {
                action: Some(MenuAction::OpenUpdate),
                ..
            }
        ));
    }

    #[test]
    fn the_check_item_is_disabled_while_checking() {
        let m = build(&Facts {
            update_checking: true,
            ..facts()
        });
        assert!(!enabled(&m, "Checking for Updates\u{2026}"));
    }

    #[test]
    fn settings_rows_grey_when_the_app_is_missing() {
        let m = build(&Facts {
            settings_available: false,
            ..facts()
        });
        assert!(!enabled(&m, "Open Hark\u{2026}"));
        assert!(!enabled(&m, "History\u{2026}"));
    }

    #[test]
    fn shape_ignores_labels_only() {
        let a = build(&facts());
        let b = build(&Facts {
            agent_mb: Some(15),
            ..facts()
        });
        assert_ne!(a, b);
        assert!(same_shape(&a, &b));
        let c = build(&Facts {
            model: ModelFact::Missing,
            ..facts()
        });
        assert!(!same_shape(&a, &c));
        let d = build(&Facts {
            recent: vec!["only one".into()],
            ..facts()
        });
        assert!(!same_shape(&a, &d));
        let e = build(&Facts {
            cleanup_on: false,
            ..facts()
        });
        assert!(!same_shape(&a, &e));
    }

    #[test]
    fn a_ticking_timer_keeps_the_shape() {
        let at = |s| {
            build(&Facts {
                state: StateKind::Listening,
                listening_s: s,
                ..facts()
            })
        };
        assert!(same_shape(&at(1), &at(2)));
    }

    #[test]
    fn ids_round_trip() {
        for a in MenuAction::PLAIN.into_iter().chain([
            MenuAction::Run(Command::PasteLast),
            MenuAction::Run(Command::CopyRecent(3)),
            MenuAction::Run(Command::ToggleCleanup),
        ]) {
            assert_eq!(MenuAction::from_id(&a.id()), Some(a));
        }
        assert_eq!(MenuAction::from_id("nope"), None);
    }
}
