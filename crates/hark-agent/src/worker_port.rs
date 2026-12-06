//! The real worker: `hark-worker` runs beside this executable and is driven over `hark-ipc`.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Instant;

use hark_worker_client::{SessionParams, WorkerClient};

use crate::ports::{Input, Spawn, WorkerPort};

/// [`WorkerPort`] over [`WorkerClient`].
pub struct RealWorker {
    exe: PathBuf,
    sockets: PathBuf,
    tx: Sender<Input>,
    client: Option<WorkerClient>,
    last_id: u64,
}

const WORKER: &str = if cfg!(windows) {
    "hark-worker.exe"
} else {
    "hark-worker"
};

impl RealWorker {
    /// Looks for `hark-worker` next to the running executable.
    pub fn new(tx: Sender<Input>) -> Self {
        let exe = std::env::current_exe()
            .map(|p| p.with_file_name(WORKER))
            .unwrap_or_else(|_| PathBuf::from(WORKER));
        Self {
            exe,
            sockets: std::env::temp_dir(),
            tx,
            client: None,
            last_id: 0,
        }
    }

    fn client(&self) -> Result<&WorkerClient, String> {
        self.client
            .as_ref()
            .filter(|c| c.is_alive())
            .ok_or_else(|| "the worker is not running".to_owned())
    }
}

impl WorkerPort for RealWorker {
    fn is_alive(&self) -> bool {
        self.client.as_ref().is_some_and(|c| c.is_alive())
    }

    fn ensure_running(&mut self, idle_exit_secs: u64) -> Result<Spawn, String> {
        if self.is_alive() {
            return Ok(Spawn {
                id: self.last_id,
                cold: false,
                spawn_ms: 0,
            });
        }
        self.client = None;
        let started = Instant::now();
        let id = self.last_id + 1;
        let tx = self.tx.clone();
        let client =
            WorkerClient::spawn_with(&self.exe, &self.sockets, idle_exit_secs, move |event| {
                tx.send(Input::Worker { worker: id, event }).is_ok()
            })
            .map_err(|e| format!("{}: {e}", self.exe.display()))?;
        let spawn_ms = started.elapsed().as_millis() as u64;
        self.last_id = id;
        tracing::info!(pid = client.pid(), spawn_ms, "worker started");
        self.client = Some(client);
        Ok(Spawn {
            id,
            cold: true,
            spawn_ms,
        })
    }

    fn pid(&self) -> Option<u32> {
        self.client().ok().map(|c| c.pid())
    }

    fn start_session(&mut self, params: SessionParams) -> Result<(), String> {
        self.client()?
            .start_session(params)
            .map_err(|e| e.to_string())
    }

    fn send_audio(&mut self, samples: &[f32]) -> Result<(), String> {
        self.client()?
            .send_audio(samples)
            .map_err(|e| e.to_string())
    }

    fn end_audio(&mut self) -> Result<(), String> {
        self.client()?.end_audio().map_err(|e| e.to_string())
    }

    fn preload(&mut self, params: SessionParams) -> Result<(), String> {
        let client = self.client()?;
        client.start_session(params).map_err(|e| e.to_string())?;
        client.cancel().map_err(|e| e.to_string())
    }

    fn set_idle_exit(&mut self, secs: u64) {
        if let Ok(c) = self.client()
            && let Err(e) = c.set_idle_exit(secs)
        {
            tracing::warn!("cannot change worker idle timeout: {e}");
        }
    }

    fn cancel(&mut self) {
        if let Ok(c) = self.client() {
            let _ = c.cancel();
        }
    }
}

impl Drop for RealWorker {
    fn drop(&mut self) {
        if let Some(c) = &self.client {
            let _ = c.shutdown();
        }
    }
}
