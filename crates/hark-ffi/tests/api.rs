use std::sync::Mutex;

use hark_ffi::api::config::{FfiReplacement, config_get, config_set};
use hark_ffi::api::history::*;
use hark_ffi::api::models::{models_languages, models_list, models_measure, models_recommend};
use hark_ffi::api::setup::{FfiPaths, init_paths};
use hark_store::{NewDictation, Store};

static SERIAL: Mutex<()> = Mutex::new(());

fn setup(dir: &std::path::Path) {
    init_paths(FfiPaths {
        config_path: Some(dir.join("config.toml").display().to_string()),
        data_dir: Some(dir.join("data").display().to_string()),
        models_dir: Some(dir.join("models").display().to_string()),
        hark_rs: None,
    });
}

#[test]
fn auto_check_updates_round_trips() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let mut s = config_get().unwrap();
    assert!(s.auto_check_updates);
    s.auto_check_updates = false;
    config_set(s).unwrap();
    assert!(!config_get().unwrap().auto_check_updates);
    let text = std::fs::read_to_string(dir.path().join("config.toml")).unwrap();
    assert!(text.contains("auto_check = false"));
}

fn no_filter() -> FfiHistoryFilter {
    FfiHistoryFilter {
        text: None,
        app: None,
        from_ms: None,
        to_ms: None,
    }
}

#[test]
fn config_edits_are_surgical() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    std::fs::write(
        dir.path().join("config.toml"),
        "# mine\n[captions]\nsize = 20 # big\n[vocabulary.replace]\n\"a\" = \"b\"\n",
    )
    .unwrap();
    let mut s = config_get().unwrap();
    assert_eq!(s.caption_size, 20);
    assert_eq!(s.replacements.len(), 1);
    s.caption_size = 30;
    s.caption_line_gap = 6;
    s.caption_text_color = "#FFD60A".into();
    s.caption_background_color = "#0A1F44".into();
    s.start_sound = true;
    s.cleanup_enabled = true;
    s.remove_fillers = false;
    s.cleanup_model_id = "gemma3-1b".into();
    s.replacements = vec![FfiReplacement {
        heard: "x".into(),
        meant: "y".into(),
    }];
    config_set(s).unwrap();
    let text = std::fs::read_to_string(dir.path().join("config.toml")).unwrap();
    assert!(text.starts_with("# mine\n"));
    assert!(text.contains("size = 30 # big"));
    let back = config_get().unwrap();
    assert!(back.start_sound && back.cleanup_enabled && !back.remove_fillers);
    assert_eq!(back.cleanup_model_id, "gemma3-1b");
    assert_eq!(back.replacements[0].heard, "x");
    assert_eq!(back.caption_size, 30);
    assert_eq!(back.caption_line_gap, 6);
    assert_eq!(
        (
            back.caption_text_color.as_str(),
            back.caption_background_color.as_str()
        ),
        ("#FFD60A", "#0A1F44")
    );
}

#[test]
fn history_pages_counts_and_deletes() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let store = Store::open(dir.path().join("data/history.db")).unwrap();
    for i in 0..5 {
        let id = store
            .begin_dictation(&NewDictation {
                started_at: 86_400_000 * (i / 2 + 10) + i,
                app: Some(if i % 2 == 0 { "Mail" } else { "Notes" }.into()),
                engine: "moonshine-base".into(),
            })
            .unwrap();
        store
            .add_segment(
                id,
                &hark_core::Segment::new(0.0, 1.0, format!("hello {i}"), "moonshine-base"),
            )
            .unwrap();
    }
    drop(store);
    let page = history_page(no_filter(), None, 2).unwrap();
    assert_eq!(page.entries.len(), 2);
    assert!(page.next.is_some());
    let page2 = history_page(no_filter(), page.next, 10).unwrap();
    assert_eq!(page2.entries.len(), 3);
    assert!(page2.next.is_none());
    assert_eq!(history_count(no_filter()).unwrap(), 5);
    assert_eq!(history_apps().unwrap(), vec!["Mail", "Notes"]);
    let groups = history_day_groups(no_filter(), 0).unwrap();
    assert_eq!(groups.iter().map(|g| g.count).sum::<i64>(), 5);
    let g = &groups[0];
    assert_eq!(
        history_clear_day(g.year, g.month, g.day, 0).unwrap(),
        g.count
    );
    assert!(history_delete(page2.entries[0].id).unwrap());
    assert_eq!(history_clear_all().unwrap(), 5 - g.count - 1);
}

#[test]
fn every_speech_model_has_a_card() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let speech = models_list("speech".into()).unwrap();
    let manifest = hark_models::Manifest::embedded();
    let here = hark_models::Platform::current();
    let want = manifest
        .models
        .iter()
        .filter(|m| m.kind == hark_models::Kind::Stt && m.supports_platform(here))
        .count();
    assert_eq!(speech.len(), want);
    assert!(speech.iter().all(|m| !m.tier.is_empty()));
}

#[test]
fn languages_and_recommendations() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let langs = models_languages().unwrap();
    assert!(langs.contains(&"en".to_string()));
    assert!(langs.contains(&"auto".to_string()));
    assert!(langs.contains(&"*".to_string()));
    let en = models_recommend("en".into()).unwrap();
    assert!(!en.ids.is_empty());
    assert!(!en.experimental);
    let hi = models_recommend("hi".into()).unwrap();
    assert!(hi.experimental);
    assert_eq!(models_recommend("EN-us".into()).unwrap().ids, en.ids);
}

#[test]
fn models_list_and_measure() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let speech = models_list("speech".into()).unwrap();
    assert!(speech.len() >= 10);
    assert!(speech.iter().all(|m| m.status == "not_downloaded"));
    assert_eq!(speech[0].accuracy, Some(92.9));
    assert_eq!(speech[0].languages, ["en"]);
    assert!(!speech[0].license.is_empty());
    assert!(models_measure("moonshine-base".into()).is_err());

    let dest = dir.path().join("models/moonshine-base");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join(".complete"), b"").unwrap();
    let script = dir.path().join("fake-rs");
    std::fs::write(
        &script,
        "#!/bin/sh\nwhile [ \"$1\" != --json ]; do shift; done\necho '[{\"rtf\": 0.04}]' > \"$2\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        init_paths(FfiPaths {
            config_path: Some(dir.path().join("config.toml").display().to_string()),
            data_dir: Some(dir.path().join("data").display().to_string()),
            models_dir: Some(dir.path().join("models").display().to_string()),
            hark_rs: Some(script.display().to_string()),
        });
        let m = models_measure("moonshine-base".into()).unwrap();
        assert_eq!(m.speed.map(|s| s.round()), Some(25.0));
        assert_eq!(m.status, "ready");
        assert_eq!(
            models_list("speech".into()).unwrap()[0]
                .speed
                .map(|s| s.round()),
            Some(25.0)
        );
    }
}
