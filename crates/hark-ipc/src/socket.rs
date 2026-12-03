//! Local sockets: one Unix socket per role in the app's runtime directory.

use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use interprocess::local_socket::{
    GenericFilePath, ListenerOptions, Name, Stream, ToFsName, traits::Stream as _,
};

use crate::Role;

pub use interprocess::local_socket::Listener;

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
pub fn socket_name(role: Role) -> io::Result<Name<'static>> {
    path_name(&socket_path(role)?)
}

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
pub fn listen_at(path: &Path) -> io::Result<Listener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    ListenerOptions::new()
        .name(path_name(path)?)
        .try_overwrite(true)
        .create_sync()
}

/// Connects to an explicit socket path.
pub fn connect_at(path: &Path) -> io::Result<Stream> {
    Stream::connect(path_name(path)?)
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
        assert!(socket_name(Role::Agent).is_ok());
    }
}
