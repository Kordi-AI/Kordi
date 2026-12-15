//! The runtime this Mac's agent turns run on: an agent CLI installed on this
//! computer, such as Claude Code or Codex, or Kordi's built-in runtime where
//! the app has one (the Mac app does not). Each runtime shows whether it is
//! found, where, which version, whether it is signed in and its usage limits,
//! and a chat can switch runtime and model. With no CLI ready, the install
//! steps for one are shown instead.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use kordi_cli::local_runtimes::{
    chat_choice, discover, effective_runtime, normalize_runtime_setting, runtime_limits,
    runtime_models, set_chat_choice, DiscoveredRuntime, InstallOption, LimitWindow, RuntimeModel,
    AUTO_PREFERENCE, AUTO_RUNTIME, BUILT_IN_AVAILABLE, BUILT_IN_RUNTIME, DEFAULT_AGENT_RUNTIME,
    INSTALL_OPTIONS,
};
use kordi_core::settings::Settings;

/// Version and sign-in probes start each CLI, so a list stays fresh briefly.
const DISCOVERY_TTL: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopAgentRuntimes {
    /// The saved choice, or the default when nothing is saved.
    selected: String,
    default_runtime: String,
    runtimes: Vec<DesktopAgentRuntime>,
    built_in_available: bool,
    install_options: &'static [InstallOption],
}

#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopAgentRuntime {
    id: String,
    label: String,
    installed: bool,
    path: Option<String>,
    version: Option<String>,
    /// `None` when the CLI has no way to tell.
    signed_in: Option<bool>,
    /// The command comes from `agent_runtime_commands`.
    custom_command: bool,
    /// The usage limits the runtime last reported, and when (Unix ms).
    limits: Vec<LimitWindow>,
    limits_observed_at_ms: Option<i64>,
}

/// One chat's runtime: its own choice, and what its next turn runs on.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopChatAgentRuntime {
    chat_choice: Option<String>,
    chat_model: Option<String>,
    /// A runtime id, or `none` when no runtime can take the next turn.
    effective: String,
    notice: Option<String>,
    runtimes: Vec<DesktopAgentRuntime>,
    built_in_available: bool,
    install_options: &'static [InstallOption],
}

fn built_in(id: &str, label: &str) -> DesktopAgentRuntime {
    DesktopAgentRuntime {
        id: id.into(),
        label: label.into(),
        installed: true,
        ..DesktopAgentRuntime::default()
    }
}

async fn runtimes(refresh: bool) -> Vec<DesktopAgentRuntime> {
    static CACHE: Mutex<Option<(Instant, Vec<DiscoveredRuntime>)>> = Mutex::new(None);
    let cached = CACHE.lock().ok().and_then(|cache| {
        cache
            .as_ref()
            .filter(|(at, _)| !refresh && at.elapsed() < DISCOVERY_TTL)
            .map(|(_, found)| found.clone())
    });
    let found = match cached {
        Some(found) => found,
        None => {
            let found = discover().await;
            if let Ok(mut cache) = CACHE.lock() {
                *cache = Some((Instant::now(), found.clone()));
            }
            found
        }
    };
    let mut runtimes = Vec::new();
    if BUILT_IN_AVAILABLE {
        runtimes.push(built_in(BUILT_IN_RUNTIME, "Kordi"));
    }
    // Installed CLIs, plus the main ones even when missing.
    runtimes.extend(
        found
            .into_iter()
            .filter(|runtime| {
                runtime.path.is_some() || AUTO_PREFERENCE.contains(&runtime.id.as_str())
            })
            .map(|runtime| {
                let limits = runtime_limits(&runtime.id);
                (runtime, limits)
            })
            .map(|(runtime, limits)| DesktopAgentRuntime {
                installed: runtime.path.is_some(),
                path: runtime.path.map(|path| path.display().to_string()),
                limits_observed_at_ms: limits.as_ref().map(|limits| limits.observed_at_ms),
                limits: limits.map(|limits| limits.windows).unwrap_or_default(),
                id: runtime.id,
                label: runtime.label,
                version: runtime.version,
                signed_in: runtime.signed_in,
                custom_command: runtime.custom_command,
            }),
    );
    runtimes
}

#[tauri::command]
pub async fn desktop_agent_runtimes(refresh: Option<bool>) -> Result<DesktopAgentRuntimes, String> {
    let selected = Settings::load_global()
        .agent_runtime
        .filter(|selected| BUILT_IN_AVAILABLE || selected != BUILT_IN_RUNTIME)
        .unwrap_or_else(|| DEFAULT_AGENT_RUNTIME.to_string());
    let mut runtimes = runtimes(refresh.unwrap_or(false)).await;
    runtimes.insert(
        usize::from(BUILT_IN_AVAILABLE),
        built_in(AUTO_RUNTIME, "Automatic"),
    );
    Ok(DesktopAgentRuntimes {
        selected,
        default_runtime: DEFAULT_AGENT_RUNTIME.into(),
        runtimes,
        built_in_available: BUILT_IN_AVAILABLE,
        install_options: INSTALL_OPTIONS,
    })
}

#[tauri::command]
pub async fn desktop_set_agent_runtime(runtime: String) -> Result<DesktopAgentRuntimes, String> {
    let runtime = normalize_runtime_setting(&runtime).map_err(|error| error.to_string())?;
    if !BUILT_IN_AVAILABLE && runtime.as_deref() == Some(BUILT_IN_RUNTIME) {
        return Err("Kordi's built-in runtime is not part of this app".into());
    }
    let mut settings = Settings::load_global();
    settings.agent_runtime = runtime;
    settings.save_global().map_err(|error| error.to_string())?;
    desktop_agent_runtimes(None).await
}

#[tauri::command]
pub async fn desktop_chat_agent_runtime(
    session_id: String,
    refresh: Option<bool>,
) -> Result<DesktopChatAgentRuntime, String> {
    let chat = chat_choice(&session_id);
    let choice = chat.as_ref().map(|chat| chat.runtime.clone());
    let (effective, notice) =
        tokio::task::spawn_blocking(move || effective_runtime(choice.as_deref()))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
    Ok(DesktopChatAgentRuntime {
        chat_choice: chat.as_ref().map(|chat| chat.runtime.clone()),
        chat_model: chat.and_then(|chat| chat.model),
        effective,
        notice,
        runtimes: runtimes(refresh.unwrap_or(false)).await,
        built_in_available: BUILT_IN_AVAILABLE,
        install_options: INSTALL_OPTIONS,
    })
}

/// Switches a chat's runtime, and optionally that runtime's model, for its
/// next message; no runtime follows Settings.
#[tauri::command]
pub async fn desktop_set_chat_agent_runtime(
    session_id: String,
    runtime: Option<String>,
    model: Option<String>,
) -> Result<DesktopChatAgentRuntime, String> {
    if !BUILT_IN_AVAILABLE && runtime.as_deref() == Some(BUILT_IN_RUNTIME) {
        return Err("Kordi's built-in runtime is not part of this app".into());
    }
    set_chat_choice(&session_id, runtime.as_deref(), model.as_deref())
        .map_err(|error| error.to_string())?;
    desktop_chat_agent_runtime(session_id, None).await
}

/// The models a runtime lists, read from the runtime without a model call.
#[tauri::command]
pub async fn desktop_agent_runtime_models(
    runtime: String,
    refresh: Option<bool>,
) -> Result<Vec<RuntimeModel>, String> {
    runtime_models(&runtime, refresh.unwrap_or(false))
        .await
        .map_err(|error| error.to_string())
}
