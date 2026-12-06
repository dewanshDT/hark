//! Looks for a newer Hark on GitHub Releases and downloads it, verified.
//!
//! The only hosts this crate talks to are GitHub's: `api.github.com` for the latest release and
//! `github.com` / `*.githubusercontent.com` for the release files (every redirect is checked).
//! The only thing sent is a `User-Agent` of `Hark/<version>`; nothing identifies the user or the
//! machine. Installing is not done here: `scripts/install.sh --from-zip` does that.

mod download;
mod error;
mod release;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use download::Cancel;
pub use error::{Error, Result};
pub use release::{Asset, Release, Target, parse_newest_for, parse_release, parse_release_for};
pub use semver::Version;

const LATEST_URL: &str = "https://api.github.com/repos/dewanshDT/hark/releases/latest";
const LIST_URL: &str = "https://api.github.com/repos/dewanshDT/hark/releases?per_page=30";
const HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const MAX_REDIRECTS: usize = 6;
const CACHE_FILE: &str = "update.json";
const LIST_CACHE_FILE: &str = "update-list.json";

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckResult {
    /// The newest release is not newer than this build.
    UpToDate,
    /// A newer release exists.
    Available(Box<Release>),
}

/// `~/Library/Caches/Hark` on macOS; `HARK_CACHE_DIR` overrides it.
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("HARK_CACHE_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    directories::ProjectDirs::from("", "", "Hark")
        .map_or_else(|| PathBuf::from("cache"), |d| d.cache_dir().to_owned())
}

/// Where downloaded updates are kept.
pub fn updates_dir() -> PathBuf {
    cache_dir().join("updates")
}

/// The file `install.sh --after-update` writes so the next launch opens Settings on About.
pub fn after_update_marker() -> PathBuf {
    cache_dir().join("after-update")
}

/// Removes the after-update marker; true if it was there.
pub fn take_after_update_marker() -> bool {
    fs::remove_file(after_update_marker()).is_ok()
}

#[derive(Serialize, Deserialize)]
struct Cached {
    etag: String,
    body: String,
}

/// An HTTP client for GitHub Releases.
pub struct Updater {
    agent: ureq::Agent,
    latest_url: String,
    list_url: String,
    cache_dir: PathBuf,
    restrict_hosts: bool,
}

impl Updater {
    /// The production updater, identifying itself as `Hark/<current>`.
    pub fn new(current: &Version) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(30))
            .redirects(0)
            .user_agent(&format!("Hark/{current}"))
            .build();
        Self {
            agent,
            latest_url: LATEST_URL.to_owned(),
            list_url: LIST_URL.to_owned(),
            cache_dir: cache_dir(),
            restrict_hosts: true,
        }
    }

    #[cfg(test)]
    fn for_test(latest_url: String, cache_dir: PathBuf) -> Self {
        Self {
            list_url: latest_url.replace("/latest", "/list"),
            latest_url,
            cache_dir,
            restrict_hosts: false,
            ..Self::new(&Version::new(0, 0, 0))
        }
    }

    /// Like [`Updater::new`], keeping the ETag cache in `dir` (platforms without a home folder).
    pub fn with_cache_dir(current: &Version, dir: PathBuf) -> Self {
        Self {
            cache_dir: dir,
            ..Self::new(current)
        }
    }

    /// Asks GitHub for the latest release and compares it with `current`. Uses a cached
    /// response when GitHub says it has not changed (`ETag`), which costs no rate limit.
    pub fn check(&self, current: &Version) -> Result<CheckResult> {
        self.check_for(current, Target::host())
    }

    /// [`Updater::check`] for another build of Hark. A stable `current` only sees stable
    /// releases (GitHub's `latest`); a pre-release `current` also sees newer pre-releases.
    pub fn check_for(&self, current: &Version, target: Target) -> Result<CheckResult> {
        let beta = !current.pre.is_empty();
        let (url, file) = if beta {
            (&self.list_url, LIST_CACHE_FILE)
        } else {
            (&self.latest_url, CACHE_FILE)
        };
        let cache_path = self.cache_dir.join(file);
        let cached: Option<Cached> = fs::read_to_string(&cache_path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let mut headers = vec![("Accept", "application/vnd.github+json")];
        if let Some(c) = &cached {
            headers.push(("If-None-Match", c.etag.as_str()));
        }
        let response = self.get(url, &headers)?;
        let body = if response.status() == 304 {
            cached
                .map(|c| c.body)
                .ok_or_else(|| Error::Parse("304 without a cached release".into()))?
        } else {
            let etag = response.header("ETag").map(str::to_owned);
            let body = response
                .into_string()
                .map_err(|e| Error::Http(e.to_string()))?;
            if let Some(etag) = etag {
                let _ = self.save_cache(
                    &cache_path,
                    &Cached {
                        etag,
                        body: body.clone(),
                    },
                );
            }
            body
        };
        let release = if beta {
            parse_newest_for(&body, target)?
        } else {
            parse_release_for(&body, target)?
        };
        Ok(if release.version > *current {
            CheckResult::Available(Box::new(release))
        } else {
            CheckResult::UpToDate
        })
    }

    fn save_cache(&self, path: &Path, cached: &Cached) -> std::io::Result<()> {
        fs::create_dir_all(&self.cache_dir)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string(cached)?)?;
        fs::rename(tmp, path)
    }

    fn allowed(&self, url: &str) -> bool {
        if !self.restrict_hosts {
            return true;
        }
        url.strip_prefix("https://")
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .is_some_and(|authority| HOSTS.contains(&authority))
    }

    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<ureq::Response> {
        let mut url = url.to_owned();
        for _ in 0..=MAX_REDIRECTS {
            if !self.allowed(&url) {
                return Err(Error::ForeignHost(url));
            }
            let mut request = self.agent.get(&url);
            for (k, v) in headers {
                request = request.set(k, v);
            }
            match request.call() {
                Ok(r) if matches!(r.status(), 301 | 302 | 303 | 307 | 308) => {
                    url = r
                        .header("Location")
                        .ok_or_else(|| Error::Http("redirect without a location".into()))?
                        .to_owned();
                }
                Ok(r) => return Ok(r),
                Err(ureq::Error::Status(403 | 429, _)) => return Err(Error::RateLimited),
                Err(ureq::Error::Status(code, _)) => return Err(Error::Status(code)),
                Err(e) => return Err(Error::Http(e.to_string())),
            }
        }
        Err(Error::Http("too many redirects".into()))
    }
}

/// [`Updater::check`] with the production updater.
pub fn check(current: &Version) -> Result<CheckResult> {
    Updater::new(current).check(current)
}

/// [`Updater::download`] with the production updater, into [`updates_dir`].
pub fn download(
    current: &Version,
    release: &Release,
    cancel: &Cancel,
    progress: impl FnMut(u64, u64),
) -> Result<PathBuf> {
    Updater::new(current).download(release, &updates_dir(), cancel, progress)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use tiny_http::{Header, Request, Response, Server};

    use super::*;
    use crate::release::fixture;

    pub(crate) type Reply = Response<Cursor<Vec<u8>>>;

    pub(crate) fn serve(handler: impl Fn(&Request) -> Reply + Send + 'static) -> String {
        let server = Server::http("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.server_addr());
        thread::spawn(move || {
            for request in server.incoming_requests() {
                let reply = handler(&request);
                let _ = request.respond(reply);
            }
        });
        base
    }

    pub(crate) fn header(request: &Request, name: &str) -> Option<String> {
        request
            .headers()
            .iter()
            .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
            .map(|h| h.value.to_string())
    }

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn versions_compare_as_semver() {
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert!(v("0.2.1") == v("0.2.1"));
    }

    #[test]
    fn newer_is_available_and_same_or_older_is_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        let body = fixture("0.4.0");
        let base = serve(move |_| Response::from_string(body.clone()));
        let u = Updater::for_test(format!("{base}/latest"), dir.path().to_owned());
        match u.check_for(&v("0.3.0"), Target::MacosArm64).unwrap() {
            CheckResult::Available(r) => assert_eq!(r.version, v("0.4.0")),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            u.check_for(&v("0.4.0"), Target::MacosArm64).unwrap(),
            CheckResult::UpToDate
        );
        assert_eq!(
            u.check_for(&v("0.5.0"), Target::MacosArm64).unwrap(),
            CheckResult::UpToDate
        );
    }

    #[test]
    fn a_beta_sees_newer_betas_and_a_stable_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let asset = |v: &str| {
            let zip = format!("Hark-{v}-windows-x64.zip");
            format!(
                r#"{{"name":"{zip}","size":1,"browser_download_url":"https://github.com/x/{zip}"}},
                {{"name":"{zip}.sha256","size":1,"browser_download_url":"https://github.com/x/{zip}.sha256"}}"#
            )
        };
        let rel = |v: &str| {
            format!(
                r#"{{"tag_name":"v{v}","html_url":"u","assets":[{}]}}"#,
                asset(v)
            )
        };
        let (latest, list) = (
            rel("0.5.0"),
            format!("[{},{}]", rel("0.6.0-beta.2"), rel("0.5.0")),
        );
        let base = serve(move |req| {
            Response::from_string(if req.url().starts_with("/list") {
                list.clone()
            } else {
                latest.clone()
            })
        });
        let u = Updater::for_test(format!("{base}/latest"), dir.path().to_owned());
        let beta = v("0.6.0-beta.1");
        match u.check_for(&beta, Target::WindowsX64).unwrap() {
            CheckResult::Available(r) => assert_eq!(r.version, v("0.6.0-beta.2")),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            u.check_for(&v("0.6.0-beta.2"), Target::WindowsX64).unwrap(),
            CheckResult::UpToDate
        );
        assert_eq!(
            u.check_for(&v("0.5.0"), Target::WindowsX64).unwrap(),
            CheckResult::UpToDate
        );
    }

    #[test]
    fn a_304_reuses_the_cached_release() {
        let dir = tempfile::tempdir().unwrap();
        let body = fixture("0.4.0");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let base = serve(move |req| {
            let inm = header(req, "If-None-Match");
            log.lock().unwrap().push(inm.clone());
            match inm {
                Some(tag) if tag == "\"v1\"" => Response::from_string("").with_status_code(304),
                _ => Response::from_string(body.clone())
                    .with_header(Header::from_bytes("ETag", "\"v1\"").unwrap()),
            }
        });
        let u = Updater::for_test(format!("{base}/latest"), dir.path().to_owned());
        assert!(matches!(
            u.check_for(&v("0.3.0"), Target::MacosArm64).unwrap(),
            CheckResult::Available(_)
        ));
        assert!(matches!(
            u.check_for(&v("0.3.0"), Target::MacosArm64).unwrap(),
            CheckResult::Available(_)
        ));
        assert_eq!(*seen.lock().unwrap(), vec![None, Some("\"v1\"".to_owned())]);
    }

    #[test]
    fn rate_limits_and_errors_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let n = Arc::clone(&calls);
        let base = serve(move |_| {
            let code = if n.fetch_add(1, Ordering::SeqCst) == 0 {
                403
            } else {
                500
            };
            Response::from_string("").with_status_code(code)
        });
        let u = Updater::for_test(format!("{base}/latest"), dir.path().to_owned());
        assert!(matches!(
            u.check_for(&v("0.1.0"), Target::MacosArm64),
            Err(Error::RateLimited)
        ));
        assert!(matches!(
            u.check_for(&v("0.1.0"), Target::MacosArm64),
            Err(Error::Status(500))
        ));
    }

    #[test]
    fn only_github_hosts_are_allowed() {
        let u = Updater::new(&v("0.1.0"));
        assert!(u.allowed("https://api.github.com/repos/x"));
        assert!(u.allowed("https://github.com/dewanshDT/hark/releases/download/v1/a.zip"));
        assert!(u.allowed("https://objects.githubusercontent.com/abc?x=1"));
        assert!(!u.allowed("http://github.com/x"));
        assert!(!u.allowed("https://github.com.evil.example/x"));
        assert!(!u.allowed("https://example.com/"));
        assert!(matches!(
            u.get("https://example.com/", &[]),
            Err(Error::ForeignHost(_))
        ));
    }

    #[test]
    fn the_marker_path_is_under_the_cache_dir() {
        assert!(after_update_marker().starts_with(cache_dir()));
        assert!(updates_dir().starts_with(cache_dir()));
    }
}
