use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::{Error, Release, Result, Updater};

const CHUNK: usize = 64 * 1024;

/// Stops a running [`Updater::download`]; clones share one flag.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// A token that is not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the download to stop; its partial file is kept for resume.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether [`Cancel::cancel`] was called.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub(crate) fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// The digest in a `shasum` line (`<hex>  <name>`).
pub(crate) fn parse_digest(text: &str) -> Result<String> {
    let first = text.split_whitespace().next().unwrap_or_default();
    if first.len() == 64 && first.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(first.to_ascii_lowercase())
    } else {
        Err(Error::Parse("the checksum file is malformed".into()))
    }
}

impl Updater {
    /// Downloads `release`'s zip into `dir`, resuming a partial file, and checks it against the
    /// published sha256. Returns the verified zip's path; its `.sha256` is written beside it,
    /// which is what `install.sh --from-zip` looks for. `progress` gets `(bytes, total)`.
    pub fn download(
        &self,
        release: &Release,
        dir: &Path,
        cancel: &Cancel,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let sha_text = self
            .get(&release.sha256.url, &[])?
            .into_string()
            .map_err(|e| Error::Http(e.to_string()))?;
        let expected = parse_digest(&sha_text)?;
        let total = release.zip.size;
        let zip = dir.join(&release.zip.name);
        let partial = dir.join(format!("{}.partial", release.zip.name));

        if zip.is_file() && sha256_file(&zip)? == expected {
            write_sha(&zip, &sha_text)?;
            progress(total, total);
            return Ok(zip);
        }
        let _ = fs::remove_file(&zip);

        let mut have = fs::metadata(&partial).map_or(0, |m| m.len());
        if total > 0 && have > total {
            fs::remove_file(&partial)?;
            have = 0;
        }
        if have == 0 || have < total || total == 0 {
            self.transfer(
                &release.zip.url,
                &partial,
                have,
                total,
                cancel,
                &mut progress,
            )?;
        }

        if sha256_file(&partial)? != expected {
            let _ = fs::remove_file(&partial);
            return Err(Error::Corrupt);
        }
        fs::rename(&partial, &zip)?;
        write_sha(&zip, &sha_text)?;
        prune(dir, &release.zip.name);
        Ok(zip)
    }

    fn transfer(
        &self,
        url: &str,
        partial: &Path,
        have: u64,
        total: u64,
        cancel: &Cancel,
        progress: &mut impl FnMut(u64, u64),
    ) -> Result<()> {
        let range = format!("bytes={have}-");
        let headers: &[(&str, &str)] = if have > 0 { &[("Range", &range)] } else { &[] };
        let response = match self.get(url, headers) {
            Err(Error::Status(416)) => {
                fs::remove_file(partial)?;
                return self.transfer(url, partial, 0, total, cancel, progress);
            }
            other => other?,
        };
        let (mut out, mut done) = if response.status() == 206 {
            (OpenOptions::new().append(true).open(partial)?, have)
        } else {
            (File::create(partial)?, 0)
        };
        let mut reader = response.into_reader();
        let mut buf = vec![0u8; CHUNK];
        loop {
            if cancel.is_cancelled() {
                out.flush()?;
                return Err(Error::Cancelled);
            }
            let n = reader
                .read(&mut buf)
                .map_err(|e| Error::Http(e.to_string()))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            done += n as u64;
            progress(done, total.max(done));
        }
        out.flush()?;
        Ok(())
    }
}

fn write_sha(zip: &Path, text: &str) -> std::io::Result<()> {
    let mut name = zip.as_os_str().to_owned();
    name.push(".sha256");
    fs::write(name, text)
}

/// Deletes earlier downloads so the cache holds one release.
fn prune(dir: &Path, keep: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("Hark-") && !name.starts_with(keep) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use tiny_http::Response;

    use super::*;
    use crate::release::{Asset, Release};
    use crate::tests::{header, serve};
    use crate::{Updater, Version};

    fn digest(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn release(base: &str, data: &[u8]) -> Release {
        Release {
            version: Version::new(0, 4, 0),
            url: String::new(),
            notes: String::new(),
            published_at: None,
            zip: Asset {
                name: "Hark-0.4.0-macos-arm64.zip".into(),
                url: format!("{base}/zip"),
                size: data.len() as u64,
            },
            sha256: Asset {
                name: "Hark-0.4.0-macos-arm64.zip.sha256".into(),
                url: format!("{base}/sha"),
                size: 0,
            },
        }
    }

    fn server(data: Vec<u8>, sha: String) -> String {
        serve(move |req| {
            if req.url() == "/sha" {
                return Response::from_string(sha.clone());
            }
            let from = header(req, "Range")
                .and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok());
            match from {
                Some(n) => Response::from_data(data[n..].to_vec()).with_status_code(206),
                None => Response::from_data(data.clone()),
            }
        })
    }

    fn data() -> Vec<u8> {
        (0..300_000u32).map(|i| (i % 251) as u8).collect()
    }

    fn updater(dir: &Path) -> Updater {
        Updater::for_test(String::new(), dir.join("cache"))
    }

    #[test]
    fn downloads_verifies_and_writes_the_checksum_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let sha = format!("{}  Hark-0.4.0-macos-arm64.zip\n", digest(&data));
        let base = server(data.clone(), sha.clone());
        let mut last = (0, 0);
        let path = updater(dir.path())
            .download(
                &release(&base, &data),
                dir.path(),
                &Cancel::new(),
                |a, b| last = (a, b),
            )
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), data);
        assert_eq!(last, (data.len() as u64, data.len() as u64));
        let sha_path = format!("{}.sha256", path.display());
        assert_eq!(fs::read_to_string(sha_path).unwrap(), sha);
        assert!(
            !dir.path()
                .join("Hark-0.4.0-macos-arm64.zip.partial")
                .exists()
        );
    }

    #[test]
    fn resumes_a_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let base = server(data.clone(), digest(&data));
        fs::write(
            dir.path().join("Hark-0.4.0-macos-arm64.zip.partial"),
            &data[..100_000],
        )
        .unwrap();
        let mut first = None;
        let path = updater(dir.path())
            .download(
                &release(&base, &data),
                dir.path(),
                &Cancel::new(),
                |a, _| {
                    first.get_or_insert(a);
                },
            )
            .unwrap();
        assert_eq!(fs::read(path).unwrap(), data);
        assert!(first.unwrap() > 100_000);
    }

    #[test]
    fn a_bad_checksum_deletes_the_download() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let base = server(data.clone(), digest(b"something else"));
        let err = updater(dir.path())
            .download(
                &release(&base, &data),
                dir.path(),
                &Cancel::new(),
                |_, _| {},
            )
            .unwrap_err();
        assert!(matches!(err, Error::Corrupt));
        assert!(!dir.path().join("Hark-0.4.0-macos-arm64.zip").exists());
        assert!(
            !dir.path()
                .join("Hark-0.4.0-macos-arm64.zip.partial")
                .exists()
        );
    }

    #[test]
    fn cancelling_keeps_the_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let base = server(data.clone(), digest(&data));
        let cancel = Cancel::new();
        let stop = cancel.clone();
        let err = updater(dir.path())
            .download(&release(&base, &data), dir.path(), &cancel, |_, _| {
                stop.cancel()
            })
            .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
        assert!(
            dir.path()
                .join("Hark-0.4.0-macos-arm64.zip.partial")
                .exists()
        );
    }

    #[test]
    fn a_finished_download_is_reused() {
        let dir = tempfile::tempdir().unwrap();
        let data = data();
        let base = server(data.clone(), digest(&data));
        let rel = release(&base, &data);
        let u = updater(dir.path());
        u.download(&rel, dir.path(), &Cancel::new(), |_, _| {})
            .unwrap();
        let mut transferred = false;
        let rel2 = Release {
            zip: Asset {
                url: "http://127.0.0.1:1/never".into(),
                ..rel.zip.clone()
            },
            ..rel
        };
        u.download(&rel2, dir.path(), &Cancel::new(), |_, _| transferred = true)
            .unwrap();
        assert!(transferred);
    }

    #[test]
    fn digests_parse_from_shasum_lines() {
        let d = "a".repeat(64);
        assert_eq!(parse_digest(&format!("{d}  file.zip\n")).unwrap(), d);
        assert!(parse_digest("nope").is_err());
    }
}
