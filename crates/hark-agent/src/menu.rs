//! What the menu bar shows: the icon state and the menu, derived from plain facts so the logic
//! is testable without a Mac.

use hark_core::session::StateKind;
use hark_platform::{Permission, Permissions, SecureInput};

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
    /// Fix the Input Monitoring permission.
    AllowInputMonitoring,
    /// Fix the Accessibility permission.
    AllowAccessibility,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl MenuAction {
    /// Stable id used by the native menu.
    pub fn id(self) -> &'static str {
        match self {
            MenuAction::OpenSettingsApp => "settings",
            MenuAction::OpenHistory => "history",
            MenuAction::TogglePause => "pause",
            MenuAction::CheckForUpdates => "check-update",
            MenuAction::OpenUpdate => "open-update",
            MenuAction::Quit => "quit",
            MenuAction::DownloadModel => "download-model",
            MenuAction::AllowMicrophone => "allow-microphone",
            MenuAction::AllowInputMonitoring => "allow-input-monitoring",
            MenuAction::AllowAccessibility => "allow-accessibility",
        }
    }

    /// Inverse of [`MenuAction::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        [
            MenuAction::OpenSettingsApp,
            MenuAction::OpenHistory,
            MenuAction::TogglePause,
            MenuAction::CheckForUpdates,
            MenuAction::OpenUpdate,
            MenuAction::Quit,
            MenuAction::DownloadModel,
            MenuAction::AllowMicrophone,
            MenuAction::AllowInputMonitoring,
            MenuAction::AllowAccessibility,
        ]
        .into_iter()
        .find(|a| a.id() == id)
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

/// Everything the menu depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// Dictation state.
    pub state: StateKind,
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

fn text(label: impl Into<String>) -> Entry {
    Entry::Item {
        action: None,
        label: label.into(),
        enabled: false,
    }
}

fn item(action: MenuAction, label: impl Into<String>, enabled: bool) -> Entry {
    Entry::Item {
        action: Some(action),
        label: label.into(),
        enabled,
    }
}

/// What to call the shortcut in a sentence: "the fn key" for one key, "your shortcut" for a chord.
fn the_key(f: &Facts) -> String {
    if f.shortcut.contains(' ') && !f.shortcut.starts_with("right ") {
        "your shortcut".into()
    } else {
        format!("the {} key", f.shortcut)
    }
}

fn blocking_problem(f: &Facts) -> bool {
    f.secure_input.is_some()
        || f.model != ModelFact::Ready
        || f.perms.microphone != Permission::Granted
        || f.perms.input_monitoring != Permission::Granted
        || !f.hotkey_ok
}

fn sentence(f: &Facts) -> String {
    match f.state {
        StateKind::Listening => return "Listening\u{2026}".into(),
        StateKind::Finishing | StateKind::Cleaning => return "Tidying up\u{2026}".into(),
        _ => {}
    }
    if f.paused {
        return "Hark is paused".into();
    }
    if let Some(secure) = &f.secure_input {
        return match &secure.owner {
            Some(app) => {
                format!("Secure input is on ({app}) \u{2014} Hark can't hear your shortcut")
            }
            None => "Secure input is on \u{2014} Hark can't hear your shortcut".into(),
        };
    }
    match f.model {
        ModelFact::Missing => return "Hark needs a speech model".into(),
        ModelFact::Downloading(pct) => {
            return format!("Downloading the speech model\u{2026} {pct}%");
        }
        ModelFact::Ready => {}
    }
    if f.perms.microphone != Permission::Granted {
        return "Hark can't use the microphone".into();
    }
    if f.perms.input_monitoring != Permission::Granted || !f.hotkey_ok {
        return format!("Hark can't see {}", the_key(f));
    }
    if f.config_error {
        return "config.toml has a problem, using the last good settings".into();
    }
    if f.perms.accessibility != Permission::Granted {
        return "Ready \u{b7} text will be copied, not typed (allow Accessibility)".into();
    }
    let verb = if f.toggle { "tap" } else { "hold" };
    format!("Ready \u{b7} {verb} {} to talk", f.shortcut)
}

fn memory_line(f: &Facts) -> String {
    let agent = f
        .agent_mb
        .map_or_else(|| "Using --".into(), |m| format!("Using {m} MB"));
    match f.worker_mb {
        Some(w) => format!("{agent} \u{b7} {w} MB while talking"),
        None => format!("{agent} \u{b7} models load when you talk"),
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
    if f.perms.input_monitoring != Permission::Granted || !f.hotkey_ok {
        out.push(item(
            MenuAction::AllowInputMonitoring,
            format!(
                "Allow Input Monitoring (for {})\u{2026}",
                if the_key(f) == "your shortcut" {
                    "your shortcut".to_owned()
                } else {
                    f.shortcut.clone()
                }
            ),
            true,
        ));
    }
    if f.perms.accessibility != Permission::Granted {
        out.push(item(
            MenuAction::AllowAccessibility,
            "Allow Accessibility (to type for you)\u{2026}",
            true,
        ));
    }
    out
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
    let mut entries = vec![text(sentence(f)), text(memory_line(f)), Entry::Separator];
    let fixes = fixes(f);
    if !fixes.is_empty() {
        entries.extend(fixes);
        entries.push(Entry::Separator);
    }
    entries.push(item(
        MenuAction::OpenSettingsApp,
        "Open Hark Settings\u{2026}",
        f.settings_available,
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
    entries.push(item(MenuAction::Quit, "Quit Hark", true));
    MenuModel { icon, entries }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// Whether two menus have the same rows, actions and enabled flags, so only labels differ.
pub fn same_shape(a: &MenuModel, b: &MenuModel) -> bool {
    a.entries.len() == b.entries.len()
        && a.entries.iter().zip(&b.entries).all(|pair| match pair {
            (Entry::Separator, Entry::Separator) => true,
            (
                Entry::Item {
                    action: x,
                    enabled: e,
                    ..
                },
                Entry::Item {
                    action: y,
                    enabled: f,
                    ..
                },
            ) => x == y && e == f,
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn granted() -> Permissions {
        Permissions {
            microphone: Permission::Granted,
            input_monitoring: Permission::Granted,
            accessibility: Permission::Granted,
        }
    }

    fn facts() -> Facts {
        Facts {
            state: StateKind::Idle,
            paused: false,
            toggle: false,
            perms: granted(),
            hotkey_ok: true,
            model: ModelFact::Ready,
            agent_mb: Some(14),
            worker_mb: None,
            settings_available: true,
            config_error: false,
            shortcut: "fn".into(),
            secure_input: None,
            update_version: None,
            update_checking: false,
        }
    }

    fn labels(m: &MenuModel) -> Vec<String> {
        m.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item { label, .. } => Some(label.clone()),
                Entry::Separator => None,
            })
            .collect()
    }

    #[test]
    fn ready_menu() {
        let m = build(&facts());
        assert_eq!(m.icon, IconState::Ready);
        let l = labels(&m);
        assert_eq!(l[0], "Ready \u{b7} hold fn to talk");
        assert_eq!(l[1], "Using 14 MB \u{b7} models load when you talk");
        assert_eq!(
            &l[2..],
            [
                "Open Hark Settings\u{2026}",
                "History\u{2026}",
                "Check for Updates\u{2026}",
                "Pause Hark",
                "Quit Hark"
            ]
        );
    }

    #[test]
    fn an_available_update_gets_its_own_line_above_the_check() {
        let m = build(&Facts {
            update_version: Some("0.4.0".into()),
            ..facts()
        });
        let l = labels(&m);
        assert_eq!(l[4], "Hark 0.4.0 is available \u{2014} Update\u{2026}");
        assert_eq!(l[5], "Check for Updates\u{2026}");
        let id = m.entries.iter().find_map(|e| match e {
            Entry::Item { action, label, .. } if label.starts_with("Hark 0.4.0") => *action,
            _ => None,
        });
        assert_eq!(id, Some(MenuAction::OpenUpdate));
    }

    #[test]
    fn the_check_item_is_disabled_while_checking() {
        let m = build(&Facts {
            update_checking: true,
            ..facts()
        });
        assert!(m.entries.iter().any(|e| matches!(e, Entry::Item {
            label, enabled: false, action: Some(MenuAction::CheckForUpdates)
        } if label == "Checking for Updates\u{2026}")));
    }

    #[test]
    fn memory_line_includes_worker() {
        let m = build(&Facts {
            worker_mb: Some(480),
            ..facts()
        });
        assert_eq!(labels(&m)[1], "Using 14 MB \u{b7} 480 MB while talking");
    }

    #[test]
    fn missing_model_puts_the_fix_first() {
        let m = build(&Facts {
            model: ModelFact::Missing,
            ..facts()
        });
        assert_eq!(m.icon, IconState::NeedsYou);
        assert_eq!(labels(&m)[0], "Hark needs a speech model");
        let first_enabled = m
            .entries
            .iter()
            .find_map(|e| match e {
                Entry::Item {
                    action: Some(a),
                    enabled: true,
                    ..
                } => Some(*a),
                _ => None,
            })
            .unwrap();
        assert_eq!(first_enabled, MenuAction::DownloadModel);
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
    fn denied_mic_and_missing_input_monitoring() {
        let m = build(&Facts {
            perms: Permissions {
                microphone: Permission::Denied,
                input_monitoring: Permission::Denied,
                accessibility: Permission::Granted,
            },
            hotkey_ok: false,
            ..facts()
        });
        assert_eq!(m.icon, IconState::NeedsYou);
        assert_eq!(labels(&m)[0], "Hark can't use the microphone");
        let l = labels(&m);
        assert!(l.contains(&"Allow the microphone\u{2026}".to_string()));
        assert!(l.contains(&"Allow Input Monitoring (for fn)\u{2026}".to_string()));
    }

    #[test]
    fn the_shortcut_label_replaces_fn() {
        let right = Facts {
            shortcut: "right \u{2325}".into(),
            toggle: true,
            ..facts()
        };
        assert_eq!(
            labels(&build(&right))[0],
            "Ready \u{b7} tap right \u{2325} to talk"
        );
        let chord = Facts {
            shortcut: "\u{2303} \u{2325} Space".into(),
            perms: Permissions {
                input_monitoring: Permission::Denied,
                ..granted()
            },
            ..facts()
        };
        let l = labels(&build(&chord));
        assert_eq!(l[0], "Hark can't see your shortcut");
        assert!(l.contains(&"Allow Input Monitoring (for your shortcut)\u{2026}".to_string()));
        let one = Facts {
            shortcut: "F13".into(),
            hotkey_ok: false,
            ..facts()
        };
        let l = labels(&build(&one));
        assert_eq!(l[0], "Hark can't see the F13 key");
        assert!(l.contains(&"Allow Input Monitoring (for F13)\u{2026}".to_string()));
    }

    #[test]
    fn missing_accessibility_says_text_will_be_copied() {
        let m = build(&Facts {
            perms: Permissions {
                accessibility: Permission::Denied,
                ..granted()
            },
            ..facts()
        });
        assert_eq!(
            labels(&m)[0],
            "Ready \u{b7} text will be copied, not typed (allow Accessibility)"
        );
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
    }

    #[test]
    fn pausing_dims_the_icon() {
        let m = build(&Facts {
            paused: true,
            model: ModelFact::Missing,
            ..facts()
        });
        assert_eq!(m.icon, IconState::Paused);
    }

    #[test]
    fn missing_accessibility_is_not_amber() {
        let m = build(&Facts {
            perms: Permissions {
                accessibility: Permission::Denied,
                ..granted()
            },
            ..facts()
        });
        assert_eq!(m.icon, IconState::Ready);
        assert!(labels(&m).contains(&"Allow Accessibility (to type for you)\u{2026}".to_string()));
    }

    #[test]
    fn active_states_win_over_problems() {
        let m = build(&Facts {
            state: StateKind::Listening,
            model: ModelFact::Missing,
            ..facts()
        });
        assert_eq!(m.icon, IconState::Listening);
        assert_eq!(labels(&m)[0], "Listening\u{2026}");
        let w = build(&Facts {
            state: StateKind::Cleaning,
            ..facts()
        });
        assert_eq!(w.icon, IconState::Working);
    }

    #[test]
    fn paused_and_greyed_settings() {
        let m = build(&Facts {
            paused: true,
            settings_available: false,
            toggle: true,
            ..facts()
        });
        assert_eq!(labels(&m)[0], "Hark is paused");
        assert!(labels(&m).contains(&"Resume Hark".to_string()));
        assert!(m.entries.iter().any(|e| matches!(
            e,
            Entry::Item {
                action: Some(MenuAction::OpenSettingsApp),
                enabled: false,
                ..
            }
        )));
        let t = build(&Facts {
            toggle: true,
            ..facts()
        });
        assert_eq!(labels(&t)[0], "Ready \u{b7} tap fn to talk");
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
    }

    #[test]
    fn ids_round_trip() {
        for a in [
            MenuAction::OpenSettingsApp,
            MenuAction::OpenHistory,
            MenuAction::TogglePause,
            MenuAction::CheckForUpdates,
            MenuAction::OpenUpdate,
            MenuAction::Quit,
            MenuAction::DownloadModel,
            MenuAction::AllowMicrophone,
            MenuAction::AllowInputMonitoring,
            MenuAction::AllowAccessibility,
        ] {
            assert_eq!(MenuAction::from_id(a.id()), Some(a));
        }
        assert_eq!(MenuAction::from_id("nope"), None);
    }
}
