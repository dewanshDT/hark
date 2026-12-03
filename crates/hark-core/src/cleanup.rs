//! Live cleanup: prompt construction and output guards for the local LLM that tidies each
//! segment (punctuation, filler words, spoken self-corrections, known names).
//!
//! Ported from the Python reference (`hark/cleanup.py`); running the model is not this crate's job.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

/// System prompt for the cleanup model.
pub const SYSTEM: &str = r#"You clean up raw speech-to-text output from dictation. Rewrite the CURRENT segment with:
- correct punctuation and capitalization
- filler words removed (um, uh, er, like, you know, I mean) when they carry no meaning
- spoken self-corrections applied: keep only the corrected version ("Tuesday, no, Wednesday" -> "Wednesday")
- repeated words removed ("the the" -> "the")
- a misheard word fixed ONLY when it matches a vocabulary term or is plainly not a real word in context
  (e.g. "cooper net is" -> "Kubernetes" when Kubernetes is in the vocabulary)
Leave names and unusual words you don't recognize exactly as they are. Never swap a real word for a different word
just because it seems to fit better. Do NOT rephrase, summarize, answer, explain or add anything. Keep the speaker's
words and order.
If the segment is already clean, return it unchanged.
Reply with the cleaned segment only, nothing else."#;

/// Few-shot examples as `(vocabulary line, raw, clean)`. Small models follow examples far
/// better than rules.
pub const EXAMPLES: [(&str, &str, &str); 4] = [
    (
        "Vocabulary: Priya, Kubernetes",
        "uh so priyah said the cooper net is cluster is down again",
        "So Priya said the Kubernetes cluster is down again.",
    ),
    (
        "",
        "i'll call you at um six no actually seven tonight",
        "I'll call you at seven tonight.",
    ),
    (
        "",
        "like i was saying we we need more time for testing you know",
        "As I was saying, we need more time for testing.",
    ),
    (
        "",
        "The package arrived this morning and everything was intact.",
        "The package arrived this morning and everything was intact.",
    ),
];

/// Cleaned length / raw length below this keeps the raw text.
pub const MIN_RATIO: f64 = 0.5;
/// Cleaned length / raw length above this keeps the raw text.
pub const MAX_RATIO: f64 = 1.5;
/// Segments with at least this many words are checked for dropped clauses.
pub const LONG_WORDS: usize = 12;
/// A long segment must keep this share of its non-filler words.
pub const LONG_MIN_WORDS: f64 = 0.7;

/// Words a rewrite may drop without counting as lost content.
pub const FILLER: [&str; 22] = [
    "um",
    "umm",
    "uh",
    "uhh",
    "er",
    "erm",
    "ah",
    "hmm",
    "like",
    "so",
    "basically",
    "actually",
    "mean",
    "know",
    "you",
    "no",
    "wait",
    "sorry",
    "okay",
    "ok",
    "well",
    "right",
];

/// One chat message in the OpenAI-style role/content shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    /// `system`, `user` or `assistant`.
    pub role: String,
    /// Message text.
    pub content: String,
}

impl ChatMessage {
    fn new(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.to_owned(),
            content: content.into(),
        }
    }
}

/// Builds the chat for one segment: system prompt, few-shot examples, then the request with
/// vocabulary and up to a couple of previous (context-only) segments.
pub fn build_messages(text: &str, context: &[String], words: &[String]) -> Vec<ChatMessage> {
    let mut msgs = vec![ChatMessage::new("system", SYSTEM)];
    for (vocab, raw, clean) in EXAMPLES {
        let prefix = if vocab.is_empty() {
            String::new()
        } else {
            format!("{vocab}\n\n")
        };
        msgs.push(ChatMessage::new(
            "user",
            format!("{prefix}CURRENT segment:\n{raw}"),
        ));
        msgs.push(ChatMessage::new("assistant", clean));
    }
    let mut parts = Vec::new();
    if !words.is_empty() {
        parts.push(format!("Vocabulary: {}", words.join(", ")));
    }
    if !context.is_empty() {
        parts.push(format!(
            "Previous segments (context only, do not repeat):\n{}",
            context.join("\n")
        ));
    }
    parts.push(format!("CURRENT segment:\n{text}"));
    msgs.push(ChatMessage::new("user", parts.join("\n\n")));
    msgs
}

/// Hybrid Qwen3 models think before answering unless told not to; thinking costs seconds per
/// segment. Appends `/no_think` to the last message for those (not for "instruct" variants).
pub fn for_model(mut messages: Vec<ChatMessage>, model: &str) -> Vec<ChatMessage> {
    let m = model.to_lowercase();
    if m.contains("qwen3") && !m.contains("instruct") {
        if let Some(last) = messages.last_mut() {
            last.content.push_str(" /no_think");
        }
    }
    messages
}

static THINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<think>.*?</think>").expect("valid regex"));
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w']+").expect("valid regex"));

/// Strips `<think>` blocks, label prefixes and wrapping quotes the model may add.
pub fn tidy_reply(reply: &str) -> String {
    let mut reply = THINK.replace_all(reply, "").trim().to_owned();
    for prefix in ["Cleaned segment:", "CURRENT segment:", "Cleaned:"] {
        let starts = reply
            .get(..prefix.len())
            .is_some_and(|h| h.eq_ignore_ascii_case(prefix));
        if starts {
            reply = reply[prefix.len()..].trim().to_owned();
        }
    }
    let chars: Vec<char> = reply.chars().collect();
    if chars.len() >= 2 && chars[0] == '"' && chars[chars.len() - 1] == '"' {
        reply = reply[1..reply.len() - 1].trim().to_owned();
    }
    reply
}

/// Rejects rewrites that grew or shrank too much: the model summarised, answered, dropped a
/// clause or rambled.
pub fn accept(raw: &str, clean: &str) -> bool {
    if clean.is_empty() {
        return false;
    }
    let ratio = clean.chars().count() as f64 / raw.chars().count().max(1) as f64;
    if !(MIN_RATIO..=MAX_RATIO).contains(&ratio) {
        return false;
    }
    let lowered = raw.to_lowercase();
    let words: Vec<&str> = WORD.find_iter(&lowered).map(|m| m.as_str()).collect();
    let content = words
        .iter()
        .enumerate()
        .filter(|&(i, w)| !FILLER.contains(w) && (i == 0 || *w != words[i - 1]))
        .count();
    words.len() < LONG_WORDS
        || clean.split_whitespace().count() as f64 >= LONG_MIN_WORDS * content as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_strips_think_and_labels() {
        assert_eq!(
            tidy_reply("<think>\nhmm\n</think>\n\nHello, world."),
            "Hello, world."
        );
        assert_eq!(tidy_reply("Cleaned segment: \"Hi there.\""), "Hi there.");
        assert_eq!(tidy_reply("\"é\""), "é");
    }

    #[test]
    fn guard_rejects_summaries_and_rambles() {
        let raw = "so um I think we should uh ship it on Tuesday no Wednesday";
        assert!(accept(raw, "I think we should ship it on Wednesday."));
        assert!(!accept(raw, "Ship Wednesday."));
        let ramble = format!(
            "{raw} Sure! Here is the cleaned text with explanations of every change I made."
        );
        assert!(!accept(raw, &ramble));
        assert!(!accept(raw, ""));
        let long = "And Mr. John Collier gives his sitter a cheerful slap on the back. Before he says like a shampooer and a bath.";
        assert!(!accept(
            long,
            "And Mr. John Collier gives his sitter a cheerful slap on the back."
        ));
        assert!(accept(
            "let's meet on tuesday no wait wednesday at three",
            "Let's meet on Wednesday at three."
        ));
    }

    #[test]
    fn messages_carry_vocabulary_and_context() {
        let msgs = build_messages("hi devansh", &["Earlier line.".into()], &["Dewansh".into()]);
        let user = &msgs.last().unwrap().content;
        assert!(
            user.contains("Vocabulary: Dewansh")
                && user.contains("Earlier line.")
                && user.ends_with("hi devansh")
        );
    }

    #[test]
    fn messages_have_system_and_four_examples() {
        let msgs = build_messages("x", &[], &[]);
        assert_eq!(msgs.len(), 1 + 2 * EXAMPLES.len() + 1);
        assert_eq!(msgs[0].role, "system");
        assert_eq!(
            msgs[1].content,
            "Vocabulary: Priya, Kubernetes\n\nCURRENT segment:\nuh so priyah said the cooper net is cluster is down again"
        );
        assert_eq!(msgs.last().unwrap().content, "CURRENT segment:\nx");
    }

    #[test]
    fn no_think_only_for_hybrid_qwen3() {
        let base = build_messages("x", &[], &[]);
        assert!(
            for_model(base.clone(), "qwen3:4b")
                .last()
                .unwrap()
                .content
                .ends_with(" /no_think")
        );
        assert!(
            !for_model(base.clone(), "Qwen3-4B-Instruct-2507")
                .last()
                .unwrap()
                .content
                .contains("no_think")
        );
        assert!(
            !for_model(base, "gemma-3-1b")
                .last()
                .unwrap()
                .content
                .contains("no_think")
        );
    }
}
