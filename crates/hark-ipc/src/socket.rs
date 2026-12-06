//! Local sockets: one Unix socket per role in the app's runtime directory.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use directories::ProjectDirs;
#[cfg(not(windows))]
use interprocess::local_socket::{
    GenericFilePath, ListenerNonblockingMode, ListenerOptions, Name, ToFsName,
    traits::{Listener as _, Stream as _},
};

use crate::Role;

#[cfg(not(windows))]
pub use interprocess::local_socket::{Listener, Stream};
/// Windows named pipes on synchronous handles serialise a blocked read against writes from other
/// threads, which deadlocks the reader-thread-plus-writers pattern every Hark connection uses.
/// AF_UNIX sockets (Windows 10 1803+) are full duplex and keep the same path-based API.
#[cfg(windows)]
pub use uds_windows::{UnixListener as Listener, UnixStream as Stream};

fn file_name(role: Role) -> &'static str {
    match role {
        Role::Agent => "agent.sock",
        Role::Worker => "worker.sock",
        Role::App => "app.sock",
    }
}

/// Directory that holds the sockets: `$XDG_RUNTIME_DIR/hark` on Linux, the data directory's
/// `run` folder elsewhere (e.g. `~/Library/Application Support/Hark/run` on macOS).
pub fn runtime_dir() -> io::Result<PathBuf> {
    let dirs = ProjectDirs::from("", "", "Hark")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home directory"))?;
    Ok(dirs
        .runtime_dir()
        .map_or_else(|| dirs.data_local_dir().join("run"), Path::to_path_buf))
}

/// The socket path for `role`.
pub fn socket_path(role: Role) -> io::Result<PathBuf> {
    Ok(runtime_dir()?.join(file_name(role)))
}

/// The local-socket name for `role`, ready for `interprocess`.
#[cfg(not(windows))]
pub fn socket_name(role: Role) -> io::Result<Name<'static>> {
    path_name(&socket_path(role)?)
}

#[cfg(not(windows))]
fn path_name(path: &Path) -> io::Result<Name<'static>> {
    path.to_path_buf().to_fs_name::<GenericFilePath>()
}

/// Listens on `role`'s socket, creating its directory and replacing a stale socket file.
pub fn listen(role: Role) -> io::Result<Listener> {
    listen_at(&socket_path(role)?)
}

/// Connects to `role`'s socket.
pub fn connect(role: Role) -> io::Result<Stream> {
    connect_at(&socket_path(role)?)
}

/// Listens on an explicit socket path.
#[cfg(not(windows))]
pub fn listen_at(path: &Path) -> io::Result<Listener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    ListenerOptions::new()
        .name(path_name(path)?)
        .try_overwrite(true)
        .create_sync()
}

/// Listens on an explicit socket path.
#[cfg(windows)]
pub fn listen_at(path: &Path) -> io::Result<Listener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Listener::bind(path)
}

/// Blocks until a client connects.
#[cfg(not(windows))]
pub fn accept(listener: &Listener) -> io::Result<Stream> {
    listener.accept()
}

/// Blocks until a client connects.
#[cfg(windows)]
pub fn accept(listener: &Listener) -> io::Result<Stream> {
    listener.accept().map(|(stream, _)| stream)
}

/// Connects to an explicit socket path.
#[cfg(not(windows))]
pub fn connect_at(path: &Path) -> io::Result<Stream> {
    Stream::connect(path_name(path)?)
}

/// Connects to an explicit socket path.
#[cfg(windows)]
pub fn connect_at(path: &Path) -> io::Result<Stream> {
    Stream::connect(path)
}

/// Waits up to `timeout` for a connection, polling `give_up` every few milliseconds (for
/// example to notice that the process that should connect has died). Returns `None` on timeout
/// or when `give_up` returns true.
pub fn accept_within(
    listener: &Listener,
    timeout: Duration,
    mut give_up: impl FnMut() -> bool,
) -> io::Result<Option<Stream>> {
    #[cfg(not(windows))]
    listener.set_nonblocking(ListenerNonblockingMode::Accept)?;
    #[cfg(windows)]
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + timeout;
    let accepted = loop {
        match accept(listener) {
            Ok(stream) => break Some(stream),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline || give_up() {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(e),
        }
    };
    if let Some(stream) = &accepted {
        stream.set_nonblocking(false)?;
    }
    Ok(accepted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_role_has_its_own_socket() {
        let paths: Vec<_> = [Role::Agent, Role::Worker, Role::App]
            .map(|r| socket_path(r).unwrap())
            .to_vec();
        assert!(
            paths[0].ends_with("agent.sock")
                && paths[1].ends_with("worker.sock")
                && paths[2].ends_with("app.sock")
        );
        #[cfg(not(windows))]
        assert!(socket_name(Role::Agent).is_ok());
    }
}
