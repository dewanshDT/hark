use serde::Deserialize;

use crate::caps::Caps;
use crate::{Error, Result};

const EMBEDDED: &str = include_str!("../models.toml");

/// What a model is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Speech-to-text.
    Stt,
    /// Voice activity detection.
    Vad,
    /// Text clean-up language model.
    Llm,
}

/// How a downloaded file is unpacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Archive {
    /// bzip2-compressed tar; the single top-level directory is stripped.
    #[serde(rename = "tar.bz2")]
    TarBz2,
}

/// One downloadable file of a model.
#[derive(Debug, Clone, Deserialize)]
pub struct FileSpec {
    /// Source URL.
    pub url: String,
    /// Lowercase hex SHA-256 of the downloaded bytes.
    pub sha256: String,
    /// Size in bytes.
    pub size: u64,
    /// Archive format, if the file must be extracted into the model directory.
    #[serde(default)]
    pub archive: Option<Archive>,
    /// Destination file name for plain files; defaults to the URL's last segment.
    #[serde(default)]
    pub name: Option<String>,
}

impl FileSpec {
    /// File name a plain (non-archive) file is stored under.
    pub fn file_name(&self) -> &str {
        self.name
            .as_deref()
            .unwrap_or_else(|| self.url.rsplit('/').next().unwrap_or("model"))
    }
}

/// A model entry.
#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    /// Stable identifier, also the cache directory name.
    pub id: String,
    /// Purpose.
    pub kind: Kind,
    /// Human-readable name.
    pub name: String,
    /// Capabilities; present for every speech-to-text model.
    #[serde(default)]
    pub caps: Option<Caps>,
    /// Files making up the model.
    pub files: Vec<FileSpec>,
}

impl Model {
    /// Total download size in bytes.
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

/// The set of known models.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    /// All entries.
    #[serde(rename = "model")]
    pub models: Vec<Model>,
}

impl Manifest {
    /// Parses and validates a manifest.
    pub fn parse(text: &str) -> Result<Self> {
        let manifest: Manifest =
            toml::from_str(text).map_err(|e| Error::Manifest(e.to_string()))?;
        for m in &manifest.models {
            if m.files.is_empty() {
                return Err(Error::Manifest(format!("model `{}` has no files", m.id)));
            }
            for f in &m.files {
                let hex = f.sha256.len() == 64 && f.sha256.bytes().all(|b| b.is_ascii_hexdigit());
                if f.url.is_empty() || f.size == 0 || !hex {
                    return Err(Error::Manifest(format!(
                        "model `{}` has an invalid file entry",
                        m.id
                    )));
                }
            }
        }
        Ok(manifest)
    }

    /// The manifest compiled into the binary.
    pub fn embedded() -> Self {
        Self::parse(EMBEDDED).expect("embedded models.toml is valid")
    }

    /// Looks a model up by id.
    pub fn get(&self, id: &str) -> Result<&Model> {
        self.models
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| Error::UnknownModel(id.to_owned()))
    }
}
