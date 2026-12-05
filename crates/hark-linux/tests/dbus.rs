//! Runs the portal client and the tray against mock D-Bus services on a private session bus.
//! Skipped when `dbus-daemon` is not installed.
#![cfg(target_os = "linux")]

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use hark_linux::{Edge, portal, tray};
use zbus::blocking::connection::Builder;
use zbus::message::Header;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const REQUEST: &str = "org.freedesktop.portal.Request";

struct Bus(Child);

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn start_bus() -> Option<(Bus, String)> {
    let mut child = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address=1"])
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut line = String::new();
    BufReader::new(child.stdout.take()?)
        .read_line(&mut line)
        .ok()?;
    Some((Bus(child), line.trim().to_owned()))
}

struct MockPortal {
    conn: std::sync::Mutex<Option<zbus::blocking::Connection>>,
}

fn respond(
    conn: &zbus::blocking::Connection,
    hdr: &Header<'_>,
    options: &HashMap<String, OwnedValue>,
    extra: HashMap<String, OwnedValue>,
) -> OwnedObjectPath {
    let token: String = options["handle_token"].downcast_ref::<String>().unwrap();
    let sender = hdr
        .sender()
        .unwrap()
        .trim_start_matches(':')
        .replace('.', "_");
    let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    let (conn, emit) = (conn.clone(), path.clone());
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        conn.emit_signal(
            None::<&str>,
            emit.as_str(),
            REQUEST,
            "Response",
            &(0u32, extra),
        )
        .unwrap();
    });
    ObjectPath::try_from(path).unwrap().into()
}

#[zbus::interface(name = "org.freedesktop.portal.GlobalShortcuts")]
impl MockPortal {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }

    fn create_session(
        &self,
        options: HashMap<String, OwnedValue>,
        #[zbus(header)] hdr: Header<'_>,
    ) -> OwnedObjectPath {
        let session = "/org/freedesktop/portal/desktop/session/test/hark";
        let extra = HashMap::from([(
            "session_handle".to_owned(),
            Value::from(session).try_into().unwrap(),
        )]);
        let conn = self.conn.lock().unwrap().clone().unwrap();
        respond(&conn, &hdr, &options, extra)
    }

    fn bind_shortcuts(
        &self,
        _session: ObjectPath<'_>,
        shortcuts: Vec<(String, HashMap<String, OwnedValue>)>,
        _parent: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(header)] hdr: Header<'_>,
    ) -> OwnedObjectPath {
        assert_eq!(shortcuts[0].0, "dictate");
        let conn = self.conn.lock().unwrap().clone().unwrap();
        respond(&conn, &hdr, &options, HashMap::new())
    }
}

struct MockWatcher(mpsc::Sender<String>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl MockWatcher {
    fn register_status_notifier_item(&self, service: String) {
        let _ = self.0.send(service);
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

#[test]
fn portal_edges_and_tray_registration() {
    let Some((_bus, address)) = start_bus() else {
        eprintln!("dbus-daemon missing, skipping");
        return;
    };
    // SAFETY: the only test in this binary, and no other thread reads the environment yet.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };

    let portal_conn = Builder::address(address.as_str())
        .unwrap()
        .name("org.freedesktop.portal.Desktop")
        .unwrap()
        .serve_at(
            "/org/freedesktop/portal/desktop",
            MockPortal {
                conn: std::sync::Mutex::new(None),
            },
        )
        .unwrap()
        .build()
        .unwrap();
    {
        let iface = portal_conn
            .object_server()
            .interface::<_, MockPortal>("/org/freedesktop/portal/desktop")
            .unwrap();
        *iface.get().conn.lock().unwrap() = Some(portal_conn.clone());
    }
    assert_eq!(portal::version(), Some(1));

    let (tx, rx) = mpsc::channel();
    let _hotkey = portal::start("dictate", "Hold to dictate", "CTRL+ALT+space", tx).expect("bind");
    for member in ["Activated", "Deactivated"] {
        portal_conn
            .emit_signal(
                None::<&str>,
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.GlobalShortcuts",
                member,
                &(
                    ObjectPath::try_from("/org/freedesktop/portal/desktop/session/test/hark")
                        .unwrap(),
                    "dictate",
                    1u64,
                    HashMap::<String, Value>::new(),
                ),
            )
            .unwrap();
    }
    let wait = Duration::from_secs(5);
    assert_eq!(rx.recv_timeout(wait).unwrap(), Edge::Down);
    assert_eq!(rx.recv_timeout(wait).unwrap(), Edge::Up);

    let (seen_tx, seen_rx) = mpsc::channel();
    let _watcher = Builder::address(address.as_str())
        .unwrap()
        .name("org.kde.StatusNotifierWatcher")
        .unwrap()
        .serve_at("/StatusNotifierWatcher", MockWatcher(seen_tx))
        .unwrap()
        .build()
        .unwrap();
    let handle = tray::spawn(2, vec![0xFF; 16], |_| {}).expect("tray");
    let item = seen_rx.recv_timeout(wait).expect("item registered");
    assert!(item.contains("StatusNotifierItem"), "{item}");
    handle.shutdown();
}
