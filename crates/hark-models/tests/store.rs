use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use hark_models::{CancelToken, Error, Kind, Manifest, ModelStore, Status};
use sha2::{Digest, Sha256};

fn hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn tar_bz2(files: &[(&str, &[u8])]) -> Vec<u8> {
    let enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
    let mut builder = tar::Builder::new(enc);
    for (name, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, format!("top/{name}"), *data)
            .unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

struct Server {
    base: String,
    hits: Arc<AtomicUsize>,
    ranged: Arc<AtomicUsize>,
}

/// Serves `/blob` with Range support; the first `cut_first` responses are truncated mid-body.
fn serve(blob: Vec<u8>, cut_first: usize) -> Server {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let ranged = Arc::new(AtomicUsize::new(0));
    let (h, r) = (hits.clone(), ranged.clone());
    thread::spawn(move || {
        for request in server.incoming_requests() {
            let n = h.fetch_add(1, Ordering::SeqCst);
            let start = request
                .headers()
                .iter()
                .find(|x| x.field.equiv("Range"))
                .and_then(|x| {
                    x.value
                        .as_str()
                        .strip_prefix("bytes=")?
                        .strip_suffix('-')?
                        .parse::<usize>()
                        .ok()
                });
            if start.is_some() {
                r.fetch_add(1, Ordering::SeqCst);
            }
            let start = start.unwrap_or(0);
            if start > blob.len() {
                let _ = request.respond(tiny_http::Response::empty(416));
                continue;
            }
            let body = &blob[start..];
            let status = if start > 0 { 206 } else { 200 };
            if n < cut_first {
                // Advertise the full length but hang up halfway.
                let half = body.len() / 2;
                let mut raw = request.into_writer();
                let _ = write!(
                    raw,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = raw.write_all(&body[..half]);
                let _ = raw.flush();
                continue;
            }
            let _ = request
                .respond(tiny_http::Response::from_data(body.to_vec()).with_status_code(status));
        }
    });
    Server { base, hits, ranged }
}

fn manifest(url: &str, blob: &[u8], archive: bool) -> Manifest {
    let archive_line = if archive {
        "archive = \"tar.bz2\""
    } else {
        "name = \"m.bin\""
    };
    Manifest::parse(&format!(
        "[[model]]\nid = \"t\"\nkind = \"stt\"\nname = \"T\"\n[[model.files]]\nurl = \"{url}/blob\"\nsha256 = \"{}\"\nsize = {}\n{archive_line}\n",
        hex(blob),
        blob.len()
    ))
    .unwrap()
}

#[test]
fn embedded_manifest_is_complete() {
    let m = Manifest::embedded();
    for kind in [Kind::Stt, Kind::Vad, Kind::Llm] {
        assert!(m.models.iter().any(|x| x.kind == kind));
    }
    for id in [
        "moonshine-tiny",
        "moonshine-base",
        "whisper-tiny",
        "whisper-base",
        "parakeet-tdt",
        "silero-vad",
        "qwen3-4b-instruct",
        "gemma3-1b-it",
    ] {
        assert!(m.get(id).is_ok(), "missing {id}");
    }
    for model in &m.models {
        for f in &model.files {
            assert!(f.url.starts_with("https://"));
            assert_eq!(f.sha256.len(), 64);
            assert!(f.size > 0);
        }
    }
}

#[test]
fn downloads_extracts_and_reports_ready() {
    let archive = tar_bz2(&[("a.txt", b"hello"), ("sub/b.txt", b"world")]);
    let srv = serve(archive.clone(), 0);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &archive, true));

    assert_eq!(store.status("t").unwrap(), Status::Missing);
    assert!(matches!(store.path("t"), Err(Error::NotInstalled(_))));

    let mut last = 0;
    let path = store
        .download("t", |p| last = p.downloaded, &CancelToken::new())
        .unwrap();
    assert_eq!(last, archive.len() as u64);
    assert_eq!(std::fs::read(path.join("sub/b.txt")).unwrap(), b"world");
    assert_eq!(
        store.status("t").unwrap(),
        Status::Ready { path: path.clone() }
    );

    let hits = srv.hits.load(Ordering::SeqCst);
    store.download("t", |_| {}, &CancelToken::new()).unwrap();
    assert_eq!(
        srv.hits.load(Ordering::SeqCst),
        hits,
        "ready model must not hit the network"
    );
}

#[test]
fn a_running_download_is_visible_and_exclusive() {
    let blob = b"payload".to_vec();
    let srv = serve(blob.clone(), 0);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &blob, false));
    assert!(!store.is_downloading("t"));

    let mut during = None;
    let mut second = None;
    store
        .download(
            "t",
            |_| {
                during = Some(store.is_downloading("t"));
                second = Some(store.download("t", |_| {}, &CancelToken::new()));
            },
            &CancelToken::new(),
        )
        .unwrap();
    assert_eq!(during, Some(true));
    assert!(matches!(second, Some(Err(Error::Busy(_)))));
    assert!(!store.is_downloading("t"), "the lock goes away when done");
}

#[test]
fn a_stale_lock_does_not_block_a_download() {
    let blob = b"payload".to_vec();
    let srv = serve(blob.clone(), 0);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &blob, false));
    std::fs::create_dir_all(dir.path().join(".partial")).unwrap();
    let lock = dir.path().join(".partial/t.lock");
    std::fs::write(&lock, "1").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&lock)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert!(!store.is_downloading("t"));
    store.download("t", |_| {}, &CancelToken::new()).unwrap();
}

#[test]
fn plain_file_path_points_at_the_file() {
    let blob = vec![7u8; 5000];
    let srv = serve(blob.clone(), 0);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &blob, false));
    let path = store.download("t", |_| {}, &CancelToken::new()).unwrap();
    assert!(path.ends_with("t/m.bin"));
    assert_eq!(std::fs::read(path).unwrap(), blob);
}

#[test]
fn resumes_interrupted_download_with_range() {
    let blob: Vec<u8> = (0..200_000u32).map(|i| (i * 31 % 251) as u8).collect();
    let srv = serve(blob.clone(), 1);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &blob, false))
        .with_read_timeout(std::time::Duration::from_millis(500));

    assert!(store.download("t", |_| {}, &CancelToken::new()).is_err());
    let Status::Partial { bytes } = store.status("t").unwrap() else {
        panic!("expected partial");
    };
    assert!(bytes > 0 && (bytes as usize) < blob.len());

    let path = store.download("t", |_| {}, &CancelToken::new()).unwrap();
    assert_eq!(srv.ranged.load(Ordering::SeqCst), 1);
    assert_eq!(std::fs::read(path).unwrap(), blob);
}

#[test]
fn corrupt_download_is_deleted_and_refetched() {
    let good = vec![1u8; 10_000];
    let mut bad = good.clone();
    bad[100] ^= 0xff;
    let srv = serve(bad, 0);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &good, false));

    assert!(matches!(
        store.download("t", |_| {}, &CancelToken::new()),
        Err(Error::Corrupt { .. })
    ));
    assert_eq!(store.status("t").unwrap(), Status::Missing);

    let srv_ok = serve(good.clone(), 0);
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv_ok.base, &good, false));
    assert!(store.download("t", |_| {}, &CancelToken::new()).is_ok());
}

#[test]
fn corrupt_partial_is_discarded() {
    let good = vec![3u8; 10_000];
    let srv = serve(good.clone(), 0);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &good, false));
    let part = dir
        .path()
        .join(".partial")
        .join(format!("{}.part", hex(&good)));
    std::fs::create_dir_all(part.parent().unwrap()).unwrap();
    std::fs::write(&part, vec![9u8; 4000]).unwrap();

    assert!(matches!(
        store.download("t", |_| {}, &CancelToken::new()),
        Err(Error::Corrupt { .. })
    ));
    assert!(!part.exists());
    assert!(store.download("t", |_| {}, &CancelToken::new()).is_ok());
}

#[test]
fn cancel_keeps_partial() {
    let blob = vec![5u8; 300_000];
    let srv = serve(blob.clone(), 0);
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::with_manifest(dir.path(), manifest(&srv.base, &blob, false));
    let cancel = CancelToken::new();
    let c = cancel.clone();
    let result = store.download("t", move |_| c.cancel(), &cancel);
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(matches!(
        store.status("t").unwrap(),
        Status::Partial { .. } | Status::Missing
    ));
}

#[test]
fn unknown_model_errors() {
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::new(dir.path());
    assert!(matches!(store.status("nope"), Err(Error::UnknownModel(_))));
}

#[test]
#[ignore = "downloads ~640 KB from GitHub"]
fn real_download_silero_vad() {
    let dir = tempfile::tempdir().unwrap();
    let store = ModelStore::new(dir.path());
    let path = store
        .download("silero-vad", |_| {}, &CancelToken::new())
        .unwrap();
    assert!(path.is_file());
    assert_eq!(store.path("silero-vad").unwrap(), path);
}
