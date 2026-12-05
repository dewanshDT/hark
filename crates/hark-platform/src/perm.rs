/// State of one permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    /// Allowed.
    Granted,
    /// Refused, restricted, or (Accessibility) not granted yet.
    Denied,
    /// The user has not been asked.
    NotDetermined,
}

/// The permissions Hark needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permissions {
    /// Microphone capture.
    pub microphone: Permission,
    /// Seeing and swallowing keys, and typing / pasting into other apps. macOS cannot tell
    /// "never asked" from "refused", so this is only ever `Granted` or `Denied`.
    pub accessibility: Permission,
}

/// A Privacy & Security pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Microphone.
    Microphone,
    /// Accessibility.
    Accessibility,
    /// Keyboard (where macOS's fn key action lives).
    Keyboard,
}

impl Pane {
    pub(crate) fn url(self) -> &'static str {
        if cfg!(windows) {
            return match self {
                Pane::Microphone => "ms-settings:privacy-microphone",
                Pane::Accessibility => "ms-settings:easeofaccess",
                Pane::Keyboard => "ms-settings:keyboard",
            };
        }
        match self {
            Pane::Microphone => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
            }
            Pane::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            Pane::Keyboard => "x-apple.systempreferences:com.apple.Keyboard-Settings.extension",
        }
    }
}

pub(crate) fn is_granted(p: Permission) -> bool {
    p == Permission::Granted
}

/// `AVAuthorizationStatus`: 0 notDetermined, 1 restricted, 2 denied, 3 authorized.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn from_av_status(status: isize) -> Permission {
    match status {
        3 => Permission::Granted,
        0 => Permission::NotDetermined,
        _ => Permission::Denied,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn av_status_mapping() {
        assert_eq!(from_av_status(0), Permission::NotDetermined);
        assert_eq!(from_av_status(1), Permission::Denied);
        assert_eq!(from_av_status(2), Permission::Denied);
        assert_eq!(from_av_status(3), Permission::Granted);
    }

    #[test]
    #[cfg(not(windows))]
    fn pane_urls() {
        assert!(Pane::Microphone.url().ends_with("Privacy_Microphone"));
        assert!(Pane::Accessibility.url().ends_with("Privacy_Accessibility"));
    }
}
