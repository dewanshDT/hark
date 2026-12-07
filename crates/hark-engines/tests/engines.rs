use std::path::Path;

use hark_audio::{FileSource, Pace};
use hark_engines::{
    ENGINE_IDS, Error, Locality, MEMORY_MARGIN_MB, check_memory, load, load_with_language,
};
use hark_models::{CancelToken, ModelStore};

#[test]
fn unknown_engine_is_rejected() {
    assert!(matches!(
        load("nope", Path::new("."), 1, &[]),
        Err(Error::UnknownEngine(_))
    ));
}

#[test]
fn missing_model_files_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    for id in ENGINE_IDS {
        assert!(matches!(
            load(id, dir.path(), 1, &[]),
            Err(Error::MissingFile(_))
        ));
    }
}

#[test]
fn engine_ids_exist_in_the_model_manifest() {
    let store = ModelStore::new("unused");
    for id in ENGINE_IDS {
        assert!(store.status(id).is_ok(), "{id} not in manifest");
    }
}

#[test]
fn hotwords_follow_the_manifest_vocabulary_cap() {
    let manifest = hark_models::Manifest::embedded();
    for id in ENGINE_IDS {
        let caps = manifest.get(id).unwrap().caps().unwrap();
        assert_eq!(hark_engines::info(id).unwrap().hotwords, caps.vocabulary);
    }
}

#[test]
fn unsupported_language_is_refused_before_loading() {
    let dir = tempfile::tempdir().unwrap();
    for (id, lang) in [
        ("parakeet-tdt", "de"),
        ("moonshine-v2-base", "fr"),
        ("canary-180m-flash", "auto"),
        ("cohere-transcribe", "auto"),
        ("canary-180m-flash", "pl"),
    ] {
        let err = load_with_language(id, dir.path(), 1, &[], Some(lang)).err();
        assert!(
            matches!(err, Some(Error::UnsupportedLanguage { .. })),
            "{id} {lang}: {err:?}"
        );
    }
    for (id, lang) in [
        ("whisper-small", "auto"),
        ("sensevoice-small", "auto"),
        ("parakeet-tdt-v3", "auto"),
        ("whisper-turbo", "hi"),
        ("canary-180m-flash", "de"),
    ] {
        let err = load_with_language(id, dir.path(), 1, &[], Some(lang)).err();
        assert!(
            matches!(err, Some(Error::MissingFile(_))),
            "{id} {lang}: {err:?}"
        );
    }
}

#[test]
fn memory_check_keeps_a_margin() {
    assert!(check_memory("parakeet-tdt", 1500 + MEMORY_MARGIN_MB).is_ok());
    assert!(matches!(
        check_memory("parakeet-tdt", 1500 + MEMORY_MARGIN_MB - 1),
        Err(Error::NotEnoughMemory { .. })
    ));
    assert!(check_memory("cohere-transcribe", 1000).is_err());
}

#[test]
fn memory_probe_reports_something() {
    assert!(hark_engines::memory::total_mb() >= hark_engines::memory::available_mb());
    assert!(hark_engines::memory::total_mb() > 0);
}

fn jfk() -> Vec<f32> {
    let wav = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/jfk.wav");
    FileSource::open(wav, Pace::Fast)
        .unwrap()
        .samples()
        .to_vec()
}

fn transcribe_jfk(id: &str) -> String {
    let store = ModelStore::open_default();
    let dir = store
        .download(id, |_| {}, &CancelToken::new())
        .expect("download model");
    let mut engine = load(id, &dir, 4, &[]).unwrap();
    assert_eq!(engine.id(), id);
    assert_eq!(engine.locality(), Locality::OnDevice);
    engine.transcribe(&jfk()).unwrap().to_lowercase()
}

macro_rules! jfk_test {
    ($name:ident, $id:literal) => {
        #[test]
        #[ignore = "needs the model (downloads if missing) and testdata/jfk.wav"]
        fn $name() {
            let text = transcribe_jfk($id);
            for phrase in [
                "fellow americans",
                "ask not what your country can do for you",
            ] {
                assert!(text.contains(phrase), "{text}");
            }
        }
    };
}

jfk_test!(jfk_moonshine_tiny, "moonshine-tiny");
jfk_test!(jfk_moonshine_base, "moonshine-base");
jfk_test!(jfk_whisper_tiny, "whisper-tiny");
jfk_test!(jfk_whisper_base, "whisper-base");
jfk_test!(jfk_parakeet_tdt, "parakeet-tdt");
jfk_test!(jfk_parakeet_tdt_v3, "parakeet-tdt-v3");
jfk_test!(jfk_moonshine_v2_tiny, "moonshine-v2-tiny");
jfk_test!(jfk_moonshine_v2_base, "moonshine-v2-base");
jfk_test!(jfk_whisper_small, "whisper-small");
jfk_test!(jfk_whisper_turbo, "whisper-turbo");
jfk_test!(jfk_sensevoice_small, "sensevoice-small");
jfk_test!(jfk_canary_180m_flash, "canary-180m-flash");
jfk_test!(jfk_cohere_transcribe, "cohere-transcribe");

#[test]
#[ignore = "needs the parakeet model and testdata/jfk.wav"]
fn parakeet_hotwords_bias_decoding() {
    let store = ModelStore::open_default();
    let dir = store
        .download("parakeet-tdt", |_| {}, &CancelToken::new())
        .expect("download model");
    let words = vec!["fellow citizens".to_owned()];
    let mut engine = load("parakeet-tdt", &dir, 4, &words).unwrap();
    assert!(engine.supports_hotwords());
    let text = engine.transcribe(&jfk()).unwrap().to_lowercase();
    assert!(text.contains("fellow citizens"), "{text}");
}

#[test]
#[ignore = "needs the moonshine-v2-tiny model and testdata/jfk.wav"]
fn audio_longer_than_the_segment_cap_is_transcribed_in_pieces() {
    let store = ModelStore::open_default();
    let dir = store
        .download("moonshine-v2-tiny", |_| {}, &CancelToken::new())
        .expect("download model");
    let mut engine = load("moonshine-v2-tiny", &dir, 4, &[]).unwrap();
    let one = jfk();
    let long: Vec<f32> = (0..4).flat_map(|_| one.iter().copied()).collect();
    assert!(long.len() > 30 * 16_000);
    let text = engine.transcribe(&long).unwrap().to_lowercase();
    assert!(text.matches("fellow americans").count() >= 3, "{text}");
}
