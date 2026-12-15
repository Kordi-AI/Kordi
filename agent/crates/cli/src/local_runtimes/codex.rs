//! Codex through `codex app-server`, with the user's own `codex` install and
//! sign-in.

use std::collections::HashSet;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use kordi_core::types::ContentBlock;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::events::{DriverEvent, KORDI_MCP_SERVER, PermissionAsk, PlanStep, TurnStop};
use super::launch::{Access, LaunchRequest, MCP_TOKEN_ENV, RuntimeProcess};
use super::usage::{codex_limits, codex_usage};

const LABEL: &str = "Codex";
const INTERRUPT_GRACE: Duration = Duration::from_secs(5);

pub(crate) async fn run(request: LaunchRequest, events: mpsc::UnboundedSender<DriverEvent>) {
    let stop = match drive(&request, &events).await {
        Ok(stop) => stop,
        Err(error) => TurnStop::Failed(error.to_string()),
    };
    let _ = events.send(DriverEvent::Finished(stop));
}

async fn drive(
    request: &LaunchRequest,
    events: &mpsc::UnboundedSender<DriverEvent>,
) -> Result<TurnStop> {
    let mut process =
        RuntimeProcess::spawn(request, &[], &[(MCP_TOKEN_ENV, request.mcp_token.as_str())])?;
    let (mut rpc, mut inbound) = Rpc::start(&mut process)?;
    let started = async {
        rpc.request(
            "initialize",
            json!({ "clientInfo": { "name": "kordi", "title": "Kordi", "version": env!("CARGO_PKG_VERSION") } }),
        )
        .await?;
        rpc.notify("initialized", Value::Null);
        let thread = open_thread(&mut rpc, request).await?;
        Ok::<_, anyhow::Error>(thread)
    }
    .await;
    let (thread_id, resumed) = match started {
        Ok(thread) => thread,
        Err(error) => {
            let message = process.failure(LABEL, &format!("could not start ({error})"));
            process.stop().await;
            bail!(message);
        }
    };
    let _ = events.send(DriverEvent::Session(thread_id.clone()));
    let mut input = request
        .images
        .iter()
        .map(|(data, mime_type)| json!({ "type": "image", "url": format!("data:{mime_type};base64,{data}") }))
        .collect::<Vec<_>>();
    input.push(
        json!({ "type": "text", "text": request.prompt_text(resumed, false), "text_elements": [] }),
    );
    let mut turn_start = rpc.send_request(
        "turn/start",
        json!({ "threadId": thread_id, "input": input, "model": request.model }),
    );
    let mut turn_id: Option<String> = None;
    let mut mapper = CodexMapper::default();
    let mut interrupt_deadline: Option<Instant> = None;
    loop {
        tokio::select! {
            _ = request.cancel.cancelled(), if interrupt_deadline.is_none() => {
                interrupt_deadline = Some(Instant::now() + INTERRUPT_GRACE);
                if let Some(turn_id) = &turn_id {
                    drop(rpc.send_request("turn/interrupt", json!({ "threadId": thread_id, "turnId": turn_id })));
                }
            }
            _ = tokio::time::sleep_until(interrupt_deadline.unwrap_or_else(Instant::now)),
                if interrupt_deadline.is_some() => {
                process.stop().await;
                return Ok(TurnStop::Cancelled);
            }
            started = &mut turn_start, if turn_id.is_none() => {
                match started {
                    Ok(Ok(result)) => {
                        turn_id = result.pointer("/turn/id").and_then(Value::as_str).map(str::to_string);
                        if interrupt_deadline.is_some()
                            && let Some(turn_id) = &turn_id
                        {
                            drop(rpc.send_request("turn/interrupt", json!({ "threadId": thread_id, "turnId": turn_id })));
                        }
                    }
                    Ok(Err(error)) => {
                        process.stop().await;
                        return Ok(TurnStop::Failed(format!("{LABEL}: {error}")));
                    }
                    Err(_) => turn_id = Some(String::new()),
                }
            }
            message = inbound.recv() => {
                let Some(message) = message else {
                    let _ = process.child.wait().await;
                    if interrupt_deadline.is_some() {
                        return Ok(TurnStop::Cancelled);
                    }
                    return Ok(TurnStop::Failed(process.failure(LABEL, "stopped before finishing the turn")));
                };
                match message {
                    Inbound::Request(id, method, params) => {
                        answer_request(&rpc, events, request.access, id, &method, &params);
                    }
                    Inbound::Notification(method, params) => {
                        for event in mapper.map(&method, &params) {
                            let _ = events.send(event);
                        }
                        if let Some(stop) = mapper.outcome(&method, &params, interrupt_deadline.is_some()) {
                            drop(rpc);
                            process.finish().await;
                            return Ok(stop);
                        }
                    }
                }
            }
        }
    }
}

/// Resumes the saved thread when there is one, otherwise starts a new one.
async fn open_thread(rpc: &mut Rpc, request: &LaunchRequest) -> Result<(String, bool)> {
    let (approval, sandbox) = match request.access {
        Access::Full => ("never", "danger-full-access"),
        Access::Project => ("on-request", "workspace-write"),
        // Never reached: such turns do not start Codex. Fail closed anyway.
        Access::KordiToolsOnly => ("never", "read-only"),
    };
    let config = json!({
        format!("mcp_servers.{KORDI_MCP_SERVER}.url"): request.mcp_url,
        format!("mcp_servers.{KORDI_MCP_SERVER}.bearer_token_env_var"): MCP_TOKEN_ENV,
        format!("mcp_servers.{KORDI_MCP_SERVER}.tool_timeout_sec"): 3600,
        format!("mcp_servers.{KORDI_MCP_SERVER}.startup_timeout_sec"): 30,
    });
    let mut params = json!({
        "cwd": request.cwd,
        "approvalPolicy": approval,
        "sandbox": sandbox,
        "config": config,
        "developerInstructions": request.instructions,
        "model": request.model,
    });
    if let Some(thread_id) = &request.resume {
        params["threadId"] = json!(thread_id);
        if let Ok(result) = rpc.request("thread/resume", params.clone()).await
            && let Some(id) = result.pointer("/thread/id").and_then(Value::as_str)
        {
            return Ok((id.to_string(), true));
        }
        if let Some(params) = params.as_object_mut() {
            params.remove("threadId");
        }
    }
    let result = rpc.request("thread/start", params).await?;
    let id = result
        .pointer("/thread/id")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("{LABEL} started no thread"))?;
    Ok((id.to_string(), false))
}

fn answer_request(
    rpc: &Rpc,
    events: &mpsc::UnboundedSender<DriverEvent>,
    access: Access,
    id: Value,
    method: &str,
    params: &Value,
) {
    let (accept, decline) = match method {
        "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => (
            json!({ "decision": "accept" }),
            json!({ "decision": "decline" }),
        ),
        "execCommandApproval" | "applyPatchApproval" => (
            json!({ "decision": "approved" }),
            json!({ "decision": "denied" }),
        ),
        "mcpServer/elicitation/request" => {
            rpc.respond(id, json!({ "action": "decline" }));
            return;
        }
        "item/tool/requestUserInput" => {
            rpc.respond(id, json!({ "answers": {} }));
            return;
        }
        _ => {
            rpc.refuse(id, "Kordi does not handle this request");
            return;
        }
    };
    if access == Access::Full {
        rpc.respond(id, accept);
        return;
    }
    if access == Access::KordiToolsOnly {
        rpc.respond(id, decline);
        return;
    }
    let command = params
        .get("command")
        .map(|command| match command {
            Value::String(command) => command.clone(),
            Value::Array(parts) => parts
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
            other => other.to_string(),
        })
        .or_else(|| {
            params
                .get("grantRoot")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();
    let is_command = method.contains("ommand") || method == "execCommandApproval";
    let (reply, answer) = oneshot::channel();
    let _ = events.send(DriverEvent::Permission(PermissionAsk {
        tool_name: if is_command { "bash" } else { "apply_patch" }.into(),
        title: if is_command {
            format!("{LABEL} wants to run a command")
        } else {
            format!("{LABEL} wants to change files")
        },
        command,
        reason: params
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        reply,
    }));
    let outgoing = rpc.outgoing.clone();
    tokio::spawn(async move {
        let result = if answer.await.unwrap_or(false) {
            accept
        } else {
            decline
        };
        let _ = outgoing.send(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    });
}

/// Maps app-server notifications to driver events.
#[derive(Default)]
pub(crate) struct CodexMapper {
    streamed: HashSet<String>,
    error: Option<String>,
}

impl CodexMapper {
    pub(crate) fn map(&mut self, method: &str, params: &Value) -> Vec<DriverEvent> {
        let string = |pointer: &str| {
            params
                .pointer(pointer)
                .and_then(Value::as_str)
                .map(str::to_string)
        };
        match method {
            "thread/started" => string("/thread/id")
                .map(DriverEvent::Session)
                .into_iter()
                .collect(),
            "item/agentMessage/delta" => {
                if let Some(id) = string("/itemId") {
                    self.streamed.insert(id);
                }
                string("/delta")
                    .map(DriverEvent::Text)
                    .into_iter()
                    .collect()
            }
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                if let Some(id) = string("/itemId") {
                    self.streamed.insert(id);
                }
                string("/delta")
                    .map(DriverEvent::Thinking)
                    .into_iter()
                    .collect()
            }
            "item/commandExecution/outputDelta" => match (string("/itemId"), string("/delta")) {
                (Some(id), Some(chunk)) => vec![DriverEvent::ToolOutput { id, chunk }],
                _ => Vec::new(),
            },
            "item/started" => item_started(params.get("item").unwrap_or(&Value::Null))
                .into_iter()
                .collect(),
            "item/completed" => self.item_completed(params.get("item").unwrap_or(&Value::Null)),
            "turn/plan/updated" => vec![DriverEvent::Plan(
                params
                    .get("plan")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|step| {
                        let status = step
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        Some(PlanStep {
                            content: step.get("step")?.as_str()?.to_string(),
                            done: status == "completed",
                            active: status == "inProgress" || status == "in_progress",
                        })
                    })
                    .collect(),
            )],
            "thread/tokenUsage/updated" => {
                let usage = params.get("tokenUsage").unwrap_or(&Value::Null);
                let last = usage.get("last").unwrap_or(&Value::Null);
                vec![DriverEvent::Usage {
                    usage: codex_usage(last),
                    context_tokens: last.get("totalTokens").and_then(Value::as_u64),
                    context_window: usage.get("modelContextWindow").and_then(Value::as_u64),
                }]
            }
            "account/rateLimits/updated" => {
                let windows = codex_limits(params.get("rateLimits").unwrap_or(&Value::Null));
                (!windows.is_empty())
                    .then_some(DriverEvent::Limits(windows))
                    .into_iter()
                    .collect()
            }
            "error" => {
                let message =
                    string("/error/message").unwrap_or_else(|| "Codex reported an error".into());
                if params.get("willRetry").and_then(Value::as_bool) == Some(true) {
                    vec![DriverEvent::Status(format!("Retrying: {message}"))]
                } else {
                    self.error = Some(message);
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    fn item_completed(&mut self, item: &Value) -> Vec<DriverEvent> {
        let string = |key: &str| item.get(key).and_then(Value::as_str).map(str::to_string);
        let Some(id) = string("id") else {
            return Vec::new();
        };
        let status = string("status").unwrap_or_default();
        let failed = matches!(status.as_str(), "failed" | "declined");
        let end = |text: String, is_error: bool| {
            vec![DriverEvent::ToolEnd {
                id: id.clone(),
                content: vec![ContentBlock::Text { text }],
                is_error,
            }]
        };
        match item.get("type").and_then(Value::as_str).unwrap_or_default() {
            "agentMessage" if !self.streamed.contains(&id) => {
                string("text").map(DriverEvent::Text).into_iter().collect()
            }
            "commandExecution" => {
                let exit_code = item.get("exitCode").and_then(Value::as_i64);
                let mut output = string("aggregatedOutput").unwrap_or_default();
                if let Some(code) = exit_code.filter(|code| *code != 0) {
                    output.push_str(&format!("\n[exit code {code}]"));
                }
                end(output, failed || exit_code.is_some_and(|code| code != 0))
            }
            "fileChange" => {
                let changes = item
                    .get("changes")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let paths = changes
                    .iter()
                    .filter_map(|change| change.get("path").and_then(Value::as_str))
                    .collect::<Vec<_>>();
                end(
                    if failed {
                        format!("Changes not applied ({status})")
                    } else {
                        super::diffs::codex_changes(changes)
                            .unwrap_or_else(|| format!("Changed {}", paths.join(", ")))
                    },
                    failed,
                )
            }
            "mcpToolCall" | "dynamicToolCall" => {
                let error = item.pointer("/error/message").and_then(Value::as_str);
                let text = match error {
                    Some(error) => error.to_string(),
                    None => item
                        .pointer("/result/content")
                        .or_else(|| item.get("contentItems"))
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|block| block.get("text").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join("\n"),
                };
                end(text, failed || error.is_some())
            }
            "webSearch" | "imageView" | "imageGeneration" | "collabAgentToolCall" => {
                end(String::new(), failed)
            }
            _ => Vec::new(),
        }
    }

    /// How a notification ends the turn, if it does.
    pub(crate) fn outcome(
        &self,
        method: &str,
        params: &Value,
        interrupted: bool,
    ) -> Option<TurnStop> {
        if method != "turn/completed" {
            return None;
        }
        Some(
            match params
                .pointer("/turn/status")
                .and_then(Value::as_str)
                .unwrap_or_default()
            {
                "completed" => TurnStop::Completed,
                "interrupted" => TurnStop::Cancelled,
                _ if interrupted => TurnStop::Cancelled,
                _ => TurnStop::Failed(format!(
                    "{LABEL}: {}",
                    params
                        .pointer("/turn/error/message")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or_else(|| self.error.clone())
                        .unwrap_or_else(|| "the turn failed".into())
                )),
            },
        )
    }
}

fn item_started(item: &Value) -> Option<DriverEvent> {
    let id = item.get("id")?.as_str()?.to_string();
    let field = |key: &str| item.get(key).cloned().unwrap_or(Value::Null);
    let (name, input) = match item.get("type")?.as_str()? {
        "commandExecution" => (
            "bash".to_string(),
            json!({ "command": field("command"), "cwd": field("cwd") }),
        ),
        "fileChange" => (
            "apply_patch".to_string(),
            json!({
                "paths": item
                    .get("changes")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|change| change.get("path").cloned())
                    .collect::<Vec<_>>()
            }),
        ),
        "mcpToolCall" => (
            format!(
                "mcp__{}__{}",
                item.get("server")?.as_str()?,
                item.get("tool")?.as_str()?
            ),
            field("arguments"),
        ),
        "dynamicToolCall" => (item.get("tool")?.as_str()?.to_string(), field("arguments")),
        "webSearch" => ("web_search".to_string(), json!({ "query": field("query") })),
        "imageView" => ("view_image".to_string(), json!({ "path": field("path") })),
        "imageGeneration" => ("generate_image".to_string(), json!({})),
        "collabAgentToolCall" => ("agent".to_string(), json!({ "prompt": field("prompt") })),
        "contextCompaction" => {
            return Some(DriverEvent::Status("Compacting the conversation".into()));
        }
        _ => return None,
    };
    Some(DriverEvent::ToolStart { id, name, input })
}

#[allow(dead_code, reason = "the desktop app lists a runtime's models")]
pub(crate) mod models;
mod rpc;
#[cfg(test)]
mod tests;

use rpc::{Inbound, Rpc};
