//! Hold-to-talk through the xdg-desktop-portal `GlobalShortcuts` interface: the portal emits
//! `Activated` when the bound shortcut goes down and `Deactivated` when it comes up, which is the
//! press/release pair hold mode needs, without reading input devices.
//!
//! Backends: xdg-desktop-portal-hyprland (shortcut is bound in `hyprland.conf` with the
//! `global` dispatcher, press and release both reported), xdg-desktop-portal-kde (Plasma 5.27+,
//! the user assigns the key in System Settings), GNOME 48+ (xdg-desktop-portal-gnome, binds
//! through a dialog). sway, river and niri have no portal backend: use the `dictate` IPC commands.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;

use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::message::Type;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

use crate::{Edge, Error, Result};

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// Whether the portal offers `GlobalShortcuts` on this session; returns its version.
pub fn version() -> Option<u32> {
    let conn = Connection::session().ok()?;
    let proxy = Proxy::new(&conn, DEST, PATH, IFACE).ok()?;
    proxy.get_property::<u32>("version").ok()
}

/// A bound shortcut. Dropping it stops forwarding edges.
pub struct PortalHotkey {
    _thread: JoinHandle<()>,
    _conn: Connection,
}

fn token(prefix: &str) -> String {
    format!("{prefix}{}", std::process::id())
}

fn request_path(conn: &Connection, token: &str) -> Result<OwnedObjectPath> {
    let name = conn
        .unique_name()
        .ok_or_else(|| Error::sys("no bus name"))?
        .trim_start_matches(':')
        .replace('.', "_");
    ObjectPath::try_from(format!("{PATH}/request/{name}/{token}"))
        .map(Into::into)
        .map_err(Error::sys)
}

fn response(conn: &Connection, request: &OwnedObjectPath) -> Result<MessageIterator> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(REQUEST)
        .map_err(Error::sys)?
        .member("Response")
        .map_err(Error::sys)?
        .path(request.as_ref())
        .map_err(Error::sys)?
        .build();
    MessageIterator::for_match_rule(rule, conn, Some(8)).map_err(Error::sys)
}

fn wait(mut it: MessageIterator) -> Result<HashMap<String, OwnedValue>> {
    let msg = it
        .next()
        .ok_or_else(|| Error::sys("portal closed"))?
        .map_err(Error::sys)?;
    let (code, results): (u32, HashMap<String, OwnedValue>) =
        msg.body().deserialize().map_err(Error::sys)?;
    if code != 0 {
        return Err(Error::System(format!(
            "portal request ended with code {code}"
        )));
    }
    Ok(results)
}

/// Creates a session, binds one shortcut and forwards its edges to `tx`.
///
/// `id` is the stable shortcut id (`dictate`), `description` the label the portal shows, and
/// `preferred` an XDG shortcut string such as `CTRL+ALT+space` (a hint: the user or compositor
/// config has the final say).
pub fn start(
    id: &str,
    description: &str,
    preferred: &str,
    tx: Sender<Edge>,
) -> Result<PortalHotkey> {
    let conn = Connection::session().map_err(Error::sys)?;
    let proxy = Proxy::new(&conn, DEST, PATH, IFACE)
        .map_err(|e| Error::Unavailable(format!("no GlobalShortcuts portal: {e}")))?;
    proxy
        .get_property::<u32>("version")
        .map_err(|e| Error::Unavailable(format!("no GlobalShortcuts portal: {e}")))?;

    let create_token = token("hark_create");
    let session_token = token("hark_session");
    let path = request_path(&conn, &create_token)?;
    let waiting = response(&conn, &path)?;
    let options: HashMap<&str, Value> = HashMap::from([
        ("handle_token", Value::from(create_token.as_str())),
        ("session_handle_token", Value::from(session_token.as_str())),
    ]);
    proxy
        .call_method("CreateSession", &(options,))
        .map_err(Error::sys)?;
    let results = wait(waiting)?;
    let session: String = results
        .get("session_handle")
        .and_then(|v| v.downcast_ref::<String>().ok())
        .ok_or_else(|| Error::sys("no session handle"))?;
    let session = ObjectPath::try_from(session).map_err(Error::sys)?;

    let bind_token = token("hark_bind");
    let path = request_path(&conn, &bind_token)?;
    let waiting = response(&conn, &path)?;
    let props: HashMap<&str, Value> = HashMap::from([
        ("description", Value::from(description)),
        ("preferred_trigger", Value::from(preferred)),
    ]);
    let shortcuts = vec![(id, props)];
    let options: HashMap<&str, Value> =
        HashMap::from([("handle_token", Value::from(bind_token.as_str()))]);
    proxy
        .call_method("BindShortcuts", &(&session, shortcuts, "", options))
        .map_err(Error::sys)?;
    wait(waiting)?;

    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(IFACE)
        .map_err(Error::sys)?
        .path(PATH)
        .map_err(Error::sys)?
        .build();
    let signals = MessageIterator::for_match_rule(rule, &conn, Some(64)).map_err(Error::sys)?;
    let want = id.to_owned();
    let thread = std::thread::spawn(move || {
        for msg in signals.flatten() {
            let header = msg.header();
            let edge = match header.member().map(|m| m.as_str()) {
                Some("Activated") => Edge::Down,
                Some("Deactivated") => Edge::Up,
                _ => continue,
            };
            let Ok((_, got, _, _)) =
                msg.body()
                    .deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>)>()
            else {
                continue;
            };
            if got == want && tx.send(edge).is_err() {
                break;
            }
        }
    });
    Ok(PortalHotkey {
        _thread: thread,
        _conn: conn,
    })
}
