use std::fs;
use std::path::{Path, PathBuf};

use sherpa_onnx::OfflineRecognizerConfig;

use crate::{Error, Result};

/// Bonus score per hotword token added during beam search.
const SCORE: f32 = 2.0;

/// Switches `config` to hotword-biased beam search; returns the temporary hotwords file.
///
/// sherpa-onnx encodes hotwords with a SentencePiece vocabulary. The Parakeet bundle ships
/// only `tokens.txt`, whose ids follow BPE merge order, so a `bpe.vocab` with scores `-id`
/// is derived from it once and cached in the model directory.
pub(crate) fn configure(
    config: &mut OfflineRecognizerConfig,
    dir: &Path,
    hotwords: &[String],
) -> Result<PathBuf> {
    let vocab = ensure_bpe_vocab(dir)?;
    let path = std::env::temp_dir().join(format!("hark-hotwords-{}.txt", std::process::id()));
    let lines: Vec<String> = hotwords
        .iter()
        .map(|w| w.trim().to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    fs::write(&path, lines.join("\n")).map_err(|e| Error::Input(e.to_string()))?;

    config.decoding_method = Some("modified_beam_search".into());
    config.hotwords_file = Some(path.to_string_lossy().into_owned());
    config.hotwords_score = SCORE;
    config.model_config.modeling_unit = Some("bpe".into());
    config.model_config.bpe_vocab = Some(vocab.to_string_lossy().into_owned());
    Ok(path)
}

fn ensure_bpe_vocab(dir: &Path) -> Result<PathBuf> {
    let out = dir.join("bpe.vocab");
    if out.is_file() {
        return Ok(out);
    }
    let tokens =
        fs::read_to_string(dir.join("tokens.txt")).map_err(|e| Error::Input(e.to_string()))?;
    let vocab: String = tokens
        .lines()
        .filter_map(|l| l.rsplit_once(' '))
        .filter(|(tok, _)| *tok != "<blk>")
        .map(|(tok, id)| format!("{tok}\t-{id}\n"))
        .collect();
    fs::write(&out, vocab).map_err(|e| Error::Input(e.to_string()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_bpe_vocab_from_tokens() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("tokens.txt"),
            "<unk> 0\n▁t 1\n▁th 2\n<blk> 3\n",
        )
        .unwrap();
        let vocab = ensure_bpe_vocab(dir.path()).unwrap();
        assert_eq!(
            fs::read_to_string(vocab).unwrap(),
            "<unk>\t-0\n▁t\t-1\n▁th\t-2\n"
        );
    }
}
