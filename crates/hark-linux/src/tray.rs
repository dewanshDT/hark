//! The tray icon as a StatusNotifierItem, which waybar, KDE, and GNOME (with the AppIndicator
//! extension) show. `ksni` speaks the protocol directly over D-Bus (no GTK, no libappindicator).

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Icon, Tray};

use crate::{Error, Result};

/// What a tray menu click asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// Open Hark Settings.
    OpenSettings,
    /// Quit the agent.
    Quit,
}

struct HarkTray {
    pixmap: Icon,
    on_action: Box<dyn Fn(TrayAction) + Send + Sync>,
}

impl Tray for HarkTray {
    fn id(&self) -> String {
        "dev.dewansh.hark".into()
    }

    fn title(&self) -> String {
        "Hark".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![self.pixmap.clone()]
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Open Hark Settings".into(),
                activate: Box::new(|t: &mut Self| (t.on_action)(TrayAction::OpenSettings)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit Hark".into(),
                activate: Box::new(|t: &mut Self| (t.on_action)(TrayAction::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// A live tray icon; dropping it removes it.
pub struct TrayHandle(Handle<HarkTray>);

impl TrayHandle {
    /// Removes the icon.
    pub fn shutdown(self) {
        self.0.shutdown().wait();
    }
}

/// Registers the tray item. `argb` is `size * size` pixels, ARGB32 in network byte order
/// (A, R, G, B bytes), as the SNI spec wants.
pub fn spawn(
    size: i32,
    argb: Vec<u8>,
    on_action: impl Fn(TrayAction) + Send + Sync + 'static,
) -> Result<TrayHandle> {
    let tray = HarkTray {
        pixmap: Icon {
            width: size,
            height: size,
            data: argb,
        },
        on_action: Box::new(on_action),
    };
    tray.spawn()
        .map(TrayHandle)
        .map_err(|e| Error::Unavailable(format!("no StatusNotifierWatcher: {e}")))
}
