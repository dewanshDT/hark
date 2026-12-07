use std::path::Path;

use hark_audio::{FileSource, Pace};
use hark_engines::{ENGINE_IDS, Error, Locality, load};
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
fn only_parakeet_supports_hotwords() {
    for id in ENGINE_IDS {
        assert_eq!(
            hark_engines::info(id).unwrap().hotwords,
            *id == "parakeet-tdt"
        );
    }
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
