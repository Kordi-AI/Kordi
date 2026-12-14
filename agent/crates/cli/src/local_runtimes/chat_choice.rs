//! The runtime, and optionally its model, chosen for one chat from the
//! composer. Kept on this computer because which agent CLIs exist is a
//! property of the computer.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::selection::normalize_runtime_setting;

const FILE_NAME: &str = "agent-runtime-chats.json";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatChoice {
    pub runtime: String,
    /// The runtime's own model; `None` uses its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

fn store_path() -> PathBuf {
    kordi_core::config::preferred_global_settings_dir().join(FILE_NAME)
}

fn read(path: &Path) -> BTreeMap<String, ChatChoice> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The runtime and model this chat uses over the `agentRuntime` setting.
pub fn chat_choice(session_id: &str) -> Option<ChatChoice> {
    read(&store_path()).remove(session_id)
}

/// Chooses this chat's runtime and model; no runtime follows the
/// `agentRuntime` setting again.
#[allow(dead_code, reason = "the desktop app chooses a chat's runtime")]
pub fn set_chat_choice(
    session_id: &str,
    runtime: Option<&str>,
    model: Option<&str>,
) -> Result<Option<ChatChoice>> {
    write_to(&store_path(), session_id, runtime, model)
}

fn write_to(
    path: &Path,
    session_id: &str,
    runtime: Option<&str>,
    model: Option<&str>,
) -> Result<Option<ChatChoice>> {
    let choice = match runtime {
        Some(runtime) => normalize_runtime_setting(runtime)?.map(|runtime| ChatChoice {
            runtime,
            model: model
                .map(str::trim)
                .filter(|model| !model.is_empty())
                .map(str::to_string),
        }),
        None => None,
    };
    let mut chats = read(path);
    match &choice {
        Some(choice) => chats.insert(session_id.to_string(), choice.clone()),
        None => chats.remove(session_id),
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("json.{}", uuid::Uuid::new_v4()));
    std::fs::write(&temporary, serde_json::to_vec_pretty(&chats)?)?;
    std::fs::rename(&temporary, path)?;
    Ok(choice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_chat_keeps_its_own_runtime_and_model_until_it_is_cleared() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        let choice = |runtime: &str, model: Option<&str>| ChatChoice {
            runtime: runtime.into(),
            model: model.map(str::to_string),
        };
        assert_eq!(read(&path).get("chat-a"), None);
        assert_eq!(
            write_to(&path, "chat-a", Some(" Codex "), Some(" gpt-6.3 ")).unwrap(),
            Some(choice("codex", Some("gpt-6.3")))
        );
        write_to(&path, "chat-b", Some("kordi"), Some("  ")).unwrap();
        assert_eq!(read(&path)["chat-a"], choice("codex", Some("gpt-6.3")));
        assert_eq!(read(&path)["chat-b"], choice("kordi", None));
        write_to(&path, "chat-a", None, Some("ignored")).unwrap();
        assert_eq!(read(&path).get("chat-a"), None);
        assert_eq!(read(&path)["chat-b"], choice("kordi", None));
        assert!(write_to(&path, "chat-a", Some("unknown-cli"), None).is_err());
    }
}
