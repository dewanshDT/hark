use hark_config::{
    CaptionAlign, CaptionCorner, CaptionPosition, CleanupBackend, Config, ConfigError, MemoryLoad,
};
use hark_core::session::{AfterMode, ShortcutMode};

fn invalid_key(text: &str) -> String {
    match Config::parse(text) {
        Err(ConfigError::Invalid { key, .. }) => key,
        other => panic!("expected Invalid, got {other:?}"),
    }
}

#[test]
fn defaults_match_the_brief() {
    let c = Config::default();
    assert_eq!(c.engine.name, "moonshine-base");
    assert_eq!(
        (c.shortcut.key.as_str(), c.shortcut.mode),
        (hark_core::shortcut::DEFAULT_KEY, ShortcutMode::Hold)
    );
    assert_eq!(
        (c.behaviour.after, c.behaviour.undo_seconds),
        (AfterMode::Insert, 5)
    );
    assert_eq!(c.captions.position, CaptionPosition::Bottom);
    assert_eq!(
        (c.captions.corner, c.captions.align),
        (CaptionCorner::Left, CaptionAlign::Center)
    );
    assert_eq!(
        (c.captions.size, c.captions.lines, c.captions.background),
        (20, 2, 0.8)
    );
    assert_eq!(
        (
            c.captions.line_gap,
            c.captions.text_color.as_str(),
            c.captions.background_color.as_str()
        ),
        (0, "#FFFFFF", "#080808")
    );
    assert_eq!(
        (c.memory.load, c.memory.unload_after_s),
        (MemoryLoad::OnTalk, 120)
    );
    assert_eq!((c.history.keep_days, c.history.keep_audio), (30, true));
    assert_eq!(c.cleanup.backend, CleanupBackend::Off);
    assert!(c.cleanup.remove_fillers);
    assert_eq!(
        c.vocabulary.words,
        ["Dewansh", "Storm", "Hark", "Moonshine", "Wispr Flow"]
    );
    assert_eq!(c.vocabulary.replace.len(), 3);
    assert_eq!(c.vad, hark_core::vad::VadConfig::default());
}

#[test]
fn empty_text_is_all_defaults_except_vocabulary() {
    let c = Config::parse("").unwrap();
    assert_eq!(c.engine.name, "moonshine-base");
    assert!(c.vocabulary.words.is_empty());
}

#[test]
fn reads_vocabulary_like_python() {
    let c = Config::parse("[vocabulary]\nwords = [\"Dewansh\", \" \", \"Hark\"]\n[vocabulary.replace]\n\"Divange\" = \"Dewansh\"\n").unwrap();
    assert_eq!(c.vocabulary.words, ["Dewansh", "Hark"]);
    assert_eq!(
        c.vocabulary.replace,
        [("Divange".to_owned(), "Dewansh".to_owned())]
    );
    assert_eq!(c.replacer().apply("hi divange"), "hi Dewansh");
}

#[test]
fn llama_backend_without_model_gets_the_default_model() {
    let c = Config::parse("[cleanup]\nbackend = \"llama\"\n").unwrap();
    assert_eq!(c.cleanup.model, hark_config::DEFAULT_CLEANUP_MODEL);
    assert!(c.session_config().cleanup);
}

#[test]
fn integers_are_accepted_for_vad_floats_and_device() {
    let c = Config::parse("[vad]\nthreshold_db = 12\n[audio]\ndevice = 2\n").unwrap();
    assert_eq!(c.vad.threshold_db, 12.0);
    assert_eq!(c.audio.device, "2");
}

#[test]
fn compact_caption_position_parses() {
    let c = Config::parse("[captions]\nposition = \"compact\"\n").unwrap();
    assert_eq!(c.captions.position, CaptionPosition::Compact);
}

#[test]
fn errors_name_the_key() {
    assert_eq!(
        invalid_key("[shortcut]\nmode = \"press\"\n"),
        "shortcut.mode"
    );
    assert_eq!(invalid_key("[captions]\nsize = 2\n"), "captions.size");
    assert_eq!(
        invalid_key("[captions]\nbackground = 1.5\n"),
        "captions.background"
    );
    assert_eq!(
        invalid_key("[captions]\nline_gap = 17\n"),
        "captions.line_gap"
    );
    assert_eq!(
        invalid_key("[captions]\ntext_color = \"red\"\n"),
        "captions.text_color"
    );
    assert_eq!(
        invalid_key("[captions]\nbackground_color = \"#12345\"\n"),
        "captions.background_color"
    );
    assert_eq!(
        invalid_key("[captions]\nposition = \"middle\"\n"),
        "captions.position"
    );
    assert_eq!(
        invalid_key("[history]\nkeep_days = -5\n"),
        "history.keep_days"
    );
    assert_eq!(invalid_key("[memory]\nload = 3\n"), "memory.load");
    assert_eq!(invalid_key("[engine]\nname = \"\"\n"), "engine.name");
    assert_eq!(
        invalid_key("[vad]\nsilence_ms = \"long\"\n"),
        "vad.silence_ms"
    );
    assert_eq!(
        invalid_key("[cleanup]\nbackend = \"cloud\"\n"),
        "cleanup.backend"
    );
    assert_eq!(invalid_key("engine = 3\n"), "engine");
    assert_eq!(
        invalid_key("[vocabulary]\nwords = \"x\"\n"),
        "vocabulary.words"
    );
}

#[test]
fn keep_days_special_values_are_valid() {
    assert_eq!(
        Config::parse("[history]\nkeep_days = 0\n")
            .unwrap()
            .history
            .keep_days,
        0
    );
    assert_eq!(
        Config::parse("[history]\nkeep_days = -1\n")
            .unwrap()
            .history
            .keep_days,
        -1
    );
}

#[test]
fn parse_error_is_reported() {
    assert!(matches!(
        Config::parse("[engine"),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn load_or_create_writes_the_default_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested/config.toml");
    let c = Config::load_or_create(&path).unwrap();
    assert_eq!(c, Config::default());
    std::fs::write(&path, "[engine]\nname = \"whistle\"\n").unwrap();
    assert_eq!(
        Config::load_or_create(&path).unwrap().engine.name,
        "whistle"
    );
}

#[test]
fn session_config_follows_behaviour() {
    let c = Config::parse(
        "[behaviour]\nafter = \"review\"\nundo_seconds = 8\n[shortcut]\nmode = \"toggle\"\n",
    )
    .unwrap();
    let s = c.session_config();
    assert_eq!(
        (s.after, s.shortcut, s.undo_window.as_secs()),
        (AfterMode::Review, ShortcutMode::Toggle, 8)
    );
}

#[test]
fn app_section_defaults_and_overrides() {
    let c = Config::parse("").unwrap();
    assert_eq!((c.app.open_at_login, c.app.start_sound), (true, false));
    let c = Config::parse("[app]\nopen_at_login = false\nstart_sound = true\nfirst_run_step = 3\n")
        .unwrap();
    assert_eq!((c.app.open_at_login, c.app.start_sound), (false, true));
    assert_eq!(invalid_key("[app]\nstart_sound = 1\n"), "app.start_sound");
}

#[test]
fn updates_section_defaults_and_overrides() {
    assert!(Config::parse("").unwrap().updates.auto_check);
    let c = Config::parse("[updates]\nauto_check = false\n").unwrap();
    assert!(!c.updates.auto_check);
    assert_eq!(
        invalid_key("[updates]\nauto_check = 1\n"),
        "updates.auto_check"
    );
}

#[test]
fn shortcut_key_is_validated() {
    use hark_core::shortcut::Shortcut;
    let c = Config::parse("[shortcut]\nkey = \"ctrl+option+space\"\n").unwrap();
    assert_eq!(c.shortcut.trigger().to_string(), "ctrl+option+space");
    assert_eq!(
        Config::parse("").unwrap().shortcut.trigger(),
        Shortcut::parse(hark_core::shortcut::DEFAULT_KEY).unwrap()
    );
    for bad in ["a", "esc", "banana", ""] {
        assert_eq!(
            invalid_key(&format!("[shortcut]\nkey = \"{bad}\"\n")),
            "shortcut.key"
        );
    }
}

#[test]
fn paste_last_defaults_validates_and_can_be_switched_off() {
    use hark_core::shortcut::Shortcut;
    let c = Config::default();
    assert_eq!(c.shortcut.paste_last, "ctrl+option+v");
    assert!(matches!(
        c.shortcut.paste_trigger(),
        Some(Shortcut::Chord(..))
    ));
    for off in ["off", "OFF", ""] {
        let c = Config::parse(&format!("[shortcut]\npaste_last = \"{off}\"\n")).unwrap();
        assert_eq!(c.shortcut.paste_trigger(), None);
    }
    let c = Config::parse("[shortcut]\npaste_last = \"cmd+shift+v\"\n").unwrap();
    assert_eq!(c.shortcut.paste_last, "cmd+shift+v");
    for bad in ["fn", "right_option", "v", "banana", "esc"] {
        assert_eq!(
            invalid_key(&format!("[shortcut]\npaste_last = \"{bad}\"\n")),
            "shortcut.paste_last",
            "{bad}"
        );
    }
    assert_eq!(
        invalid_key("[shortcut]\nkey = \"ctrl+option+v\"\n"),
        "shortcut.paste_last"
    );
}

#[test]
fn caption_colours_are_normalised_to_upper_case() {
    let c = Config::parse("[captions]\ntext_color = \"#ffd60a\"\nline_gap = 6\n").unwrap();
    assert_eq!(
        (c.captions.text_color.as_str(), c.captions.line_gap),
        ("#FFD60A", 6)
    );
}

#[test]
fn auto_stop_defaults_to_four_seconds_and_is_bounded() {
    assert_eq!(Config::default().shortcut.auto_stop_s, 4);
    assert_eq!(
        Config::parse("[shortcut]\nmode = \"toggle\"\n")
            .unwrap()
            .shortcut
            .auto_stop_s,
        4
    );
    assert_eq!(
        Config::parse("[shortcut]\nauto_stop_s = 0\n")
            .unwrap()
            .shortcut
            .auto_stop_s,
        0
    );
    assert_eq!(
        invalid_key("[shortcut]\nauto_stop_s = 61\n"),
        "shortcut.auto_stop_s"
    );
}
