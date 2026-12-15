//! Codex's models, from the app server's `model/list`. No model is called.

use anyhow::Result;
use serde_json::{Value, json};

use super::rpc::Rpc;
use crate::local_runtimes::launch::{LaunchRequest, RuntimeProcess};
use crate::local_runtimes::models::RuntimeModel;

const MAX_PAGES: usize = 20;

pub(crate) async fn list(request: &LaunchRequest) -> Result<Vec<RuntimeModel>> {
    let mut process = RuntimeProcess::spawn(request, &[], &[])?;
    let (mut rpc, _inbound) = Rpc::start(&mut process)?;
    rpc.request(
        "initialize",
        json!({ "clientInfo": { "name": "kordi", "title": "Kordi", "version": env!("CARGO_PKG_VERSION") } }),
    )
    .await?;
    rpc.notify("initialized", Value::Null);
    let mut models = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let page = rpc
            .request("model/list", json!({ "cursor": cursor }))
            .await?;
        let (listed, next) = model_page(&page);
        models.extend(listed);
        match next {
            // A repeated cursor would loop forever.
            Some(next) if cursor.as_ref() != Some(&next) => cursor = Some(next),
            _ => break,
        }
    }
    drop(rpc);
    process.stop().await;
    Ok(models)
}

/// One `model/list` page: its visible models and the cursor of the next.
pub(crate) fn model_page(page: &Value) -> (Vec<RuntimeModel>, Option<String>) {
    let models = page
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|model| model.get("hidden").and_then(Value::as_bool) != Some(true))
        .filter_map(|model| {
            let id = model.get("id")?.as_str()?;
            Some(RuntimeModel {
                id: id.to_string(),
                label: model
                    .get("displayName")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_string(),
                description: model
                    .get("description")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())
                    .map(str::to_string),
            })
        })
        .collect();
    let next = page
        .get("nextCursor")
        .and_then(Value::as_str)
        .map(str::to_string);
    (models, next)
}
