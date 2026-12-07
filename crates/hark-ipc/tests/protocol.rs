use std::io::Cursor;

use hark_core::Segment;
use hark_core::session::{ErrorKind, StateKind};
use hark_ipc::{
    AppEvent, AppPage, CleanupSpec, Error, Frame, MAX_FRAME_LEN, MemoryInfo, Message,
    PROTOCOL_VERSION, PermissionKind, PermissionState, PermissionsInfo, RecordOutcome, Role,
    SettingsPane, Status, TestAction, UpdateInfo, UpdateState, WorkerErrorKind, expect_hello,
    handshake, read_frame, socket, write_audio, write_frame, write_message,
};

fn every_message() -> Vec<Message> {
    let mut seg =
        Segment::new(0.9, 3.2, "um hi devansh", "moonshine-base").with_replaced("um hi Dewansh");
    seg.proc_s = 0.21;
    seg.latency_s = 0.4;
    let mut cleaned = seg.clone();
    cleaned.clean = Some("Hi Dewansh.".into());
    cleaned.clean_rejected = Some("x".into());
    vec![
        Message::hello(Role::Agent),
        Message::StartSession {
            session_id: 42,
            engine: "moonshine-base".into(),
            model_dir: "/models/moonshine".into(),
            language: "de".into(),
            vocabulary_words: vec!["Dewansh".into(), "Wispr Flow".into()],
            replacements: vec![("Divange".into(), "Dewansh".into())],
            cleanup: Some(CleanupSpec {
                model_path: "/models/q.gguf".into(),
                threads: 4,
            }),
            remove_fillers: true,
            threads: 0,
            vad: hark_core::vad::VadConfig {
                threshold_db: 14.0,
                ..Default::default()
            },
        },
        Message::SetIdleExit { secs: 600 },
        Message::StartSession {
            session_id: 1,
            engine: "whistle".into(),
            model_dir: "/m".into(),
            language: "en".into(),
            vocabulary_words: vec![],
            replacements: vec![],
            cleanup: None,
            remove_fillers: false,
            threads: 2,
            vad: Default::default(),
        },
        Message::EndAudio,
        Message::Cancel,
        Message::Shutdown,
        Message::Ready { load_ms: 812 },
        Message::Partial {
            text: "hello wor".into(),
            stable_words: 1,
        },
        Message::Speech { active: true },
        Message::Segment(seg),
        Message::Segment(cleaned),
        Message::Cleaned {
            index: 3,
            clean: Some("Hi.".into()),
            rejected: None,
            clean_ms: 950,
        },
        Message::Cleaned {
            index: 4,
            clean: None,
            rejected: Some("OK.".into()),
            clean_ms: 10,
        },
        Message::SessionDone,
        Message::WorkerError {
            kind: WorkerErrorKind::ModelLoad,
            message: "no such file".into(),
        },
        Message::GetStatus,
        Message::Status(Status {
            state: StateKind::Listening,
            permissions: PermissionsInfo {
                microphone: PermissionState::Granted,
                accessibility: PermissionState::Denied,
            },
            memory: MemoryInfo {
                agent_mb: Some(14),
                worker_mb: None,
                while_talking_mb: Some(480),
            },
            model_ready: true,
            model_download: None,
            paused: false,
            hotkey_ok: true,
        }),
        Message::ReloadConfig,
        Message::RequestPermission {
            kind: PermissionKind::Accessibility,
        },
        Message::OpenSystemSettings {
            pane: SettingsPane::Keyboard,
        },
        Message::TestDictation {
            action: TestAction::Start,
        },
        Message::InsertText {
            text: "again".into(),
        },
        Message::Navigate {
            page: AppPage::Welcome,
        },
        Message::Navigate {
            page: AppPage::About,
        },
        Message::CheckForUpdates,
        Message::DownloadUpdate,
        Message::InstallUpdate,
        Message::CancelUpdate,
        Message::UpdateStatus(UpdateInfo {
            current: "0.3.0".into(),
            state: UpdateState::Available {
                version: "0.4.0".into(),
                notes: "- faster".into(),
                url: "https://github.com/dewanshDT/hark/releases/tag/v0.4.0".into(),
            },
            last_checked_ms: Some(1_700_000_000_000),
        }),
        Message::UpdateStatus(UpdateInfo {
            current: "0.3.0".into(),
            state: UpdateState::Downloading { pct: 42 },
            last_checked_ms: None,
        }),
        Message::RecordShortcut,
        Message::CancelRecordShortcut,
        Message::ShortcutRecorded {
            outcome: RecordOutcome::Recorded {
                key: "right_ctrl".into(),
            },
        },
        Message::ShortcutRecorded {
            outcome: RecordOutcome::TimedOut,
        },
        Message::Subscribe,
        Message::Event(AppEvent::StateChanged {
            state: StateKind::Cleaning,
        }),
        Message::Event(AppEvent::Caption {
            text: "hi there".into(),
            stable_words: 2,
        }),
        Message::Event(AppEvent::Inserted {
            text: "Hi there.".into(),
            app: Some("Notes".into()),
        }),
        Message::Event(AppEvent::Error {
            kind: ErrorKind::MicDenied,
            message: "denied".into(),
        }),
        Message::ConfigChanged,
        Message::HistoryChanged,
    ]
}

#[test]
fn every_message_round_trips() {
    for msg in every_message() {
        let mut buf = Vec::new();
        write_message(&mut buf, &msg).unwrap();
        assert_eq!(buf[0], 0);
        let len = u32::from_le_bytes(buf[1..5].try_into().unwrap()) as usize;
        assert_eq!(len, buf.len() - 5);
        assert_eq!(
            read_frame(&mut Cursor::new(buf)).unwrap(),
            Frame::Control(msg)
        );
    }
}

#[test]
fn json_uses_snake_case_tags() {
    let json = serde_json::to_string(&Message::EndAudio).unwrap();
    assert_eq!(json, r#"{"type":"end_audio"}"#);
    let json = serde_json::to_string(&Message::Event(AppEvent::Inserted {
        text: "x".into(),
        app: None,
    }))
    .unwrap();
    assert_eq!(
        json,
        r#"{"type":"event","event":"inserted","text":"x","app":null}"#
    );
    let json = serde_json::to_string(&Message::OpenSystemSettings {
        pane: SettingsPane::Accessibility,
    })
    .unwrap();
    assert_eq!(
        json,
        r#"{"type":"open_system_settings","pane":"accessibility"}"#
    );
}

#[test]
fn audio_frames_round_trip_bit_exact() {
    let samples = vec![0.0, -0.0, 1.0, -1.0, 0.123_456_79, f32::MIN_POSITIVE, 1e-30];
    let mut buf = Vec::new();
    write_audio(&mut buf, &samples).unwrap();
    assert_eq!(buf[0], 1);
    assert_eq!(buf.len(), 5 + samples.len() * 4);
    let Frame::Audio(back) = read_frame(&mut Cursor::new(buf)).unwrap() else {
        panic!("not audio")
    };
    assert_eq!(
        back.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        samples.iter().map(|s| s.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn mixed_frames_stream_in_order() {
    let mut buf = Vec::new();
    write_message(&mut buf, &Message::Ready { load_ms: 1 }).unwrap();
    write_audio(&mut buf, &[0.5; 480]).unwrap();
    write_frame(&mut buf, &Frame::Audio(vec![])).unwrap();
    write_message(&mut buf, &Message::EndAudio).unwrap();
    let mut r = Cursor::new(buf);
    assert_eq!(
        read_frame(&mut r).unwrap(),
        Frame::Control(Message::Ready { load_ms: 1 })
    );
    assert_eq!(read_frame(&mut r).unwrap(), Frame::Audio(vec![0.5; 480]));
    assert_eq!(read_frame(&mut r).unwrap(), Frame::Audio(vec![]));
    assert_eq!(
        read_frame(&mut r).unwrap(),
        Frame::Control(Message::EndAudio)
    );
    assert!(matches!(read_frame(&mut r), Err(Error::Closed)));
}

#[test]
fn oversized_frames_are_rejected_both_ways() {
    let mut header = vec![1u8];
    header.extend_from_slice(&((MAX_FRAME_LEN + 4) as u32).to_le_bytes());
    assert!(matches!(
        read_frame(&mut Cursor::new(header)),
        Err(Error::FrameTooLarge { .. })
    ));
    let mut sink = Vec::new();
    let too_big = vec![0.0f32; MAX_FRAME_LEN / 4 + 1];
    assert!(matches!(
        write_audio(&mut sink, &too_big),
        Err(Error::FrameTooLarge { .. })
    ));
    assert!(sink.is_empty());
}

#[test]
fn malformed_frames_are_errors() {
    let frame = |kind: u8, payload: &[u8]| {
        let mut v = vec![kind];
        v.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        v.extend_from_slice(payload);
        v
    };
    assert!(matches!(
        read_frame(&mut Cursor::new(frame(9, b""))),
        Err(Error::UnknownKind(9))
    ));
    assert!(matches!(
        read_frame(&mut Cursor::new(frame(1, b"abc"))),
        Err(Error::BadAudioLength(3))
    ));
    assert!(matches!(
        read_frame(&mut Cursor::new(frame(0, b"{nope"))),
        Err(Error::Json(_))
    ));
    assert!(matches!(
        read_frame(&mut Cursor::new(vec![0u8, 5, 0])),
        Err(Error::Closed) | Err(Error::Io(_))
    ));
    let mut truncated = frame(1, &[0; 8]);
    truncated.truncate(9);
    assert!(matches!(
        read_frame(&mut Cursor::new(truncated)),
        Err(Error::Io(_))
    ));
}

#[test]
fn handshake_accepts_matching_versions() {
    let mut theirs = Vec::new();
    write_message(
        &mut theirs,
        &Message::Hello {
            protocol: PROTOCOL_VERSION,
            role: Role::Worker,
            pid: 7,
        },
    )
    .unwrap();
    let mut ours = Vec::new();
    let peer = handshake(&mut Cursor::new(theirs), &mut ours, Role::Agent).unwrap();
    assert_eq!((peer.role, peer.pid), (Role::Worker, 7));
    let Frame::Control(Message::Hello {
        protocol,
        role,
        pid,
    }) = read_frame(&mut Cursor::new(ours)).unwrap()
    else {
        panic!("we did not send Hello")
    };
    assert_eq!(
        (protocol, role, pid),
        (PROTOCOL_VERSION, Role::Agent, std::process::id())
    );
}

#[test]
fn version_mismatch_is_reported() {
    let mut theirs = Vec::new();
    write_message(
        &mut theirs,
        &Message::Hello {
            protocol: PROTOCOL_VERSION + 1,
            role: Role::App,
            pid: 1,
        },
    )
    .unwrap();
    match expect_hello(&mut Cursor::new(theirs)) {
        Err(Error::VersionMismatch { ours, theirs }) => {
            assert_eq!((ours, theirs), (PROTOCOL_VERSION, PROTOCOL_VERSION + 1))
        }
        other => panic!("expected VersionMismatch, got {other:?}"),
    }
}

#[test]
fn first_message_must_be_hello() {
    let mut theirs = Vec::new();
    write_message(&mut theirs, &Message::GetStatus).unwrap();
    assert!(matches!(
        expect_hello(&mut Cursor::new(theirs)),
        Err(Error::ExpectedHello)
    ));
    let mut audio = Vec::new();
    write_audio(&mut audio, &[0.0]).unwrap();
    assert!(matches!(
        expect_hello(&mut Cursor::new(audio)),
        Err(Error::ExpectedHello)
    ));
}

#[test]
fn a_blocked_read_does_not_block_a_write_on_the_same_stream() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("duplex.sock");
    let listener = socket::listen_at(&path).unwrap();
    let server = std::thread::spawn(move || {
        let conn = std::sync::Arc::new(socket::accept(&listener).unwrap());
        let reader = {
            let conn = conn.clone();
            std::thread::spawn(move || read_frame(&mut &*conn).unwrap())
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        write_message(
            &mut &*conn,
            &Message::Partial {
                text: "hi".into(),
                stable_words: 0,
            },
        )
        .unwrap();
        reader.join().unwrap()
    });
    let conn = socket::connect_at(&path).unwrap();
    match read_frame(&mut &conn).unwrap() {
        Frame::Control(Message::Partial { text, .. }) => assert_eq!(text, "hi"),
        _ => panic!("unexpected frame"),
    }
    write_audio(&mut &conn, &[0.5; 16]).unwrap();
    assert!(matches!(server.join().unwrap(), Frame::Audio(_)));
}

#[test]
fn frames_flow_over_a_real_local_socket() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.sock");
    let listener = socket::listen_at(&path).unwrap();
    let server = std::thread::spawn(move || {
        let mut conn = socket::accept(&listener).unwrap();
        let peer = handshake(&mut (&conn), &mut (&conn), Role::Worker).unwrap();
        let Frame::Audio(samples) = read_frame(&mut conn).unwrap() else {
            panic!("not audio")
        };
        write_message(
            &mut conn,
            &Message::Partial {
                text: format!("{} samples", samples.len()),
                stable_words: 0,
            },
        )
        .unwrap();
        peer.role
    });
    let mut conn = socket::connect_at(&path).unwrap();
    let peer = handshake(&mut (&conn), &mut (&conn), Role::Agent).unwrap();
    assert_eq!(peer.role, Role::Worker);
    write_audio(&mut conn, &[0.25; 960]).unwrap();
    assert_eq!(
        read_frame(&mut conn).unwrap(),
        Frame::Control(Message::Partial {
            text: "960 samples".into(),
            stable_words: 0
        })
    );
    assert_eq!(server.join().unwrap(), Role::Agent);
}
