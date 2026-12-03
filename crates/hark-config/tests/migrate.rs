//! Ports of the config cases in `tests/test_setup.py`.

use hark_config::{Config, DEFAULT_REPLACE, DEFAULT_WORDS, default_toml, migrate};

const V1: &str = "\
[engine]
name = \"whistle\"   # my pick

[audio]
device = \"JBL\"
";

const SLICE1: &str = "\
[engine]
name = \"moonshine-base\"

[vocabulary]
# Names and jargon to expect.
words = []           # e.g. [\"Dewansh\"]

[vocabulary.replace]
# Heard = meant
\"divange\" = \"D. Tyagi\"

[cleanup]
backend = \"off\"      # off | llama | server
model = \"\"
url = \"\"
";

fn replace_map(cfg: &Config) -> Vec<(String, String)> {
    let mut v = cfg.vocabulary.replace.clone();
    v.sort();
    v
}

#[test]
fn v1_config_gains_missing_sections_and_keeps_settings() {
    let m = migrate(V1).unwrap();
    assert!(m.text.contains("name = \"whistle\"   # my pick"));
    let cfg = Config::parse(&m.text).unwrap();
    assert_eq!(cfg.audio.device, "JBL");
    assert_eq!(cfg.vocabulary.words, DEFAULT_WORDS);
    let mut want: Vec<(String, String)> = DEFAULT_REPLACE
        .iter()
        .map(|(h, m)| (h.to_string(), m.to_string()))
        .collect();
    want.sort();
    assert_eq!(replace_map(&cfg), want);
    assert!(m.changes.contains(&"added [cleanup]".to_owned()));
    assert!(m.changes.contains(&"added [shortcut]".to_owned()));
    assert!(!m.changes.contains(&"added [engine]".to_owned()));
}

#[test]
fn empty_words_filled_and_only_unmapped_replacements_added() {
    let m = migrate(SLICE1).unwrap();
    let cfg = Config::parse(&m.text).unwrap();
    assert_eq!(cfg.vocabulary.words, DEFAULT_WORDS);
    let mut want = vec![
        ("divange".to_owned(), "D. Tyagi".to_owned()),
        ("Devansh".to_owned(), "Dewansh".to_owned()),
        ("Mool Shah".to_owned(), "Moonshine".to_owned()),
    ];
    want.sort();
    assert_eq!(replace_map(&cfg), want);
    assert!(m.text.contains("# e.g. [\"Dewansh\"]") && m.text.contains("# Heard = meant"));
    assert!(
        !m.changes
            .iter()
            .any(|c| c.starts_with("added [vocabulary") || c.starts_with("added [cleanup"))
    );
    assert!(m.text.contains("\"Devansh\" = \"Dewansh\""));
}

#[test]
fn user_words_are_left_alone() {
    let m = migrate(&SLICE1.replace("words = []", "words = [\"Priya\"]")).unwrap();
    assert_eq!(Config::parse(&m.text).unwrap().vocabulary.words, ["Priya"]);
}

#[test]
fn words_key_missing_from_vocabulary_is_inserted() {
    let m = migrate(&SLICE1.replace("words = []           # e.g. [\"Dewansh\"]\n", "")).unwrap();
    assert_eq!(
        Config::parse(&m.text).unwrap().vocabulary.words,
        DEFAULT_WORDS
    );
}

#[test]
fn migrate_is_idempotent() {
    let once = migrate(V1).unwrap();
    let twice = migrate(&once.text).unwrap();
    assert_eq!(twice.text, once.text);
    assert!(twice.changes.is_empty());
}

#[test]
fn fresh_default_config_needs_no_migration() {
    let m = migrate(&default_toml()).unwrap();
    assert!(m.changes.is_empty());
    assert_eq!(m.text, default_toml());
}

#[test]
fn other_user_values_are_never_changed() {
    let src = "[behaviour]\nafter = \"review\"\nundo_seconds = 9\n\n[captions]\nsize = 30\n";
    let cfg = Config::parse(&migrate(src).unwrap().text).unwrap();
    assert_eq!(cfg.behaviour.undo_seconds, 9);
    assert_eq!(cfg.captions.size, 30);
}

#[test]
fn invalid_toml_is_an_error() {
    assert!(migrate("[engine").is_err());
}

#[test]
fn empty_file_gets_every_section() {
    let m = migrate("").unwrap();
    assert_eq!(Config::parse(&m.text).unwrap(), Config::default());
}
