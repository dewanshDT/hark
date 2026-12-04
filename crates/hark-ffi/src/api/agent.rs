use std::sync::OnceLock;

use anyhow::{Result, anyhow};
use hark_app_client::{
    AgentClient, AppEvent, AppPage, ClientEvent, PermissionKind, PermissionState, RecordOutcome,
    SettingsPane, StateKind, Status, TestAction,
};

use crate::frb_generated::StreamSink;

/// What the agent reports about itself.
pub struct FfiAgentStatus {
    /// Dictation state: `idle`, `listening`, `finishing`, `cleaning`, `inserted`, `ready`,
    /// `nothing_heard`, `cancelled` or `error`.
    pub state: String,
    /// Microphone: `granted`, `denied` or `not_determined`.
    pub microphone: String,
    /// Input Monitoring, same values.
    pub input_monitoring: String,
    /// Accessibility, same values.
    pub accessibility: String,
    /// The agent's memory in MB.
    pub agent_mb: Option<u64>,
    /// The worker's memory in MB while it runs.
    pub worker_mb: Option<u64>,
    /// The worker's size when it last ran.
    pub while_talking_mb: Option<u64>,
    /// The speech model is installed.
    pub model_ready: bool,
    /// Percent downloaded while the speech model downloads.
    pub model_download: Option<u8>,
    /// Dictation is paused.
    pub paused: bool,
    /// The fn key tap is running.
    pub hotkey_ok: bool,
}

/// Something the agent connection reports. `kind` says which of the other fields is set:
/// `connected`, `disconnected`, `status`, `state`, `caption`, `inserted`, `error`, `navigate`,
/// `history_changed`, `shortcut_recorded` or `version_mismatch`.
#[derive(Default)]
pub struct FfiAgentEvent {
    /// What happened.
    pub kind: String,
    /// `status`: the snapshot.
    pub status: Option<FfiAgentStatus>,
    /// `state`: the new dictation state.
    pub state: Option<String>,
    /// `caption`, `inserted`: the text; `error`: the message.
    pub text: Option<String>,
    /// `inserted`: the app it went into.
    pub app: Option<String>,
    /// `caption`: leading words that will not change.
    pub stable_words: u32,
    /// `navigate`: `settings`, `history` or `welcome`.
    pub page: Option<String>,
    /// `version_mismatch`: this app's protocol version.
    pub app_protocol: Option<u32>,
    /// `version_mismatch`: the running agent's protocol version.
    pub agent_protocol: Option<u32>,
    /// `shortcut_recorded`: `recorded`, `rejected`, `cancelled`, `timed_out` or `unavailable`;
    /// `text` holds the key (`recorded`) or the reason (`rejected`, `unavailable`).
    pub outcome: Option<String>,
}

fn client() -> Result<&'static AgentClient> {
    static CLIENT: OnceLock<Option<AgentClient>> = OnceLock::new();
    CLIENT
        .get_or_init(|| match AgentClient::connect() {
            Ok(c) => Some(c),
            Err(e) => {
                tracing::warn!("cannot reach the agent socket: {e}");
                None
            }
        })
        .as_ref()
        .ok_or_else(|| anyhow!("no agent socket on this system"))
}

fn state_name(s: StateKind) -> &'static str {
    match s {
        StateKind::Idle => "idle",
        StateKind::Listening => "listening",
        StateKind::Finishing => "finishing",
        StateKind::Cleaning => "cleaning",
        StateKind::Inserted => "inserted",
        StateKind::Ready => "ready",
        StateKind::NothingHeard => "nothing_heard",
        StateKind::Cancelled => "cancelled",
        StateKind::Error => "error",
    }
}

fn permission(p: PermissionState) -> String {
    match p {
        PermissionState::Granted => "granted",
        PermissionState::Denied => "denied",
        PermissionState::NotDetermined => "not_determined",
    }
    .into()
}

fn status(s: Status) -> FfiAgentStatus {
    FfiAgentStatus {
        state: state_name(s.state).into(),
        microphone: permission(s.permissions.microphone),
        input_monitoring: permission(s.permissions.input_monitoring),
        accessibility: permission(s.permissions.accessibility),
        agent_mb: s.memory.agent_mb,
        worker_mb: s.memory.worker_mb,
        while_talking_mb: s.memory.while_talking_mb,
        model_ready: s.model_ready,
        model_download: s.model_download,
        paused: s.paused,
        hotkey_ok: s.hotkey_ok,
    }
}

fn event(e: ClientEvent) -> FfiAgentEvent {
    let of = |kind: &str| FfiAgentEvent {
        kind: kind.into(),
        ..Default::default()
    };
    match e {
        ClientEvent::Connected => of("connected"),
        ClientEvent::Disconnected => of("disconnected"),
        ClientEvent::Status(s) => FfiAgentEvent {
            status: Some(status(s)),
            ..of("status")
        },
        ClientEvent::HistoryChanged => of("history_changed"),
        ClientEvent::VersionMismatch { app, agent } => FfiAgentEvent {
            app_protocol: Some(app),
            agent_protocol: Some(agent),
            ..of("version_mismatch")
        },
        ClientEvent::ShortcutRecorded(o) => {
            let (outcome, text) = match o {
                RecordOutcome::Recorded { key } => ("recorded", Some(key)),
                RecordOutcome::Rejected { reason } => ("rejected", Some(reason)),
                RecordOutcome::Cancelled => ("cancelled", None),
                RecordOutcome::TimedOut => ("timed_out", None),
                RecordOutcome::Unavailable { reason } => ("unavailable", Some(reason)),
            };
            FfiAgentEvent {
                outcome: Some(outcome.into()),
                text,
                ..of("shortcut_recorded")
            }
        }
        ClientEvent::Navigate(p) => FfiAgentEvent {
            page: Some(AppPage::as_arg(p).into()),
            ..of("navigate")
        },
        ClientEvent::Event(AppEvent::StateChanged { state }) => FfiAgentEvent {
            state: Some(state_name(state).into()),
            ..of("state")
        },
        ClientEvent::Event(AppEvent::Caption { text, stable_words }) => FfiAgentEvent {
            text: Some(text),
            stable_words: stable_words as u32,
            ..of("caption")
        },
        ClientEvent::Event(AppEvent::Inserted { text, app }) => FfiAgentEvent {
            text: Some(text),
            app,
            ..of("inserted")
        },
        ClientEvent::Event(AppEvent::Error { message, .. }) => FfiAgentEvent {
            text: Some(message),
            ..of("error")
        },
    }
}

/// Streams everything the agent reports; reconnects on its own. A second call replaces the
/// first.
pub fn agent_watch(sink: StreamSink<FfiAgentEvent>) -> Result<()> {
    client()?.subscribe(move |e| {
        let _ = sink.add(event(e));
    });
    Ok(())
}

/// Whether an agent is listening right now.
pub fn agent_is_running() -> bool {
    hark_app_client::is_agent_running()
}

/// Asks the agent for a status snapshot.
pub fn agent_get_status() -> Result<()> {
    Ok(client()?.get_status()?)
}

/// Tells the running agent that `config.toml` changed. Returns whether it was sent; no agent
/// running is not an error.
pub fn agent_reload_config() -> bool {
    reload()
}

pub(crate) fn reload() -> bool {
    match client().and_then(|c| Ok(c.reload_config()?)) {
        Ok(()) => true,
        Err(e) => {
            tracing::debug!("agent not notified: {e}");
            false
        }
    }
}

/// Triggers a permission prompt (`microphone`, `input_monitoring` or `accessibility`).
pub fn agent_request_permission(kind: String) -> Result<()> {
    let kind = match kind.as_str() {
        "microphone" => PermissionKind::Microphone,
        "input_monitoring" => PermissionKind::InputMonitoring,
        "accessibility" => PermissionKind::Accessibility,
        other => return Err(anyhow!("unknown permission `{other}`")),
    };
    Ok(client()?.request_permission(kind)?)
}

/// Opens a System Settings pane (`microphone`, `input_monitoring`, `accessibility` or
/// `keyboard`).
pub fn agent_open_settings(pane: String) -> Result<()> {
    let pane = match pane.as_str() {
        "microphone" => SettingsPane::Microphone,
        "input_monitoring" => SettingsPane::InputMonitoring,
        "accessibility" => SettingsPane::Accessibility,
        "keyboard" => SettingsPane::Keyboard,
        other => return Err(anyhow!("unknown pane `{other}`")),
    };
    Ok(client()?.open_system_settings(pane)?)
}

/// Asks the agent to capture the next shortcut pressed; the answer is a `shortcut_recorded`
/// event. Errors when no agent is connected.
pub fn agent_record_shortcut() -> Result<()> {
    Ok(client()?.record_shortcut()?)
}

/// Stops a pending [`agent_record_shortcut`].
pub fn agent_cancel_record_shortcut() -> Result<()> {
    Ok(client()?.cancel_record_shortcut()?)
}

/// Starts or stops a dictation as if fn were pressed.
pub fn agent_test_dictation(start: bool) -> Result<()> {
    let action = if start {
        TestAction::Start
    } else {
        TestAction::Stop
    };
    Ok(client()?.test_dictation(action)?)
}

/// Types `text` into the app that was in front before Hark Settings.
pub fn agent_insert_text(text: String) -> Result<()> {
    Ok(client()?.insert_text(text)?)
}

/// Types a past dictation's text into the focused app again.
pub fn agent_insert_again(id: i64) -> Result<()> {
    let text = crate::api::history::dictation_text(id)?
        .ok_or_else(|| anyhow!("that dictation is gone"))?;
    agent_insert_text(text)
}
