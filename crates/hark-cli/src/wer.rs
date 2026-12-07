//! Text normalisation and word error counting, ported from the Python `hark.bench`.

/// Spellings that are the same word, so they do not count as errors.
fn same(word: &str) -> &str {
    match word {
        "mr" => "mister",
        "mrs" => "missus",
        "dr" => "doctor",
        "st" => "saint",
        "ok" => "okay",
        other => other,
    }
}

/// `is(e|ed|es|ing)` at the end of a word longer than five characters becomes `iz...`
/// (en-GB to en-US), mirroring the Python regex.
fn americanise(word: &str) -> String {
    if word.len() <= 5 {
        return word.to_owned();
    }
    let hit = (0..word.len().saturating_sub(2)).find(|&i| {
        word[i..].starts_with("is") && matches!(&word[i + 2..], "e" | "ed" | "es" | "ing")
    });
    match hit {
        Some(i) => format!("{}iz{}", &word[..i], &word[i + 2..]),
        None => word.to_owned(),
    }
}

/// Lowercases, turns hyphens into spaces, keeps `[a-z0-9']` and unifies spelling variants.
pub fn normalize(text: &str) -> Vec<String> {
    let cleaned: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' | '\'' => c,
            _ => ' ',
        })
        .collect();
    cleaned
        .split_whitespace()
        .map(|w| americanise(same(w)))
        .collect()
}

/// Word-level Levenshtein distance between a reference and a hypothesis.
pub fn word_errors(reference: &[String], hypothesis: &[String]) -> usize {
    let mut prev: Vec<usize> = (0..=hypothesis.len()).collect();
    for (i, r) in reference.iter().enumerate() {
        let mut cur = vec![i + 1; hypothesis.len() + 1];
        for (j, h) in hypothesis.iter().enumerate() {
            cur[j + 1] = (prev[j + 1] + 1)
                .min(cur[j] + 1)
                .min(prev[j] + usize::from(r != h));
        }
        prev = cur;
    }
    prev[hypothesis.len()]
}

/// Languages scored per character because their text has no word spaces.
pub fn is_char_language(lang: &str) -> bool {
    matches!(lang, "zh" | "ja" | "ko" | "yue" | "th")
}

/// Unicode-aware normalisation for non-English text: lowercase, punctuation removed, then
/// words (or single characters for `by_char`).
pub fn normalize_lang(text: &str, by_char: bool) -> Vec<String> {
    let cleaned: String = text
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_punctuation() || "।、。，！？；：“”‘’…«»—–¿¡「」".contains(c)
            {
                ' '
            } else {
                c
            }
        })
        .collect();
    if by_char {
        cleaned
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(String::from)
            .collect()
    } else {
        cleaned.split_whitespace().map(str::to_owned).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        normalize(s)
    }

    #[test]
    fn titles_and_case() {
        assert_eq!(words("Mr. Quilter"), words("MISTER QUILTER"));
        assert_eq!(
            words("Dr Smith, St. Paul, Mrs Jones, OK"),
            [
                "doctor", "smith", "saint", "paul", "missus", "jones", "okay"
            ]
        );
    }

    #[test]
    fn british_spelling() {
        assert_eq!(words("organised"), ["organized"]);
        assert_eq!(
            words("realise realises realising"),
            ["realize", "realizes", "realizing"]
        );
        assert_eq!(words("rise"), ["rise"]);
        assert_eq!(words("praise"), ["praize"]);
        assert_eq!(words("promised"), ["promized"]);
    }

    #[test]
    fn punctuation_and_hyphens() {
        assert_eq!(
            words("well-known, \"it's\" 3.5!"),
            ["well", "known", "it's", "3", "5"]
        );
        assert_eq!(words("  \n"), Vec::<String>::new());
    }

    #[test]
    fn counts_edits() {
        let r = words("the cat sat on the mat");
        assert_eq!(word_errors(&r, &words("the cat sat on the mat")), 0);
        assert_eq!(word_errors(&r, &words("the bat sat on mat")), 2);
        assert_eq!(word_errors(&r, &[]), 6);
        assert_eq!(word_errors(&[], &r), 6);
    }

    #[test]
    fn normalizes_other_languages() {
        assert_eq!(
            normalize_lang("¿Qué tal, Señor?", false),
            ["qué", "tal", "señor"]
        );
        assert_eq!(
            normalize_lang("你好，世界。", true),
            ["你", "好", "世", "界"]
        );
        assert!(is_char_language("ja") && !is_char_language("es"));
    }
}
