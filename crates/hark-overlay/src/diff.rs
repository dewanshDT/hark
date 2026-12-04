//! Word diff between the engine's raw text and the cleaned text, for "Show original".

/// One word of the raw text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The word as spoken.
    pub text: String,
    /// Clean-up removed or replaced it.
    pub removed: bool,
}

fn key(word: &str) -> String {
    let k: String = word
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'')
        .flat_map(char::to_lowercase)
        .collect();
    if k.is_empty() { word.to_string() } else { k }
}

/// How many separate edits clean-up made: each run of raw words that were removed or replaced
/// counts once, and so does each run of cleaned words with no raw counterpart.
pub fn fix_count(raw: &str, cleaned: &str) -> usize {
    let a: Vec<String> = raw.split_whitespace().map(key).collect();
    let b: Vec<String> = cleaned.split_whitespace().map(key).collect();
    let (n, m) = (a.len(), b.len());
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut edits = 0;
    let mut in_edit = false;
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            in_edit = false;
            i += 1;
            j += 1;
            continue;
        }
        if !in_edit {
            edits += 1;
            in_edit = true;
        }
        if j >= m || (i < n && table[i + 1][j] >= table[i][j + 1]) {
            i += 1;
        } else {
            j += 1;
        }
    }
    edits
}

/// The raw words, each marked removed when it has no counterpart in the cleaned text.
/// Matching is a longest common subsequence over lower-cased words without punctuation.
pub fn original_tokens(raw: &str, cleaned: &str) -> Vec<Token> {
    let a: Vec<&str> = raw.split_whitespace().collect();
    let b: Vec<String> = cleaned.split_whitespace().map(key).collect();
    let ak: Vec<String> = a.iter().map(|w| key(w)).collect();

    let (n, m) = (a.len(), b.len());
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if ak[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }

    let mut out = Vec::with_capacity(n);
    let (mut i, mut j) = (0, 0);
    let mut push = |i: usize, removed: bool| {
        out.push(Token {
            text: a[i].to_string(),
            removed,
        });
    };
    while i < n && j < m {
        if ak[i] == b[j] {
            push(i, false);
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            push(i, true);
            i += 1;
        } else {
            j += 1;
        }
    }
    while i < n {
        push(i, true);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn removed(raw: &str, cleaned: &str) -> Vec<String> {
        original_tokens(raw, cleaned)
            .into_iter()
            .filter(|t| t.removed)
            .map(|t| t.text)
            .collect()
    }

    #[test]
    fn counts_runs_of_edits() {
        assert_eq!(fix_count("a b c", "a b c"), 0);
        assert_eq!(fix_count("hello world", "Hello, world!"), 0);
        assert_eq!(
            fix_count("um so I think we should uh go", "So I think we should go."),
            2
        );
        assert_eq!(fix_count("meet at five pm", "Meet at 5 PM"), 1);
        assert_eq!(fix_count("a um uh b", "a b"), 1);
    }

    #[test]
    fn strikes_fillers() {
        assert_eq!(
            removed("um so I think we should uh go", "So I think we should go."),
            vec!["um", "uh"]
        );
    }

    #[test]
    fn ignores_case_and_punctuation() {
        assert!(removed("hello world", "Hello, world!").is_empty());
    }

    #[test]
    fn replaced_words_are_struck() {
        assert_eq!(removed("meet at five pm", "Meet at 5 PM"), vec!["five"]);
    }

    #[test]
    fn keeps_every_raw_word_in_order() {
        let t = original_tokens("a b c d", "d");
        let words: Vec<&str> = t.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(words, ["a", "b", "c", "d"]);
        assert_eq!(t.iter().filter(|t| t.removed).count(), 3);
    }

    #[test]
    fn empty_cleaned_strikes_everything() {
        assert_eq!(removed("a b", ""), vec!["a", "b"]);
    }
}
