//! Vocabulary replacements: heard → meant, applied to every engine's output.

use std::collections::HashMap;

/// Case-insensitive whole-word/phrase replacer. The longest phrase wins, and special
/// characters in phrases are literal.
#[derive(Debug, Clone, Default)]
pub struct Replacer {
    rules: Vec<(Vec<char>, String)>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn fold(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

impl Replacer {
    /// Builds a replacer from `(heard, meant)` pairs. Blank phrases are ignored; when two
    /// phrases differ only by case the later one wins.
    pub fn new<K, V>(pairs: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: AsRef<str>,
        V: Into<String>,
    {
        let mut map: HashMap<String, String> = HashMap::new();
        for (heard, meant) in pairs {
            let heard = heard.as_ref();
            if heard.trim().is_empty() {
                continue;
            }
            map.insert(heard.to_lowercase(), meant.into());
        }
        let mut rules: Vec<(Vec<char>, String)> = map
            .into_iter()
            .map(|(k, v)| (k.chars().map(fold).collect(), v))
            .collect();
        rules.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        Self { rules }
    }

    /// Returns `text` with every whole-word match replaced.
    pub fn apply(&self, text: &str) -> String {
        if self.rules.is_empty() {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        let folded: Vec<char> = chars.iter().map(|&c| fold(c)).collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            let boundary = i == 0 || !is_word(chars[i - 1]);
            let hit = boundary
                .then(|| {
                    self.rules.iter().find(|(key, _)| {
                        let end = i + key.len();
                        end <= chars.len()
                            && folded[i..end] == key[..]
                            && chars.get(end).is_none_or(|&c| !is_word(c))
                    })
                })
                .flatten();
            match hit {
                Some((key, meant)) => {
                    out.push_str(meant);
                    i += key.len();
                }
                None => {
                    out.push(chars[i]);
                    i += 1;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(pairs: &[(&str, &str)]) -> Replacer {
        Replacer::new(pairs.iter().copied())
    }

    #[test]
    fn whole_word_case_insensitive() {
        let r = r(&[("Divange", "Dewansh")]);
        assert_eq!(
            r.apply("hello guys my name is divange."),
            "hello guys my name is Dewansh."
        );
        assert_eq!(r.apply("Divanged is not a word"), "Divanged is not a word");
    }

    #[test]
    fn longest_phrase_wins() {
        let r = r(&[("one sign", "Moonshine"), ("one", "1")]);
        assert_eq!(
            r.apply("re earning One sign base model and one more"),
            "re earning Moonshine base model and 1 more"
        );
    }

    #[test]
    fn falls_back_to_shorter_phrase_when_longer_is_not_whole_word() {
        let r = r(&[("one sign", "Moonshine"), ("one", "1")]);
        assert_eq!(r.apply("one signal"), "1 signal");
    }

    #[test]
    fn regex_characters_are_literal() {
        let r = r(&[("c++", "C plus plus"), ("a.b", "ab")]);
        assert_eq!(
            r.apply("I write c++ daily, axb stays"),
            "I write C plus plus daily, axb stays"
        );
    }

    #[test]
    fn empty_is_identity() {
        let none: [(&str, &str); 0] = [];
        assert_eq!(Replacer::new(none).apply("anything"), "anything");
    }

    #[test]
    fn blank_phrases_are_ignored() {
        assert_eq!(r(&[(" ", "x")]).apply("a b"), "a b");
    }
}
