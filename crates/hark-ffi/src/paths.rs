//! Where the config, history and models live, with overrides for tests and the app shell.

use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::Result;
use hark_config::Config;

#[derive(Default, Clone)]
pub struct Overrides {
    pub config_path: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub models_dir: Option<PathBuf>,
    pub hark_rs: Option<PathBuf>,
}

static OVERRIDES: Mutex<Overrides> = Mutex::new(Overrides {
    config_path: None,
    data_dir: None,
    models_dir: None,
    hark_rs: None,
});

pub fn set_overrides(o: Overrides) {
    *OVERRIDES.lock().unwrap_or_else(|e| e.into_inner()) = o;
}

pub fn overrides() -> Overrides {
    OVERRIDES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn config_path() -> Result<PathBuf> {
    match overrides().config_path {
        Some(p) => Ok(p),
        None => Ok(hark_config::config_path()?),
    }
}

pub fn load_config() -> Result<Config> {
    Ok(Config::load_or_create(&config_path()?)?)
}

pub fn data_dir() -> Result<PathBuf> {
    match overrides().data_dir {
        Some(p) => Ok(p),
        None => Ok(hark_config::data_dir(&load_config()?)?),
    }
}

pub fn models_root() -> PathBuf {
    overrides()
        .models_dir
        .unwrap_or_else(hark_models::default_root)
}
