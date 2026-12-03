use hark_core::cleanup::ChatMessage;

/// Errors from a cleanup backend.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The model could not be loaded.
    #[error("loading cleanup model: {0}")]
    Load(String),
    /// A chat completion failed.
    #[error("cleanup chat: {0}")]
    Chat(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Where the transcript text is processed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Locality {
    /// Entirely on this machine.
    OnDevice,
    /// Sent to a third-party service. Reserved for future cloud providers; no backend here
    /// returns it.
    Remote {
        /// Provider name.
        provider: String,
    },
}

/// A chat model that answers one cleanup request.
pub trait CleanupBackend {
    /// Completes the chat and returns the assistant's reply.
    fn chat(&mut self, messages: &[ChatMessage]) -> Result<String>;

    /// Where the text is processed.
    fn locality(&self) -> Locality;

    /// Identifier used to pick model-specific prompt tweaks (see
    /// [`hark_core::cleanup::for_model`]).
    fn model_id(&self) -> &str;
}
