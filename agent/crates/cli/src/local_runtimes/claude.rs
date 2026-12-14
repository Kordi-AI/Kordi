//! Claude Code through its stream-json print mode, with the user's own
//! `claude` install and sign-in.

use std::collections::HashSet;
use std::time::Duration;

use anyhow::{Result, anyhow};
use kordi_core::types::ContentBlock;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::events::{DriverEvent, KORDI_MCP_SERVER, PermissionAsk, PlanStep, TurnStop};
use super::launch::{LaunchRequest, PrivateDir, RuntimeProcess};
use super::usage::{claude_limits, claude_usage};

const LABEL: &str = "Claude Code";
const INTERRUPT_GRACE: Duration = Duration::from_secs(5);

pub(crate) async fn run(request: LaunchRequest, events: mpsc::UnboundedSender<DriverEvent>) {
    let mut stop = drive(&request, &events, request.resume.as_deref()).await;
    if matches!(stop, Err(Attempt::ResumeRejected)) {
        stop = drive(&request, &events, None).await;
    }
    let stop = match stop {
        Ok(stop) => stop,
        Err(Attempt::ResumeRejected) => TurnStop::Failed(format!("{LABEL} could not start")),
        Err(Attempt::Failed(error)) => TurnStop::Failed(error.to_string()),
    };
    let _ = events.send(DriverEvent::Finished(stop));
}

enum Attempt {
    /// The saved session could not be resumed; start a fresh one.
    ResumeRejected,
    Failed(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Attempt {
    fn from(error: E) -> Self {
        Self::Failed(error.into())
    }
}

async fn drive(
    request: &LaunchRequest,
    events: &mpsc::UnboundedSender<DriverEvent>,
    resume: Option<&str>,
) -> std::result::Result<TurnStop, Attempt> {
    let dir = PrivateDir::create()?;
    let mcp_config = json!({
        "mcpServers": {
            KORDI_MCP_SERVER: {
                "type": "http",
                "url": request.mcp_url,
                "headers": { "Authorization": format!("Bearer {}", request.mcp_token) },
            }
        }
    });
    let mcp_path = dir.write_private("mcp.json", &mcp_config.to_string())?;
    let mut args = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-prompt-tool",
        "stdio",
        "--permission-mode",
        "acceptEdits",
    ]
    .map(String::from)
    .to_vec();
    args.push("--mcp-config".into());
    args.push(mcp_path.display().to_string());
    if !request.instructions.trim().is_empty() {
        args.push("--append-system-prompt".into());
        args.push(request.instructions.clone());
    }
    if let Some(model) = &request.model {
        args.extend(["--model".into(), model.clone()]);
    }
    if let Some(session) = resume {
        args.extend(["--resume".into(), session.to_string()]);
    }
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
    let mut lines = BufReader::new(stdout).lines();
    let prompt = user_message(
        &request.prompt_text(resume.is_some(), false),
        &request.images,
    );
    write_line(&mut stdin, &prompt).await?;

    let (reply_tx, mut reply_rx) = mpsc::unbounded_channel::<Value>();
    let mut mapper = ClaudeMapper::default();
    let mut interrupt_deadline: Option<Instant> = None;
    loop {
        tokio::select! {
            _ = request.cancel.cancelled(), if interrupt_deadline.is_none() => {
                interrupt_deadline = Some(Instant::now() + INTERRUPT_GRACE);
                let interrupt = json!({
                    "type": "control_request",
                    "request_id": "kordi-interrupt",
                    "request": { "subtype": "interrupt" },
                });
                let _ = write_line(&mut stdin, &interrupt).await;
            }
            _ = tokio::time::sleep_until(interrupt_deadline.unwrap_or_else(Instant::now)),
                if interrupt_deadline.is_some() => {
                process.stop().await;
                return Ok(TurnStop::Cancelled);
            }
            Some(reply) = reply_rx.recv() => {
                let _ = write_line(&mut stdin, &reply).await;
            }
            line = lines.next_line() => {
                let line = match line {
                    Ok(Some(line)) => line,
                    Ok(None) | Err(_) => {
                        let _ = process.child.wait().await;
                        if interrupt_deadline.is_some() {
                            return Ok(TurnStop::Cancelled);
                        }
                        if resume.is_some() && !mapper.started {
                            return Err(Attempt::ResumeRejected);
                        }
                        return Ok(TurnStop::Failed(
                            process.failure(LABEL, "stopped before finishing the turn"),
                        ));
                    }
                };
                let Ok(value) = serde_json::from_str::<Value>(&line) else { continue };
                if value.get("type").and_then(Value::as_str) == Some("control_request") {
                    answer_control_request(&value, events, &reply_tx);
                    continue;
                }
                for event in mapper.map(&value) {
                    let _ = events.send(event);
                }
                if let Some(stop) = outcome(&value, interrupt_deadline.is_some()) {
                    drop(stdin);
                    process.finish().await;
                    return Ok(stop);
                }
            }
        }
    }
}

fn user_message(text: &str, images: &[(String, String)]) -> Value {
    let mut content = images
        .iter()
        .map(|(data, mime_type)| {
            json!({
                "type": "image",
                "source": { "type": "base64", "media_type": mime_type, "data": data },
            })
        })
        .collect::<Vec<_>>();
    content.push(json!({ "type": "text", "text": text }));
    json!({ "type": "user", "message": { "role": "user", "content": content } })
}

async fn write_line(stdin: &mut tokio::process::ChildStdin, value: &Value) -> Result<()> {
    let mut line = value.to_string();
    line.push('\n');
    stdin.write_all(line.as_bytes()).await?;
    stdin.flush().await?;
    Ok(())
}

/// Permission questions go to the turn; anything else Kordi does not offer
/// is refused so Claude carries on.
fn answer_control_request(
    value: &Value,
    events: &mpsc::UnboundedSender<DriverEvent>,
    replies: &mpsc::UnboundedSender<Value>,
) {
    let request_id = value.get("request_id").cloned().unwrap_or(Value::Null);
    let request = value.get("request").cloned().unwrap_or(Value::Null);
    if request.get("subtype").and_then(Value::as_str) != Some("can_use_tool") {
        let _ = replies.send(json!({
            "type": "control_response",
            "response": {
                "subtype": "error",
                "request_id": request_id,
                "error": "Kordi does not handle this request",
            },
        }));
        return;
    }
    let tool_name = request
        .get("tool_name")
        .and_then(Value::as_str)
        .unwrap_or("tool")
        .to_string();
    let input = request.get("input").cloned().unwrap_or_else(|| json!({}));
    let (reply, answer) = oneshot::channel();
    let _ = events.send(DriverEvent::Permission(PermissionAsk {
        title: format!("{LABEL} wants to use {tool_name}"),
        command: describe_input(&input),
        reason: request
            .get("decision_reason")
            .or_else(|| request.get("description"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        tool_name,
        reply,
    }));
    let replies = replies.clone();
    tokio::spawn(async move {
        let allowed = answer.await.unwrap_or(false);
        let response = if allowed {
            json!({ "behavior": "allow", "updatedInput": input })
        } else {
            json!({ "behavior": "deny", "message": "The owner declined this action in Kordi." })
        };
        let _ = replies.send(json!({
            "type": "control_response",
            "response": { "subtype": "success", "request_id": request_id, "response": response },
        }));
    });
}

fn describe_input(input: &Value) -> String {
    ["command", "file_path", "path", "url", "pattern"]
        .iter()
        .find_map(|key| input.get(key).and_then(Value::as_str))
        .map(str::to_string)
        .unwrap_or_else(|| input.to_string())
}

/// Maps Claude's stream-json lines to driver events. Text streams from
/// partial messages; a whole message only supplies text that did not stream.
#[derive(Default)]
pub(crate) struct ClaudeMapper {
    current_message: Option<String>,
    streamed: HashSet<String>,
    /// Plan updates shown as a plan, not as tool calls.
    hidden_calls: HashSet<String>,
    model: Option<String>,
    pub(crate) started: bool,
}

impl ClaudeMapper {
    pub(crate) fn map(&mut self, value: &Value) -> Vec<DriverEvent> {
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        // A subagent's own stream stays inside its tool call.
        if value
            .get("parent_tool_use_id")
            .is_some_and(|parent| !parent.is_null())
        {
            return Vec::new();
        }
        match kind {
            "system" => self.system(value),
            "stream_event" => self.stream_event(value.get("event").unwrap_or(&Value::Null)),
            "assistant" => self.assistant(value.get("message").unwrap_or(&Value::Null)),
            "user" => tool_results(value.get("message").unwrap_or(&Value::Null))
                .into_iter()
                .filter(|event| {
                    !matches!(event, DriverEvent::ToolEnd { id, .. } if self.hidden_calls.contains(id))
                })
                .collect(),
            "rate_limit_event" => {
                let info = value.get("rate_limit_info").unwrap_or(&Value::Null);
                let windows = claude_limits(info);
                (!windows.is_empty()).then_some(DriverEvent::Limits(windows)).into_iter().collect()
            }
            "result" => self.context_window(value).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The session model's context window from the turn's `modelUsage`.
    fn context_window(&self, value: &Value) -> Option<DriverEvent> {
        let models = value.get("modelUsage")?.as_object()?;
        let usage = self
            .model
            .as_ref()
            .and_then(|model| models.get(model))
            .or_else(|| models.values().next())?;
        Some(DriverEvent::Usage {
            usage: None,
            context_tokens: None,
            context_window: usage.get("contextWindow").and_then(Value::as_u64),
        })
    }

    fn system(&mut self, value: &Value) -> Vec<DriverEvent> {
        match value.get("subtype").and_then(Value::as_str) {
            Some("init") => {
                self.started = true;
                let mut events = Vec::new();
                if let Some(session) = value.get("session_id").and_then(Value::as_str) {
                    events.push(DriverEvent::Session(session.to_string()));
                }
                if let Some(model) = value.get("model").and_then(Value::as_str) {
                    self.model = Some(model.to_string());
                    events.push(DriverEvent::Model(model.to_string()));
                }
                events
            }
            Some("compact_boundary") => {
                vec![DriverEvent::Status("Compacted the conversation".into())]
            }
            _ => Vec::new(),
        }
    }

    fn stream_event(&mut self, event: &Value) -> Vec<DriverEvent> {
        match event.get("type").and_then(Value::as_str) {
            Some("message_start") => {
                self.current_message = event
                    .pointer("/message/id")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                Vec::new()
            }
            Some("content_block_delta") => {
                let delta = event.get("delta").unwrap_or(&Value::Null);
                let text = |key: &str| delta.get(key).and_then(Value::as_str).map(str::to_string);
                let mapped = match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => text("text").map(DriverEvent::Text),
                    Some("thinking_delta") => text("thinking").map(DriverEvent::Thinking),
                    _ => None,
                };
                if mapped.is_some()
                    && let Some(id) = &self.current_message
                {
                    self.streamed.insert(id.clone());
                }
                mapped.into_iter().collect()
            }
            Some("message_delta") => {
                let Some(usage) = event.get("usage").and_then(claude_usage) else {
                    return Vec::new();
                };
                vec![DriverEvent::Usage {
                    context_tokens: Some(usage.total_tokens),
                    usage: Some(usage),
                    context_window: None,
                }]
            }
            _ => Vec::new(),
        }
    }

    fn assistant(&mut self, message: &Value) -> Vec<DriverEvent> {
        let streamed = message
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| self.streamed.contains(id));
        let blocks = message
            .get("content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        blocks
            .iter()
            .filter_map(|block| {
                let string = |key: &str| block.get(key).and_then(Value::as_str).map(str::to_string);
                match block.get("type").and_then(Value::as_str)? {
                    "text" if !streamed => string("text").map(DriverEvent::Text),
                    "thinking" if !streamed => string("thinking").map(DriverEvent::Thinking),
                    "tool_use" if string("name").as_deref() == Some("TodoWrite") => {
                        self.hidden_calls.insert(string("id")?);
                        Some(DriverEvent::Plan(todo_plan(block.get("input")?)))
                    }
                    "tool_use" => Some(DriverEvent::ToolStart {
                        id: string("id")?,
                        name: string("name")?,
                        input: block.get("input").cloned().unwrap_or_else(|| json!({})),
                    }),
                    _ => None,
                }
            })
            .collect()
    }
}

fn todo_plan(input: &Value) -> Vec<PlanStep> {
    input
        .get("todos")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|todo| {
            let status = todo
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or_default();
            Some(PlanStep {
                content: todo.get("content")?.as_str()?.to_string(),
                done: status == "completed",
                active: status == "in_progress",
            })
        })
        .collect()
}

fn tool_results(message: &Value) -> Vec<DriverEvent> {
    message
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("tool_result"))
        .filter_map(|block| {
            Some(DriverEvent::ToolEnd {
                id: block.get("tool_use_id")?.as_str()?.to_string(),
                content: result_content(block.get("content").unwrap_or(&Value::Null)),
                is_error: block
                    .get("is_error")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        })
        .collect()
}

fn result_content(content: &Value) -> Vec<ContentBlock> {
    match content {
        Value::String(text) => vec![ContentBlock::Text { text: text.clone() }],
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| match block.get("type").and_then(Value::as_str)? {
                "text" => Some(ContentBlock::Text {
                    text: block.get("text")?.as_str()?.to_string(),
                }),
                "image" => Some(ContentBlock::Image {
                    data: block.pointer("/source/data")?.as_str()?.to_string(),
                    mime_type: block.pointer("/source/media_type")?.as_str()?.to_string(),
                }),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// How a `result` line ends the turn.
pub(crate) fn outcome(value: &Value, interrupted: bool) -> Option<TurnStop> {
    if value.get("type").and_then(Value::as_str) != Some("result") {
        return None;
    }
    let success = value.get("subtype").and_then(Value::as_str) == Some("success")
        && !value
            .get("is_error")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    Some(if success {
        TurnStop::Completed
    } else if interrupted {
        TurnStop::Cancelled
    } else {
        let reason = value
            .get("result")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                value.get("errors").and_then(Value::as_array).map(|errors| {
                    errors
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("; ")
                })
            })
            .filter(|reason| !reason.trim().is_empty())
            .unwrap_or_else(|| "the turn failed".into());
        TurnStop::Failed(format!("{LABEL}: {reason}"))
    })
}

#[allow(dead_code, reason = "the desktop app lists a runtime's models")]
pub(crate) mod models;
#[cfg(test)]
mod tests;
