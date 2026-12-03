//! Word error rate scoring, matching the reference `hark/bench.py`.

use std::sync::LazyLock;

use regex::Regex;

static NON_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^a-z0-9' ]+").expect("valid regex"));
static ISE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"is(e|ed|es|ing)$").expect("valid regex"));

const SAME: [(&str, &str); 5] = [
    ("mr", "mister"),
    ("mrs", "missus"),
    ("dr", "doctor"),
    ("st", "saint"),
    ("ok", "okay"),
];

/// Lower-cases, strips punctuation and folds spelling variants so equal words compare equal.
pub fn normalize(text: &str) -> Vec<String> {
    let lowered = text.to_lowercase().replace('-', " ");
    NON_WORD
        .replace_all(&lowered, " ")
        .split_whitespace()
        .map(|w| {
            let w = SAME.iter().find(|(k, _)| *k == w).map_or(w, |(_, v)| v);
            if w.chars().count() > 5 {
                ISE.replace(w, "iz$1").into_owned()
            } else {
                w.to_owned()
            }
        })
        .collect()
}

/// Word-level Levenshtein distance between `reference` and `hypothesis`.
pub fn word_errors(reference: &[String], hypothesis: &[String]) -> usize {
    let mut prev: Vec<usize> = (0..=hypothesis.len()).collect();
    for (i, r) in reference.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, h) in hypothesis.iter().enumerate() {
            let sub = prev[j] + usize::from(r != h);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[hypothesis.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_like_the_reference() {
        assert_eq!(
            normalize("Mr. Smith's well-known organise, ok?"),
            ["mister", "smith's", "well", "known", "organize", "okay"]
        );
        assert_eq!(normalize("realised"), ["realized"]);
    }

    #[test]
    fn counts_edits() {
        let a = normalize("the quick brown fox");
        assert_eq!(word_errors(&a, &normalize("the brown fox jumps")), 2);
        assert_eq!(word_errors(&a, &a), 0);
        assert_eq!(word_errors(&[], &a), 4);
    }
}
