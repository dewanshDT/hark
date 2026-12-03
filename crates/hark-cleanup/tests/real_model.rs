//! Needs the Qwen3-4B GGUF installed in the model store (`HARK_MODELS_DIR`); run with
//! `cargo test -p hark-cleanup --release -- --ignored`.

use hark_cleanup::{CleanOutcome, Cleaner, LlamaBackend};
use hark_models::ModelStore;

#[test]
#[ignore = "needs the Qwen3-4B model and is slow"]
fn qwen3_cleans_two_samples() {
    let path = ModelStore::open_default()
        .path("qwen3-4b-instruct")
        .unwrap();
    let backend = LlamaBackend::load(&path, 0).unwrap();
    let mut cleaner = Cleaner::new(backend, vec!["Dewansh".into(), "Hark".into()]);

    let fixed = cleaner
        .clean("let's meet on tuesday no wait wednesday at three")
        .unwrap();
    assert_eq!(
        fixed.outcome,
        CleanOutcome::Accepted("Let's meet on Wednesday at three.".into())
    );

    let clean = "The train leaves at seven fifteen from platform two.";
    let kept = cleaner.clean(clean).unwrap();
    assert_eq!(kept.outcome, CleanOutcome::Accepted(clean.into()));
}
