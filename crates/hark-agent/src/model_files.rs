//! Model files on disk and the user-started speech model download.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::thread;

use hark_models::{CancelToken, ModelStore, Status};

use crate::ports::{Download, Input, Models};

/// [`Models`] over the shared model cache.
pub struct ModelFiles {
    store: ModelStore,
    tx: Sender<Input>,
}

impl ModelFiles {
    /// A store at the default cache root; download progress goes to `tx`.
    pub fn new(tx: Sender<Input>) -> Self {
        Self {
            store: ModelStore::open_default(),
            tx,
        }
    }
}

/// Maps `[cleanup] model` (a GGUF path, a Hugging Face path or a manifest id) to a manifest id.
fn cleanup_id(model: &str) -> String {
    let m = model.to_lowercase();
    if m.contains("qwen3-4b") {
        "qwen3-4b-instruct".into()
    } else if m.contains("gemma-3-1b") || m.contains("gemma3-1b") {
        "gemma3-1b-it".into()
    } else {
        model.to_owned()
    }
}

impl Models for ModelFiles {
    fn speech_dir(&self, engine: &str) -> Option<PathBuf> {
        self.store.path(engine).ok()
    }

    fn cleanup_model(&self, model: &str) -> Option<PathBuf> {
        let direct = PathBuf::from(model);
        if direct.is_file() {
            return Some(direct);
        }
        self.store.path(&cleanup_id(model)).ok()
    }

    fn downloading(&self, engine: &str) -> Option<u8> {
        if !self.store.is_downloading(engine) {
            return None;
        }
        let total = self
            .store
            .models()
            .iter()
            .find(|m| m.id == engine)
            .map_or(1, |m| m.total_size().max(1));
        let bytes = match self.store.status(engine) {
            Ok(Status::Partial { bytes }) => bytes,
            _ => 0,
        };
        Some((bytes * 100 / total).min(99) as u8)
    }

    fn start_download(&mut self, engine: &str) {
        if self.store.is_downloading(engine) {
            return;
        }
        let id = engine.to_owned();
        let root = self.store.root().to_owned();
        let tx = self.tx.clone();
        let spawned = thread::Builder::new()
            .name("hark-model-download".into())
            .spawn(move || {
                let store = ModelStore::new(root);
                let mut last = 101u8;
                let result = store.download(
                    &id,
                    |p| {
                        let pct = (p.downloaded * 100 / p.total.max(1)).min(100) as u8;
                        if pct != last {
                            last = pct;
                            let _ = tx.send(Input::Download(Download::Progress(pct)));
                        }
                    },
                    &CancelToken::new(),
                );
                let done = match result {
                    Ok(_) => Download::Done,
                    Err(e) => Download::Failed(e.to_string()),
                };
                let _ = tx.send(Input::Download(done));
            });
        if let Err(e) = spawned {
            tracing::warn!("cannot start the download thread: {e}");
            let _ = self
                .tx
                .send(Input::Download(Download::Failed(e.to_string())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_names_map_to_manifest_ids() {
        assert_eq!(
            cleanup_id("unsloth/Qwen3-4B-Instruct-2507-GGUF/Qwen3-4B-Instruct-2507-Q4_K_M.gguf"),
            "qwen3-4b-instruct"
        );
        assert_eq!(
            cleanup_id("unsloth/gemma-3-1b-it-GGUF/gemma-3-1b-it-Q4_K_M.gguf"),
            "gemma3-1b-it"
        );
        assert_eq!(cleanup_id("gemma3-1b-it"), "gemma3-1b-it");
    }
}
