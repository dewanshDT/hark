use hark_core::Segment;
use hark_store::{Cleaned, DictationId, NewDictation, Query, Store, now_ms};
use time::{Date, Month};

const DAY: i64 = 86_400_000;

fn open() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("history.db")).unwrap();
    (dir, store)
}

fn add(store: &Store, at: i64, app: Option<&str>, raw: &str) -> DictationId {
    let id = store
        .begin_dictation(&NewDictation {
            started_at: at,
            app: app.map(Into::into),
            engine: "moonshine".into(),
        })
        .unwrap();
    store
        .add_segment(id, &Segment::new(0.0, 1.0, raw, "moonshine"))
        .unwrap();
    store.finish_dictation(id, at + 1000, 1.0, true).unwrap();
    id
}

fn search(store: &Store, text: &str) -> Vec<DictationId> {
    let q = Query {
        text: Some(text.into()),
        ..Query::default()
    };
    store.list(&q).unwrap().items.iter().map(|d| d.id).collect()
}

#[test]
fn fts5_is_compiled_in() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE VIRTUAL TABLE t USING fts5(a)")
        .unwrap();
    let opts: Vec<String> = conn
        .prepare("PRAGMA compile_options")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(opts.iter().any(|o| o == "ENABLE_FTS5"), "{opts:?}");
}

#[test]
fn fts_finds_raw_only_and_clean_only_words() {
    let (_d, store) = open();
    let id = store
        .begin_dictation(&NewDictation {
            started_at: 1000,
            app: None,
            engine: "e".into(),
        })
        .unwrap();
    let seg = Segment::new(0.0, 1.0, "um hello devansh", "e").with_replaced("um hello Dewansh");
    store.add_segment(id, &seg).unwrap();
    assert_eq!(search(&store, "devansh"), vec![id]);
    assert!(search(&store, "polished").is_empty());

    store
        .set_cleaned(
            id,
            0,
            Cleaned::Accepted("Hello Dewansh, polished.".into()),
            40,
        )
        .unwrap();
    assert_eq!(search(&store, "polished"), vec![id]);
    assert_eq!(search(&store, "devansh"), vec![id], "raw stays searchable");
    assert_eq!(search(&store, "dew"), vec![id], "last word is a prefix");
    assert_eq!(search(&store, "hello polis"), vec![id]);
    assert!(search(&store, "\"; DROP").is_empty());

    let d = store.get(id).unwrap().unwrap();
    assert_eq!(d.segments[0].segment.raw, "um hello devansh");
    assert_eq!(d.segments[0].clean_ms, Some(40));
    assert_eq!(d.text(), "Hello Dewansh, polished.");
}

#[test]
fn rejected_cleanup_is_kept_but_not_the_best_text() {
    let (_d, store) = open();
    let id = add(&store, 1000, None, "hello world");
    store
        .set_cleaned(id, 0, Cleaned::Rejected("invented".into()), 5)
        .unwrap();
    let d = store.get(id).unwrap().unwrap();
    assert_eq!(
        d.segments[0].segment.clean_rejected.as_deref(),
        Some("invented")
    );
    assert_eq!(d.text(), "hello world");
    assert!(search(&store, "invented").is_empty());
}

#[test]
fn pagination_over_1000_rows_is_stable_and_disjoint() {
    let (_d, store) = open();
    let mut expected = Vec::new();
    for i in 0..1000 {
        // many shared timestamps to exercise the id tiebreak
        expected.push(add(
            &store,
            1_000_000 + (i / 7) * 1000,
            None,
            &format!("row {i}"),
        ));
    }
    expected.sort_by_key(|id| id.0);
    expected.reverse();
    let mut seen = Vec::new();
    let mut q = Query {
        limit: 64,
        ..Query::default()
    };
    loop {
        let page = store.list(&q).unwrap();
        seen.extend(page.items.iter().map(|d| d.id));
        match page.next {
            Some(c) => q.before_cursor = Some(c),
            None => break,
        }
    }
    assert_eq!(seen.len(), 1000);
    assert_eq!(seen, expected);
    assert_eq!(store.count(&Query::default()).unwrap(), 1000);
}

#[test]
fn filters_and_day_groups() {
    let (_d, store) = open();
    let base = 20_000 * DAY;
    add(&store, base + 3_600_000, Some("Slack"), "a");
    add(&store, base + 7_200_000, Some("Mail"), "b");
    add(&store, base + DAY - 1000, Some("Slack"), "c");
    add(&store, base + DAY + 1000, Some("Slack"), "d");
    let slack = Query {
        app: Some("Slack".into()),
        ..Query::default()
    };
    assert_eq!(store.count(&slack).unwrap(), 3);
    let ranged = Query {
        from: Some(base),
        to: Some(base + DAY),
        ..Query::default()
    };
    assert_eq!(store.count(&ranged).unwrap(), 3);

    let utc = store.day_groups(&Query::default(), 0).unwrap();
    assert_eq!(utc.iter().map(|g| g.count).collect::<Vec<_>>(), vec![1, 3]);
    // +2h pushes the 23:59:59 row into the next local day
    let plus2 = store.day_groups(&Query::default(), 7200).unwrap();
    assert_eq!(
        plus2.iter().map(|g| g.count).collect::<Vec<_>>(),
        vec![2, 2]
    );
    assert_eq!(
        plus2[1].date,
        Date::from_calendar_date(2024, Month::October, 4).unwrap()
    );
}

#[test]
fn delete_day_respects_local_offset() {
    let (_d, store) = open();
    let base = 20_000 * DAY; // 2024-10-04 00:00 UTC
    add(&store, base + 3_600_000, None, "early");
    add(&store, base + DAY - 1000, None, "late");
    add(&store, base + DAY + 1000, None, "next");
    let day4 = Date::from_calendar_date(2024, Month::October, 4).unwrap();
    let day5 = Date::from_calendar_date(2024, Month::October, 5).unwrap();
    // at +2h the local Oct 5 runs 22:00Z..22:00Z, taking "late" and "next"
    assert_eq!(store.delete_day(day5, 7200).unwrap(), 2);
    assert_eq!(store.delete_day(day5, 7200).unwrap(), 0);
    assert_eq!(store.delete_day(day4, 0).unwrap(), 1);
    assert_eq!(store.count(&Query::default()).unwrap(), 0);
}

#[test]
fn audio_is_written_and_deleted_with_the_row() {
    let (dir, store) = open();
    let id = add(&store, 20_000 * DAY, None, "hi");
    let path = store.save_audio(id, &[0.0, 0.5, -0.5, 2.0]).unwrap();
    assert!(
        path.ends_with("audio/2024/10/1.wav") || path.to_string_lossy().contains("audio/2024/10/")
    );
    assert!(path.starts_with(dir.path()));
    let mut r = hound::WavReader::open(&path).unwrap();
    assert_eq!(r.spec().sample_rate, 16_000);
    assert_eq!(r.spec().bits_per_sample, 16);
    let v: Vec<i16> = r.samples::<i16>().map(Result::unwrap).collect();
    assert_eq!(v, vec![0, 16383, -16383, 32767]);
    assert_eq!(
        store.get(id).unwrap().unwrap().audio_path.as_deref(),
        Some(path.as_path())
    );
    assert!(store.delete(id).unwrap());
    assert!(!path.exists());
    assert!(store.get(id).unwrap().is_none());
}

#[test]
fn missing_audio_file_is_tolerated() {
    let (_d, store) = open();
    let id = add(&store, 1000, None, "hi");
    let path = store.save_audio(id, &[0.1; 10]).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(store.delete(id).unwrap());
}

#[test]
fn retention_boundary_deletes_rows_and_files() {
    let (_d, store) = open();
    let now = 100 * DAY;
    let old = add(&store, now - 30 * DAY - 1, None, "old");
    let edge = add(&store, now - 30 * DAY, None, "edge");
    let fresh = add(&store, now - DAY, None, "fresh");
    let old_wav = store.save_audio(old, &[0.1; 8]).unwrap();
    let edge_wav = store.save_audio(edge, &[0.1; 8]).unwrap();

    assert_eq!(store.apply_retention(-1, now).unwrap(), 0);
    assert_eq!(store.apply_retention(30, now).unwrap(), 1);
    assert!(!old_wav.exists() && edge_wav.exists());
    assert!(store.get(old).unwrap().is_none());
    assert!(store.get(edge).unwrap().is_some() && store.get(fresh).unwrap().is_some());
}

#[test]
fn retention_zero_keeps_nothing_finished() {
    let (_d, store) = open();
    let a = add(&store, 1000, None, "a");
    let wav = store.save_audio(a, &[0.1; 8]).unwrap();
    let live = store
        .begin_dictation(&NewDictation {
            started_at: now_ms(),
            app: None,
            engine: "e".into(),
        })
        .unwrap();
    assert_eq!(store.apply_retention(0, now_ms()).unwrap(), 1);
    assert!(!wav.exists());
    assert!(store.get(live).unwrap().is_some());
}

#[test]
fn clear_all_removes_rows_segments_search_and_audio() {
    let (_d, store) = open();
    let a = add(&store, 1000, None, "needle one");
    add(&store, 2000, None, "needle two");
    let wav = store.save_audio(a, &[0.1; 8]).unwrap();
    assert_eq!(store.clear_all().unwrap(), 2);
    assert!(!wav.exists());
    assert_eq!(store.count(&Query::default()).unwrap(), 0);
    assert!(search(&store, "needle").is_empty());
}

#[test]
fn read_only_handle_reads_while_writer_writes() {
    let (dir, store) = open();
    let path = dir.path().join("history.db");
    add(&store, 1000, None, "first");
    let ro = Store::open_read_only(&path).unwrap();
    assert_eq!(ro.count(&Query::default()).unwrap(), 1);
    add(&store, 2000, None, "second");
    assert_eq!(ro.count(&Query::default()).unwrap(), 2);
    assert_eq!(
        ro.list(&Query {
            text: Some("second".into()),
            ..Query::default()
        })
        .unwrap()
        .items
        .len(),
        1
    );
    assert!(
        ro.begin_dictation(&NewDictation {
            started_at: 0,
            app: None,
            engine: "e".into()
        })
        .is_err()
    );
}

fn python_session(root: &std::path::Path, id: &str, with_audio: bool) {
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("meta.json"),
        r#"{"id":"x","started":1700000000.5,"ended":1700000010.0,"engine":"whistle","audio_s":9.5}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("transcript.jsonl"),
        concat!(
            r#"{"start":0.0,"end":2.5,"text":"um hello Dewansh","raw":"um hello devansh","clean":"Hello Dewansh.","clean_s":0.25,"proc_s":0.1,"latency_s":0.3,"engine":"whistle"}"#, "\n",
            r#"{"start":3.0,"end":4.0,"text":"second one","clean_rejected":"nope","proc_s":0.2,"latency_s":0.4,"engine":"whistle"}"#, "\n",
        ),
    )
    .unwrap();
    if with_audio {
        std::fs::write(dir.join("audio.wav"), b"RIFFfake").unwrap();
    }
}

#[test]
fn imports_python_sessions_idempotently() {
    let (_d, store) = open();
    let src = tempfile::tempdir().unwrap();
    python_session(src.path(), "20231114-221320", true);
    python_session(src.path(), "20231114-221400", false);
    std::fs::create_dir(src.path().join("junk")).unwrap();

    let r = store.import_python_sessions(src.path()).unwrap();
    assert_eq!((r.imported, r.skipped, r.failed.len()), (2, 0, 0));
    let r = store.import_python_sessions(src.path()).unwrap();
    assert_eq!((r.imported, r.skipped), (0, 2));
    assert_eq!(store.count(&Query::default()).unwrap(), 2);

    let all = store.list(&Query::default()).unwrap().items;
    let d = all
        .iter()
        .find(|d| d.source_id.as_deref() == Some("20231114-221320"))
        .unwrap();
    assert_eq!(d.started_at, 1_700_000_000_500);
    assert_eq!(d.ended_at, Some(1_700_000_010_000));
    assert_eq!(d.duration_s, 9.5);
    assert_eq!(d.segments.len(), 2);
    let s0 = &d.segments[0];
    assert_eq!(
        (s0.segment.raw.as_str(), s0.segment.text.as_str()),
        ("um hello devansh", "um hello Dewansh")
    );
    assert_eq!(s0.segment.clean.as_deref(), Some("Hello Dewansh."));
    assert_eq!(s0.clean_ms, Some(250));
    let s1 = &d.segments[1];
    assert_eq!(s1.segment.raw, "second one");
    assert_eq!(s1.segment.clean_rejected.as_deref(), Some("nope"));
    let copy = d.audio_path.as_ref().unwrap();
    assert_eq!(std::fs::read(copy).unwrap(), b"RIFFfake");
    assert!(src.path().join("20231114-221320/audio.wav").exists());
    assert_eq!(search(&store, "devansh").len(), 2);
    assert_eq!(search(&store, "nope").len(), 0);
}

#[test]
fn bad_session_is_reported_not_fatal() {
    let (_d, store) = open();
    let src = tempfile::tempdir().unwrap();
    python_session(src.path(), "good", false);
    let bad = src.path().join("bad");
    std::fs::create_dir(&bad).unwrap();
    std::fs::write(bad.join("meta.json"), "{not json").unwrap();
    let r = store.import_python_sessions(src.path()).unwrap();
    assert_eq!((r.imported, r.failed.len()), (1, 1));
    assert_eq!(r.failed[0].0, "bad");
}
