use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use hark_app_client::{
    AgentClient, AppEvent, AppPage, ClientEvent, MemoryInfo, PermissionKind, PermissionState,
    PermissionsInfo, StateKind, Status, TestAction, is_agent_running_at,
};
use hark_ipc::socket::{self, Listener, Stream};
use hark_ipc::{Frame, Message, Role, handshake, read_frame, write_message};

const WAIT: Duration = Duration::from_secs(5);

fn status(state: StateKind, paused: bool) -> Status {
    Status {
        state,
        permissions: PermissionsInfo {
            microphone: PermissionState::Granted,
            input_monitoring: PermissionState::Granted,
            accessibility: PermissionState::Denied,
        },
        memory: MemoryInfo {
            agent_mb: Some(14),
            worker_mb: None,
            while_talking_mb: Some(480),
        },
        model_ready: true,
        model_download: None,
        paused,
        hotkey_ok: true,
    }
}

fn accept(listener: &Listener) -> Arc<Stream> {
    let stream = Arc::new(socket::accept(listener).unwrap());
    let peer = handshake(&mut &*stream, &mut &*stream, Role::Agent).unwrap();
    assert_eq!(peer.role, Role::App);
    stream
}

fn next(stream: &Stream) -> Message {
    match read_frame(&mut &*stream).unwrap() {
        Frame::Control(m) => m,
        Frame::Audio(_) => panic!("audio"),
    }
}

#[test]
fn subscribe_push_command_and_reconnect() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agent.sock");
    assert!(!is_agent_running_at(&path));
    let listener = socket::listen_at(&path).unwrap();
    assert!(is_agent_running_at(&path));
    // drain the probe connection above
    drop(socket::accept(&listener).unwrap());

    let client = AgentClient::connect_at(&path);
    let (tx, rx) = mpsc::channel();
    client.subscribe(move |e| {
        let _ = tx.send(e);
    });

    let conn = accept(&listener);
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), ClientEvent::Connected);
    assert_eq!(next(&conn), Message::Subscribe);

    write_message(
        &mut &*conn,
        &Message::Status(status(StateKind::Idle, false)),
    )
    .unwrap();
    assert_eq!(
        rx.recv_timeout(WAIT).unwrap(),
        ClientEvent::Status(status(StateKind::Idle, false))
    );
    write_message(&mut &*conn, &Message::Status(status(StateKind::Idle, true))).unwrap();
    write_message(
        &mut &*conn,
        &Message::Event(AppEvent::Caption {
            text: "hi".into(),
            stable_words: 1,
        }),
    )
    .unwrap();
    write_message(
        &mut &*conn,
        &Message::Navigate {
            page: AppPage::History,
        },
    )
    .unwrap();
    assert_eq!(
        rx.recv_timeout(WAIT).unwrap(),
        ClientEvent::Status(status(StateKind::Idle, true))
    );
    assert!(matches!(
        rx.recv_timeout(WAIT).unwrap(),
        ClientEvent::Event(AppEvent::Caption { .. })
    ));
    assert_eq!(
        rx.recv_timeout(WAIT).unwrap(),
        ClientEvent::Navigate(AppPage::History)
    );

    let info = hark_ipc::UpdateInfo {
        current: "0.3.0".into(),
        state: hark_ipc::UpdateState::Downloading { pct: 7 },
        last_checked_ms: None,
    };
    write_message(&mut &*conn, &Message::UpdateStatus(info.clone())).unwrap();
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), ClientEvent::Update(info));
    client.check_for_updates().unwrap();
    assert_eq!(next(&conn), Message::CheckForUpdates);
    client.download_update().unwrap();
    assert_eq!(next(&conn), Message::DownloadUpdate);
    client.install_update().unwrap();
    assert_eq!(next(&conn), Message::InstallUpdate);
    client.cancel_update().unwrap();
    assert_eq!(next(&conn), Message::CancelUpdate);

    client
        .request_permission(PermissionKind::Microphone)
        .unwrap();
    assert_eq!(
        next(&conn),
        Message::RequestPermission {
            kind: PermissionKind::Microphone
        }
    );
    client.test_dictation(TestAction::Start).unwrap();
    assert_eq!(
        next(&conn),
        Message::TestDictation {
            action: TestAction::Start
        }
    );
    client.insert_text("again").unwrap();
    assert_eq!(
        next(&conn),
        Message::InsertText {
            text: "again".into()
        }
    );

    // the agent restarts
    drop(conn);
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), ClientEvent::Disconnected);
    thread::sleep(Duration::from_millis(50));
    assert!(client.reload_config().is_err());

    let conn = accept(&listener);
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), ClientEvent::Connected);
    assert_eq!(next(&conn), Message::Subscribe);
    client.reload_config().unwrap();
    assert_eq!(next(&conn), Message::ReloadConfig);
}

#[test]
fn a_protocol_mismatch_is_reported_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agent.sock");
    let listener = socket::listen_at(&path).unwrap();
    let client = AgentClient::connect_at(&path);
    let (tx, rx) = mpsc::channel();
    client.subscribe(move |e| {
        let _ = tx.send(e);
    });
    let theirs = hark_ipc::PROTOCOL_VERSION + 1;
    let old_agent = |stream: &Stream| {
        write_message(
            &mut &*stream,
            &Message::Hello {
                protocol: theirs,
                role: Role::Agent,
                pid: 1,
            },
        )
        .unwrap();
    };

    let first = Arc::new(socket::accept(&listener).unwrap());
    old_agent(&first);
    assert_eq!(
        rx.recv_timeout(WAIT).unwrap(),
        ClientEvent::VersionMismatch {
            app: hark_ipc::PROTOCOL_VERSION,
            agent: theirs
        }
    );
    let second = Arc::new(socket::accept(&listener).unwrap());
    old_agent(&second);
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
    assert!(!client.is_connected());
}
