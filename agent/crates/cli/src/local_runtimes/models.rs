//! The models a runtime offers for the composer's picker, read from the
//! runtime itself, cached for ten minutes. Runtimes that cannot list their
//! models without a session offer only their default.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};

use super::catalog::{RuntimeProtocol, spec};
use super::discovery::find_runtime;
use super::launch::LaunchRequest;

const CACHE_TTL: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeModel {
    pub id: String,
    pub label: String,
    pub description: Option<String>,
}

type Cache = HashMap<&'static str, (Instant, Vec<RuntimeModel>)>;

/// The models `runtime` lists, empty when it lists none.
pub async fn runtime_models(runtime: &str, refresh: bool) -> Result<Vec<RuntimeModel>> {
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    let spec = spec(runtime).ok_or_else(|| anyhow!("Unknown agent runtime `{runtime}`"))?;
    if !matches!(
        spec.protocol,
        RuntimeProtocol::ClaudeStreamJson | RuntimeProtocol::CodexAppServer
    ) {
        return Ok(Vec::new());
    }
    if !refresh
        && let Ok(cache) = CACHE.lock()
        && let Some((at, models)) = cache.as_ref().and_then(|cache| cache.get(spec.id))
        && at.elapsed() < CACHE_TTL
    {
        return Ok(models.clone());
    }
    let executable = tokio::task::spawn_blocking(move || find_runtime(spec))
        .await?
        .ok_or_else(|| anyhow!("{} is not installed", spec.label))?;
    let request = LaunchRequest::probe(spec, executable);
    let models = match spec.protocol {
        RuntimeProtocol::ClaudeStreamJson => super::claude::models::list(&request).await?,
        _ => super::codex::models::list(&request).await?,
    };
    if let Ok(mut cache) = CACHE.lock() {
        cache
            .get_or_insert_with(HashMap::new)
            .insert(spec.id, (Instant::now(), models.clone()));
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::super::claude::models::initialize_models;
    use super::super::codex::models::model_page;
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_models_come_from_its_initialize_reply_without_the_default_entry() {
        let reply = json!({"models": [
            {"value": "default", "displayName": "Default (recommended)"},
            {"value": "opus", "displayName": "Opus 5.5", "description": "For complex work"},
            {"value": "claude-sonnet-5"},
            {"displayName": "no id"},
        ]});
        assert_eq!(
            initialize_models(&reply),
            [
                RuntimeModel {
                    id: "opus".into(),
                    label: "Opus 5.5".into(),
                    description: Some("For complex work".into()),
                },
                RuntimeModel {
                    id: "claude-sonnet-5".into(),
                    label: "claude-sonnet-5".into(),
                    description: None,
                },
            ]
        );
        assert!(initialize_models(&json!({})).is_empty());
    }

    #[test]
    fn codex_model_pages_skip_hidden_models_and_name_the_next_page() {
        let (models, next) = model_page(&json!({
            "data": [
                {"id": "gpt-6.3", "displayName": "GPT-6.3", "description": "", "hidden": false},
                {"id": "internal", "displayName": "Internal", "hidden": true},
            ],
            "nextCursor": "page-2",
        }));
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].label, "GPT-6.3");
        assert_eq!(models[0].description, None);
        assert_eq!(next.as_deref(), Some("page-2"));
        assert_eq!(model_page(&json!({"data": []})).1, None);
    }

    #[tokio::test]
    async fn runtimes_that_cannot_list_models_offer_only_their_default() {
        assert!(runtime_models("gemini", false).await.unwrap().is_empty());
        assert!(runtime_models("nope", false).await.is_err());
    }
}
