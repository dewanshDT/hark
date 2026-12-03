//! Transcript segments.

use serde::{Deserialize, Serialize};

/// One transcribed chunk of speech.
///
/// The raw engine text is never overwritten: every layer after the engine adds a field.
/// `text` is the raw text after vocabulary replacements; `clean` is the accepted LLM rewrite
/// and `clean_rejected` the rewrite the guard threw away.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    /// Seconds since the session started (capture time) where the speech begins.
    pub start: f64,
    /// Seconds since the session started where the speech ends.
    pub end: f64,
    /// Exactly what the engine returned.
    pub raw: String,
    /// `raw` after vocabulary replacements.
    pub text: String,
    /// Accepted cleanup rewrite, if cleanup ran and passed the guard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clean: Option<String>,
    /// Cleanup rewrite that failed the guard (kept for diagnostics).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clean_rejected: Option<String>,
    /// Engine processing time in seconds.
    pub proc_s: f64,
    /// Seconds from the end of the speech chunk to the text being ready.
    pub latency_s: f64,
    /// Name of the engine that produced `raw`.
    pub engine: String,
}

impl Segment {
    /// A fresh segment from engine output; `text` starts equal to `raw`.
    pub fn new(start: f64, end: f64, raw: impl Into<String>, engine: impl Into<String>) -> Self {
        let raw = raw.into();
        Self {
            start,
            end,
            text: raw.clone(),
            raw,
            clean: None,
            clean_rejected: None,
            proc_s: 0.0,
            latency_s: 0.0,
            engine: engine.into(),
        }
    }

    /// Records the vocabulary-replaced text without touching `raw`.
    pub fn with_replaced(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// The text to show or insert: the accepted rewrite, else the replaced text.
    pub fn best(&self) -> &str {
        self.clean.as_deref().unwrap_or(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_add_fields_without_overwriting() {
        let mut s = Segment::new(0.0, 1.0, "um hi devansh", "moonshine-base")
            .with_replaced("um hi Dewansh");
        assert_eq!(s.raw, "um hi devansh");
        assert_eq!(s.best(), "um hi Dewansh");
        s.clean = Some("Hi Dewansh.".into());
        assert_eq!(s.best(), "Hi Dewansh.");
        assert_eq!(s.raw, "um hi devansh");
    }

    #[test]
    fn json_round_trip_omits_empty_layers() {
        let s = Segment::new(0.5, 2.0, "hello", "whistle");
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("clean"));
        assert_eq!(serde_json::from_str::<Segment>(&json).unwrap(), s);
    }
}
