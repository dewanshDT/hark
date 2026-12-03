use std::sync::mpsc;
use std::time::Duration;

use anyhow::Result;
use hark_ipc::{Message, Role, handshake, socket, write_message};

/// Tells the running agent that `config.toml` changed. Returns whether it was delivered;
/// no agent running is not an error.
pub fn agent_reload_config() -> bool {
    reload(Duration::from_secs(2))
}

/// Asks the agent to type a dictation's cleaned text into the focused app again.
///
/// TODO(HK-M3-01): the IPC protocol has no message for this yet; wire it once the agent client lands.
pub fn agent_insert_again(id: i64) -> Result<()> {
    tracing::warn!(id, "insert again is not wired to the agent yet");
    Ok(())
}

pub(crate) fn reload(timeout: Duration) -> bool {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(send_config_changed());
    });
    match rx.recv_timeout(timeout) {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            tracing::debug!("agent not notified: {e}");
            false
        }
        Err(_) => {
            tracing::warn!("agent did not answer in time");
            false
        }
    }
}

fn send_config_changed() -> Result<()> {
    let stream = socket::connect(Role::Agent)?;
    handshake(&mut &stream, &mut &stream, Role::App)?;
    write_message(&mut &stream, &Message::ConfigChanged)?;
    Ok(())
}
