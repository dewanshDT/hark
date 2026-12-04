use semver::Version;
use serde::Deserialize;

use crate::{Error, Result};

/// A downloadable file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// File name.
    pub name: String,
    /// Download URL.
    pub url: String,
    /// Size in bytes.
    pub size: u64,
}

/// A published Hark release with its Mac download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The release's version.
    pub version: Version,
    /// The release page.
    pub url: String,
    /// Release notes, as Markdown.
    pub notes: String,
    /// When it was published, as GitHub writes it (RFC 3339).
    pub published_at: Option<String>,
    /// `Hark-<ver>-macos-arm64.zip`.
    pub zip: Asset,
    /// The zip's `.sha256` file.
    pub sha256: Asset,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

/// Parses the body of GitHub's `releases/latest` response.
pub fn parse_release(json: &str) -> Result<Release> {
    let raw: RawRelease = serde_json::from_str(json).map_err(|e| Error::Parse(e.to_string()))?;
    let version = Version::parse(raw.tag_name.trim_start_matches('v'))
        .map_err(|e| Error::Parse(format!("tag {:?}: {e}", raw.tag_name)))?;
    let zip_name = format!("Hark-{version}-macos-arm64.zip");
    let sha_name = format!("{zip_name}.sha256");
    let find = |name: &str| {
        raw.assets
            .iter()
            .find(|a| a.name == name)
            .map(|a| Asset {
                name: a.name.clone(),
                url: a.browser_download_url.clone(),
                size: a.size,
            })
            .ok_or_else(|| Error::MissingAssets(version.to_string()))
    };
    Ok(Release {
        zip: find(&zip_name)?,
        sha256: find(&sha_name)?,
        version,
        url: raw.html_url,
        notes: raw.body.unwrap_or_default().replace("\r\n", "\n"),
        published_at: raw.published_at,
    })
}

#[cfg(test)]
pub(crate) fn fixture(version: &str) -> String {
    format!(
        r###"{{
  "tag_name": "v{version}",
  "html_url": "https://github.com/dewanshDT/hark/releases/tag/v{version}",
  "body": "## What's new\r\n- Faster start\r\n- [Docs](https://example.com)",
  "published_at": "2026-12-05T10:00:00Z",
  "draft": false,
  "assets": [
    {{"name": "Hark-{version}-macos-arm64.zip", "size": 1234,
      "browser_download_url": "https://github.com/dewanshDT/hark/releases/download/v{version}/Hark-{version}-macos-arm64.zip"}},
    {{"name": "Hark-{version}-macos-arm64.zip.sha256", "size": 100,
      "browser_download_url": "https://github.com/dewanshDT/hark/releases/download/v{version}/Hark-{version}-macos-arm64.zip.sha256"}}
  ]
}}"###
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_release() {
        let r = parse_release(&fixture("0.4.0")).unwrap();
        assert_eq!(r.version, Version::new(0, 4, 0));
        assert_eq!(r.zip.name, "Hark-0.4.0-macos-arm64.zip");
        assert_eq!(r.zip.size, 1234);
        assert!(r.sha256.url.ends_with(".zip.sha256"));
        assert_eq!(
            r.notes,
            "## What's new\n- Faster start\n- [Docs](https://example.com)"
        );
        assert_eq!(r.published_at.as_deref(), Some("2026-12-05T10:00:00Z"));
    }

    #[test]
    fn a_release_without_the_zip_is_an_error() {
        let json = r#"{"tag_name":"v0.4.0","html_url":"u","assets":[]}"#;
        assert!(matches!(parse_release(json), Err(Error::MissingAssets(_))));
    }

    #[test]
    fn a_bad_tag_is_an_error() {
        let json = r#"{"tag_name":"nightly","html_url":"u","assets":[]}"#;
        assert!(matches!(parse_release(json), Err(Error::Parse(_))));
    }
}
