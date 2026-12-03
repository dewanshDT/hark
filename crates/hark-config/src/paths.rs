use std::ffi::OsString;
use std::path::PathBuf;

use directories::ProjectDirs;

use crate::{Config, ConfigError};

fn dirs() -> Result<ProjectDirs, ConfigError> {
    ProjectDirs::from("", "", "Hark").ok_or(ConfigError::NoHome)
}

/// The platform default: `~/Library/Application Support/Hark/config.toml` on macOS,
/// `$XDG_CONFIG_HOME/hark/config.toml` on Linux.
pub fn default_config_path() -> Result<PathBuf, ConfigError> {
    Ok(dirs()?.config_dir().join("config.toml"))
}

/// Picks the config path: an explicit override (the value of `HARK_CONFIG`) wins, with a
/// leading `~/` expanded; otherwise the platform default.
pub fn resolve_config_path(override_path: Option<OsString>) -> Result<PathBuf, ConfigError> {
    match override_path.filter(|p| !p.is_empty()) {
        Some(p) => Ok(expand_home(PathBuf::from(p))),
        None => default_config_path(),
    }
}

/// The config path for this process, honouring `HARK_CONFIG`.
pub fn config_path() -> Result<PathBuf, ConfigError> {
    resolve_config_path(std::env::var_os("HARK_CONFIG"))
}

/// Where sessions and models live: `[storage] dir` if set, else the platform data directory.
pub fn data_dir(cfg: &Config) -> Result<PathBuf, ConfigError> {
    match &cfg.storage.dir {
        Some(dir) => Ok(dir.clone()),
        None => Ok(dirs()?.data_dir().to_path_buf()),
    }
}

pub(crate) fn expand_home(path: PathBuf) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) => directories::BaseDirs::new().map_or(path.clone(), |d| d.home_dir().join(rest)),
        Err(_) => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_wins() {
        let p = resolve_config_path(Some("/tmp/x/config.toml".into())).unwrap();
        assert_eq!(p, PathBuf::from("/tmp/x/config.toml"));
    }

    #[test]
    fn empty_override_falls_back_to_default() {
        assert_eq!(
            resolve_config_path(Some("".into())).unwrap(),
            default_config_path().unwrap()
        );
    }

    #[test]
    fn tilde_is_expanded() {
        let p = resolve_config_path(Some("~/c.toml".into())).unwrap();
        assert!(!p.starts_with("~") && p.ends_with("c.toml"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_default_is_under_hark() {
        assert!(default_config_path().unwrap().ends_with("hark/config.toml"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_default_is_application_support() {
        assert!(
            default_config_path()
                .unwrap()
                .ends_with("Library/Application Support/Hark/config.toml")
        );
    }
}
