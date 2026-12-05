//! `hark-rs dictate press|release|toggle`: the compositor-bind fallback for hold-to-talk where
//! no global shortcut portal exists. Hyprland: `bind = , F13, exec, hark-rs dictate press` and
//! `bindr = , F13, exec, hark-rs dictate release`; sway: `bindsym F13 exec ...` and
//! `bindsym --release F13 exec ...`.

use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, bail};
use clap::ValueEnum;
use hark_app_client::{AgentClient, ClientEvent, StateKind, TestAction};

const WAIT: Duration = Duration::from_secs(3);

/// What the bind reports.
#[derive(Clone, Copy, ValueEnum)]
pub enum Action {
    /// The key went down: start listening.
    Press,
    /// The key came up: stop listening.
    Release,
    /// Start when idle, stop when listening.
    Toggle,
}

pub fn run(action: Action) -> anyhow::Result<()> {
    let client = AgentClient::connect().context("find the agent socket")?;
    let (tx, rx) = mpsc::channel();
    client.subscribe(move |event| {
        if let ClientEvent::Status(s) = event {
            let _ = tx.send(s.state);
        }
    });
    let state = rx
        .recv_timeout(WAIT)
        .map_err(|_| anyhow::anyhow!("the Hark agent is not running"))?;
    let send = match action {
        Action::Press => TestAction::Start,
        Action::Release => TestAction::Stop,
        Action::Toggle if state == StateKind::Listening => TestAction::Stop,
        Action::Toggle => TestAction::Start,
    };
    if client.test_dictation(send).is_err() {
        bail!("the Hark agent went away");
    }
    Ok(())
}
