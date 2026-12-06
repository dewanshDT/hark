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

/// Which build of Hark an updater looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// `Hark-<ver>-macos-arm64.zip`.
    MacosArm64,
    /// `Hark-<ver>-android-arm64-v8a.apk`.
    AndroidArm64,
    /// `Hark-<ver>-windows-x64.zip`.
    WindowsX64,
}

impl Target {
    /// The build this binary is: the Mac zip, or the Windows zip on Windows.
    pub fn host() -> Self {
        if cfg!(windows) {
            Self::WindowsX64
        } else {
            Self::MacosArm64
        }
    }
}

impl Target {
    fn package_name(self, version: &Version) -> String {
        match self {
            Self::MacosArm64 => format!("Hark-{version}-macos-arm64.zip"),
            Self::AndroidArm64 => format!("Hark-{version}-android-arm64-v8a.apk"),
            Self::WindowsX64 => format!("Hark-{version}-windows-x64.zip"),
        }
    }
}

/// A published Hark release with its download for one [`Target`].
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
    /// The package for the target: the Mac zip or the Android APK.
    pub zip: Asset,
    /// The package's `.sha256` file.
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
    draft: bool,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

/// Parses the body of GitHub's `releases/latest` response for the Mac build.
pub fn parse_release(json: &str) -> Result<Release> {
    parse_release_for(json, Target::MacosArm64)
}

/// Parses the body of GitHub's `releases/latest` response for `target`.
pub fn parse_release_for(json: &str, target: Target) -> Result<Release> {
    let raw: RawRelease = serde_json::from_str(json).map_err(|e| Error::Parse(e.to_string()))?;
    release_from(raw, target)
}

/// Parses GitHub's `releases` list (pre-releases included) and returns the highest version that
/// has the package for `target`. Drafts and tags that are not versions are skipped.
pub fn parse_newest_for(json: &str, target: Target) -> Result<Release> {
    let raws: Vec<RawRelease> =
        serde_json::from_str(json).map_err(|e| Error::Parse(e.to_string()))?;
    let mut newest: Option<Release> = None;
    for raw in raws.into_iter().filter(|r| !r.draft) {
        if let Ok(release) = release_from(raw, target)
            && newest.as_ref().is_none_or(|n| release.version > n.version)
        {
            newest = Some(release);
        }
    }
    newest.ok_or_else(|| Error::MissingAssets("any release".into()))
}

fn release_from(raw: RawRelease, target: Target) -> Result<Release> {
    let version = Version::parse(raw.tag_name.trim_start_matches('v'))
        .map_err(|e| Error::Parse(format!("tag {:?}: {e}", raw.tag_name)))?;
    let zip_name = target.package_name(&version);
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
    fn picks_the_android_apk() {
        let json = fixture("0.5.0").replace(
            "\"assets\": [",
            r#""assets": [
    {"name": "Hark-0.5.0-android-arm64-v8a.apk", "size": 5, "browser_download_url": "https://github.com/x/a.apk"},
    {"name": "Hark-0.5.0-android-arm64-v8a.apk.sha256", "size": 1, "browser_download_url": "https://github.com/x/a.apk.sha256"},
    {"name": "Hark-0.5.0-android-x86_64.apk", "size": 5, "browser_download_url": "https://github.com/x/x.apk"},"#,
        );
        let r = parse_release_for(&json, Target::AndroidArm64).unwrap();
        assert_eq!(r.zip.name, "Hark-0.5.0-android-arm64-v8a.apk");
        assert!(r.sha256.url.ends_with("a.apk.sha256"));
        assert!(parse_release_for(&fixture("0.5.0"), Target::AndroidArm64).is_err());
    }

    fn asset_json(name: &str) -> String {
        format!(
            r#"{{"name":"{name}","size":9,"browser_download_url":"https://github.com/x/{name}"}}"#
        )
    }

    fn release_json(tag: &str, draft: bool, assets: &[String]) -> String {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"u","draft":{draft},"assets":[{}]}}"#,
            assets.join(",")
        )
    }

    fn windows_assets(version: &str) -> Vec<String> {
        let zip = format!("Hark-{version}-windows-x64.zip");
        vec![asset_json(&zip), asset_json(&format!("{zip}.sha256"))]
    }

    #[test]
    fn picks_the_windows_zip() {
        let json = release_json("v0.6.0-beta.1", false, &windows_assets("0.6.0-beta.1"));
        let r = parse_release_for(&json, Target::WindowsX64).unwrap();
        assert_eq!(r.zip.name, "Hark-0.6.0-beta.1-windows-x64.zip");
        assert!(r.version > Version::parse("0.5.0").unwrap());
        assert!(parse_release_for(&json, Target::MacosArm64).is_err());
    }

    #[test]
    fn the_list_yields_the_highest_version_with_the_package() {
        let list = format!(
            "[{}]",
            [
                release_json("v0.6.0-beta.2", false, &windows_assets("0.6.0-beta.2")),
                release_json("v0.7.0", true, &windows_assets("0.7.0")),
                release_json("v0.6.1", false, &[]),
                release_json("v0.6.0-beta.1", false, &windows_assets("0.6.0-beta.1")),
                release_json("nightly", false, &[]),
            ]
            .join(",")
        );
        let r = parse_newest_for(&list, Target::WindowsX64).unwrap();
        assert_eq!(r.version, Version::parse("0.6.0-beta.2").unwrap());
        let stable = format!(
            "[{},{}]",
            release_json("v0.6.0", false, &windows_assets("0.6.0")),
            release_json("v0.6.0-beta.2", false, &windows_assets("0.6.0-beta.2")),
        );
        let r = parse_newest_for(&stable, Target::WindowsX64).unwrap();
        assert_eq!(r.version, Version::parse("0.6.0").unwrap());
        assert!(parse_newest_for("[]", Target::WindowsX64).is_err());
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
