use std::collections::VecDeque;
use std::time::Instant;

use hark_core::cleanup::{accept, build_messages, for_model, tidy_reply};

use crate::backend::{CleanupBackend, Result};

const CONTEXT_SEGMENTS: usize = 2;

/// The verdict on one cleaned segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanOutcome {
    /// The model's text passed the guards; use it.
    Accepted(String),
    /// The model's text failed the guards (possibly empty); keep the raw text.
    Rejected(String),
}

/// A cleaned segment and how long the model took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    /// Accepted or rejected model output.
    pub outcome: CleanOutcome,
    /// Wall time of the model call in milliseconds.
    pub elapsed_ms: u64,
}

/// Cleans segments one at a time, feeding the previous two cleaned segments back as context.
pub struct Cleaner<B> {
    backend: B,
    words: Vec<String>,
    context: VecDeque<String>,
}

impl<B: CleanupBackend> Cleaner<B> {
    /// A cleaner for `backend` that nudges the model towards the vocabulary `words`.
    pub fn new(backend: B, words: Vec<String>) -> Self {
        Self {
            backend,
            words,
            context: VecDeque::with_capacity(CONTEXT_SEGMENTS),
        }
    }

    /// Cleans `raw`. On a backend error the caller keeps the raw text.
    ///
    /// The context gains the cleaned text when it was accepted and the raw text otherwise,
    /// including on error.
    pub fn clean(&mut self, raw: &str) -> Result<Cleaned> {
        let context: Vec<String> = self.context.iter().cloned().collect();
        let messages = for_model(
            build_messages(raw, &context, &self.words),
            self.backend.model_id(),
        );
        let start = Instant::now();
        let reply = self.backend.chat(&messages);
        let elapsed_ms = start.elapsed().as_millis() as u64;
        let clean = match reply {
            Ok(reply) => tidy_reply(&reply),
            Err(e) => {
                self.remember(raw.to_owned());
                return Err(e);
            }
        };
        let outcome = if accept(raw, &clean) {
            self.remember(clean.clone());
            CleanOutcome::Accepted(clean)
        } else {
            self.remember(raw.to_owned());
            CleanOutcome::Rejected(clean)
        };
        Ok(Cleaned {
            outcome,
            elapsed_ms,
        })
    }

    /// Forgets the previous segments; call at the start of each session.
    pub fn reset_context(&mut self) {
        self.context.clear();
    }

    /// Replaces the vocabulary and forgets the previous segments, for reusing the backend in a
    /// new session.
    pub fn set_words(&mut self, words: Vec<String>) {
        self.words = words;
        self.context.clear();
    }

    /// The wrapped backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    fn remember(&mut self, text: String) {
        if self.context.len() == CONTEXT_SEGMENTS {
            self.context.pop_front();
        }
        self.context.push_back(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{Error, Locality};
    use hark_core::cleanup::ChatMessage;

    struct Fake {
        replies: VecDeque<Result<String>>,
        seen: Vec<Vec<ChatMessage>>,
        id: &'static str,
    }

    impl Fake {
        fn new(replies: Vec<Result<String>>) -> Self {
            Self {
                replies: replies.into(),
                seen: Vec::new(),
                id: "fake",
            }
        }
    }

    impl CleanupBackend for Fake {
        fn chat(&mut self, messages: &[ChatMessage]) -> Result<String> {
            self.seen.push(messages.to_vec());
            self.replies.pop_front().expect("scripted reply")
        }
        fn locality(&self) -> Locality {
            Locality::OnDevice
        }
        fn model_id(&self) -> &str {
            self.id
        }
    }

    fn last_user(fake: &Fake, call: usize) -> &str {
        &fake.seen[call].last().unwrap().content
    }

    fn ok(s: &str) -> Result<String> {
        Ok(s.to_owned())
    }

    #[test]
    fn accepts_and_keeps_two_segments_of_context() {
        let fake = Fake::new(vec![ok("One."), ok("Two."), ok("Three."), ok("Four.")]);
        let mut c = Cleaner::new(fake, vec!["Hark".into()]);
        for raw in ["one", "two", "three", "four"] {
            let got = c.clean(raw).unwrap();
            assert!(matches!(got.outcome, CleanOutcome::Accepted(_)));
        }
        let fake = c.backend();
        assert!(!last_user(fake, 0).contains("Previous segments"));
        assert!(last_user(fake, 0).starts_with("Vocabulary: Hark"));
        assert!(
            last_user(fake, 1)
                .contains("Previous segments (context only, do not repeat):\nOne.\n\nCURRENT")
        );
        assert!(last_user(fake, 3).contains("Two.\nThree.\n\nCURRENT segment:\nfour"));
        assert!(!last_user(fake, 3).contains("One."));
    }

    #[test]
    fn reset_clears_context() {
        let fake = Fake::new(vec![ok("One."), ok("Two.")]);
        let mut c = Cleaner::new(fake, vec![]);
        c.clean("one").unwrap();
        c.reset_context();
        c.clean("two").unwrap();
        assert!(!last_user(c.backend(), 1).contains("One."));
    }

    #[test]
    fn rejected_reply_keeps_raw_in_context() {
        let fake = Fake::new(vec![
            ok("Sure! Here is a long answer nobody asked for."),
            ok("Next."),
        ]);
        let mut c = Cleaner::new(fake, vec![]);
        let got = c.clean("hello world").unwrap();
        assert_eq!(
            got.outcome,
            CleanOutcome::Rejected("Sure! Here is a long answer nobody asked for.".into())
        );
        c.clean("again").unwrap();
        assert!(last_user(c.backend(), 1).contains("hello world\n\nCURRENT"));
    }

    #[test]
    fn empty_reply_is_rejected() {
        let mut c = Cleaner::new(Fake::new(vec![ok("  ")]), vec![]);
        assert_eq!(
            c.clean("hello").unwrap().outcome,
            CleanOutcome::Rejected(String::new())
        );
    }

    #[test]
    fn backend_error_propagates_and_context_takes_raw() {
        let fake = Fake::new(vec![Err(Error::Chat("boom".into())), ok("Fine.")]);
        let mut c = Cleaner::new(fake, vec![]);
        assert!(c.clean("first one").is_err());
        c.clean("second").unwrap();
        assert!(last_user(c.backend(), 1).contains("first one\n\nCURRENT"));
    }

    #[test]
    fn tidies_reply_before_guarding() {
        let mut c = Cleaner::new(Fake::new(vec![ok("\"Hello there.\"")]), vec![]);
        assert_eq!(
            c.clean("hello there").unwrap().outcome,
            CleanOutcome::Accepted("Hello there.".into())
        );
    }

    #[test]
    fn qwen3_hybrid_gets_no_think() {
        let mut fake = Fake::new(vec![ok("Hi.")]);
        fake.id = "Qwen3-4B-Q4_K_M";
        let mut c = Cleaner::new(fake, vec![]);
        c.clean("hi").unwrap();
        assert!(last_user(c.backend(), 0).ends_with(" /no_think"));
    }
}
