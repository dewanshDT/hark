use std::path::PathBuf;

/// Everything that can go wrong reading, validating or editing the config.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The text is not valid TOML.
    #[error("config is not valid TOML: {0}")]
    Parse(String),
    /// A key has a wrong type or an out-of-range value. `key` is the dotted path, e.g. `captions.size`.
    #[error("invalid config value `{key}`: {message}")]
    Invalid {
        /// Dotted key path.
        key: String,
        /// What is wrong with it.
        message: String,
    },
    /// Reading or writing the file failed.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file involved.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// No home directory to derive the default paths from.
    #[error("cannot determine the user's home directory")]
    NoHome,
}

impl ConfigError {
    pub(crate) fn invalid(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Invalid {
            key: key.into(),
            message: message.into(),
        }
    }
}
