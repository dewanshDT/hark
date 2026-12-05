//! The focused application. Hyprland answers `activewindow` on its IPC socket; elsewhere the
//! answer is `None` and callers insert without a target check (AT-SPI is the optional upgrade).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// The focused window's application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Focused {
    /// Application id (Wayland `app_id` / X11 class).
    pub class: String,
    /// Window title.
    pub title: String,
    /// Process id.
    pub pid: i32,
}

fn hypr_socket() -> Option<PathBuf> {
    let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(
        PathBuf::from(runtime)
            .join("hypr")
            .join(sig)
            .join(".socket.sock"),
    )
}

/// Asks Hyprland for the active window; `None` when not on Hyprland or nothing has focus.
pub fn hyprland() -> Option<Focused> {
    let mut stream = UnixStream::connect(hypr_socket()?).ok()?;
    stream.write_all(b"j/activewindow").ok()?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).ok()?;
    parse_hyprland(&reply)
}

fn parse_hyprland(json: &str) -> Option<Focused> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let class = v.get("class")?.as_str()?.to_owned();
    Some(Focused {
        class,
        title: v
            .get("title")
            .and_then(|t| t.as_str())
            .unwrap_or_default()
            .to_owned(),
        pid: v.get("pid").and_then(|p| p.as_i64()).unwrap_or(0) as i32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_activewindow_reply() {
        let f = parse_hyprland(r#"{"address":"0x1","class":"foot","title":"~","pid":42}"#).unwrap();
        assert_eq!(f.class, "foot");
        assert_eq!(f.pid, 42);
    }

    #[test]
    fn empty_reply_is_no_focus() {
        assert!(parse_hyprland("{}").is_none());
        assert!(parse_hyprland("").is_none());
    }
}
