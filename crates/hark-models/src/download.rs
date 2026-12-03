use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::store::CancelToken;
use crate::{Error, FileSpec, Result};

const CHUNK: usize = 64 * 1024;

pub(crate) fn agent(read_timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(read_timeout)
        .redirects(8)
        .user_agent(concat!("hark-models/", env!("CARGO_PKG_VERSION")))
        .build()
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
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Fetches `spec` into `part`, resuming if `part` already holds a prefix, then verifies it.
///
/// `on_bytes` receives the running total for this file. On a digest mismatch the file is
/// deleted so the next attempt starts clean.
pub(crate) fn fetch(
    agent: &ureq::Agent,
    spec: &FileSpec,
    part: &Path,
    cancel: &CancelToken,
    mut on_bytes: impl FnMut(u64),
) -> Result<()> {
    let mut have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if have > spec.size {
        fs::remove_file(part)?;
        have = 0;
    }

    if have < spec.size {
        have = transfer(agent, spec, part, have, cancel, &mut on_bytes)?;
    }
    on_bytes(have);

    let actual = sha256_file(part)?;
    if actual != spec.sha256.to_ascii_lowercase() {
        let _ = fs::remove_file(part);
        return Err(Error::Corrupt {
            url: spec.url.clone(),
            expected: spec.sha256.clone(),
            actual,
        });
    }
    Ok(())
}

fn transfer(
    agent: &ureq::Agent,
    spec: &FileSpec,
    part: &Path,
    mut have: u64,
    cancel: &CancelToken,
    on_bytes: &mut impl FnMut(u64),
) -> Result<u64> {
    let mut request = agent.get(&spec.url);
    if have > 0 {
        request = request.set("Range", &format!("bytes={have}-"));
    }
    let response = match request.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(416, _)) => {
            fs::remove_file(part)?;
            return Ok(0);
        }
        Err(e) => return Err(Error::Http(e.to_string())),
    };

    let resumed = response.status() == 206;
    let mut out = if resumed {
        OpenOptions::new().append(true).open(part)?
    } else {
        have = 0;
        File::create(part)?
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
        have += n as u64;
        on_bytes(have);
    }
    out.flush()?;
    Ok(have)
}
