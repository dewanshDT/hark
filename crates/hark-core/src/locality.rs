/// Where audio or text is processed. Shown to the user, so a remote provider is never silent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Locality {
    /// Entirely on this machine.
    OnDevice,
    /// Sent to a third-party service. Reserved for future cloud providers; nothing in v1
    /// returns it.
    Remote {
        /// Provider name.
        provider: String,
    },
}
