//! Claude Code's models, from the reply to its `initialize` control request.
//! No model is called.

use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};

use super::write_line;
use crate::local_runtimes::launch::{LaunchRequest, RuntimeProcess};
use crate::local_runtimes::models::RuntimeModel;

const REPLY_TIMEOUT: Duration = Duration::from_secs(30);
const REQUEST_ID: &str = "kordi-models";

pub(crate) async fn list(request: &LaunchRequest) -> Result<Vec<RuntimeModel>> {
    let args = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ]
    .map(String::from);
    let mut process = RuntimeProcess::spawn(request, &args, &[])?;
    let mut stdin = process
        .child
        .stdin
        .take()
        .ok_or_else(|| anyhow!("no stdin"))?;
    let stdout = process
        .child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("no stdout"))?;
    let initialize = json!({
        "type": "control_request",
        "request_id": REQUEST_ID,
        "request": { "subtype": "initialize" },
    });
    write_line(&mut stdin, &initialize).await?;
    let mut lines = BufReader::new(stdout).lines();
    let reply = tokio::time::timeout(REPLY_TIMEOUT, async {
        while let Some(line) = lines.next_line().await? {
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if value.get("type").and_then(Value::as_str) == Some("control_response")
                && value
                    .pointer("/response/request_id")
                    .and_then(Value::as_str)
                    == Some(REQUEST_ID)
            {
                return Ok(value);
            }
        }
        bail!("Claude Code stopped before listing its models")
    })
    .await
    .map_err(|_| anyhow!("Claude Code did not list its models"))??;
    drop(stdin);
    process.stop().await;
    Ok(initialize_models(
        reply.pointer("/response/response").unwrap_or(&Value::Null),
    ))
}

/// The models an `initialize` reply lists. Its `default` entry is left out,
/// because the picker always offers the runtime's default.
pub(crate) fn initialize_models(reply: &Value) -> Vec<RuntimeModel> {
    reply
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|model| {
            let id = model.get("value")?.as_str()?;
            (id != "default").then(|| RuntimeModel {
                id: id.to_string(),
                label: model
                    .get("displayName")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_string(),
                description: model
                    .get("description")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        })
        .collect()
}
