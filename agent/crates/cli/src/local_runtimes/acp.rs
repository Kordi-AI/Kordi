//! Agents that speak the Agent Client Protocol (OMP, Gemini CLI, OpenCode and
//! the ACP adapters), driven with the official ACP Rust SDK as a client.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    CancelNotification, ClientCapabilities, ContentBlock as AcpBlock, HttpHeader, ImageContent,
    Implementation, InitializeRequest, LoadSessionRequest, McpServer, McpServerHttp,
    NewSessionRequest, PermissionOption, PermissionOptionKind, PlanEntryStatus, PromptRequest,
    RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    ResumeSessionRequest, SelectedPermissionOutcome, SessionId, SessionNotification, SessionUpdate,
    StopReason, SystemPrompt, TextContent, ToolCallContent, ToolCallStatus,
};
use agent_client_protocol::{ByteStreams, Client};
use kordi_core::types::ContentBlock;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

use super::events::{DriverEvent, KORDI_MCP_SERVER, PermissionAsk, PlanStep, TurnStop};
use super::launch::{LaunchRequest, RuntimeProcess};

const CANCEL_GRACE: Duration = Duration::from_secs(5);

pub(crate) async fn run(request: LaunchRequest, events: mpsc::UnboundedSender<DriverEvent>) {
    let stop = match drive(&request, &events).await {
        Ok(stop) => stop,
        Err(error) => TurnStop::Failed(error),
    };
    let _ = events.send(DriverEvent::Finished(stop));
}

async fn drive(
    request: &LaunchRequest,
    events: &mpsc::UnboundedSender<DriverEvent>,
) -> std::result::Result<TurnStop, String> {
    let label = request.spec.label;
    let mut process = RuntimeProcess::spawn(request, &model_args(request), &[])
        .map_err(|error| error.to_string())?;
    let stdin = process.child.stdin.take().ok_or("no stdin")?;
    let stdout = process.child.stdout.take().ok_or("no stdout")?;
    let transport = ByteStreams::new(stdin.compat_write(), stdout.compat());

    // Updates replayed while a saved session loads are history, not this turn.
    let live = Arc::new(AtomicBool::new(false));
    let updates = events.clone();
    let updates_live = live.clone();
    let mut mapper = AcpMapper::default();
    let asks = events.clone();
    let result = Client
        .v1()
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                if updates_live.load(Ordering::SeqCst) {
                    for event in mapper.map(notification.update) {
                        let _ = updates.send(event);
                    }
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |permission: RequestPermissionRequest, responder, _cx| {
                let (reply, answer) = oneshot::channel();
                let fields = &permission.tool_call.fields;
                let title = fields.title.clone().unwrap_or_else(|| "a tool".into());
                let _ = asks.send(DriverEvent::Permission(PermissionAsk {
                    tool_name: fields.name.clone().unwrap_or_else(|| title.clone()),
                    title: format!("{label} wants to use {title}"),
                    command: fields
                        .raw_input
                        .as_ref()
                        .map(describe_input)
                        .unwrap_or_default(),
                    reason: String::new(),
                    reply,
                }));
                let options = permission.options;
                tokio::spawn(async move {
                    let allowed = answer.await.unwrap_or(false);
                    let _ = responder.respond(RequestPermissionResponse::new(permission_outcome(
                        &options, allowed,
                    )));
                });
                Ok(())
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(transport, async |cx| {
            let init = cx
                .send_request(
                    InitializeRequest::new(ProtocolVersion::V1)
                        .client_capabilities(ClientCapabilities::new())
                        .client_info(Implementation::new("kordi", env!("CARGO_PKG_VERSION"))),
                )
                .block_task()
                .await?;
            let capabilities = init.agent_capabilities;
            let mcp_servers = if capabilities.mcp_capabilities.http {
                vec![McpServer::Http(
                    McpServerHttp::new(KORDI_MCP_SERVER, request.mcp_url.clone()).headers(vec![
                        HttpHeader::new("Authorization", format!("Bearer {}", request.mcp_token)),
                    ]),
                )]
            } else {
                let _ = events.send(DriverEvent::Status(format!(
                    "{label} cannot reach Kordi's own tools: it has no MCP over HTTP"
                )));
                Vec::new()
            };
            let system_prompt = (capabilities.session_capabilities.system_prompt.is_some()
                && !request.instructions.trim().is_empty())
            .then(|| {
                SystemPrompt::new(vec![AcpBlock::Text(TextContent::new(
                    request.instructions.clone(),
                ))])
            });

            let mut session: Option<SessionId> = None;
            if let Some(saved) = &request.resume {
                let resumed = cx
                    .send_request(
                        ResumeSessionRequest::new(saved.clone(), request.cwd.clone())
                            .mcp_servers(mcp_servers.clone())
                            .system_prompt(system_prompt.clone()),
                    )
                    .block_task()
                    .await;
                if resumed.is_ok() {
                    session = Some(SessionId::from(saved.clone()));
                } else if capabilities.load_session {
                    let loaded = cx
                        .send_request(
                            LoadSessionRequest::new(saved.clone(), request.cwd.clone())
                                .mcp_servers(mcp_servers.clone())
                                .system_prompt(system_prompt.clone()),
                        )
                        .block_task()
                        .await;
                    if loaded.is_ok() {
                        session = Some(SessionId::from(saved.clone()));
                    }
                }
            }
            let resumed = session.is_some();
            let session = match session {
                Some(session) => session,
                None => {
                    cx.send_request(
                        NewSessionRequest::new(request.cwd.clone())
                            .mcp_servers(mcp_servers)
                            .system_prompt(system_prompt.clone()),
                    )
                    .block_task()
                    .await?
                    .session_id
                }
            };
            let _ = events.send(DriverEvent::Session(session.to_string()));
            live.store(true, Ordering::SeqCst);

            let mut prompt = request
                .images
                .iter()
                .map(|(data, mime_type)| {
                    AcpBlock::Image(ImageContent::new(data.clone(), mime_type.clone()))
                })
                .collect::<Vec<_>>();
            prompt.push(AcpBlock::Text(TextContent::new(request.prompt_text(
                resumed,
                system_prompt.is_none() || (resumed && request.instructions_changed),
            ))));
            let reply = cx
                .send_request(PromptRequest::new(session.clone(), prompt))
                .block_task();
            let mut reply = std::pin::pin!(reply);
            let response = tokio::select! {
                response = &mut reply => response,
                _ = request.cancel.cancelled() => {
                    let _ = cx.send_notification(CancelNotification::new(session.clone()));
                    match tokio::time::timeout(CANCEL_GRACE, &mut reply).await {
                        Ok(response) => response,
                        Err(_) => return Ok(TurnStop::Cancelled),
                    }
                }
            };
            Ok(match response?.stop_reason {
                StopReason::Cancelled => TurnStop::Cancelled,
                StopReason::Refusal => TurnStop::Failed(format!("{label} refused the request")),
                _ if request.cancel.is_cancelled() => TurnStop::Cancelled,
                _ => TurnStop::Completed,
            })
        })
        .await;
    let stop = match result {
        Ok(stop) => Ok(stop),
        Err(_) if request.cancel.is_cancelled() => Ok(TurnStop::Cancelled),
        Err(error) => Err(process.failure(label, &format!("failed ({error})"))),
    };
    process.stop().await;
    stop
}

fn model_args(request: &LaunchRequest) -> Vec<String> {
    match (&request.model, request.spec.id) {
        (Some(model), "omp" | "gemini") => vec!["--model".into(), model.clone()],
        _ => Vec::new(),
    }
}

fn describe_input(input: &Value) -> String {
    ["command", "cmd", "path", "file_path", "url"]
        .iter()
        .find_map(|key| input.get(key).and_then(Value::as_str))
        .map(str::to_string)
        .unwrap_or_else(|| input.to_string())
}

/// The agent's own option for the owner's answer, chosen by kind.
pub(crate) fn permission_outcome(
    options: &[PermissionOption],
    allowed: bool,
) -> RequestPermissionOutcome {
    let kinds: &[PermissionOptionKind] = if allowed {
        &[
            PermissionOptionKind::AllowOnce,
            PermissionOptionKind::AllowAlways,
        ]
    } else {
        &[
            PermissionOptionKind::RejectOnce,
            PermissionOptionKind::RejectAlways,
        ]
    };
    kinds
        .iter()
        .find_map(|kind| options.iter().find(|option| option.kind == *kind))
        .map(|option| {
            RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
                option.option_id.clone(),
            ))
        })
        .unwrap_or(RequestPermissionOutcome::Cancelled)
}

/// Maps ACP session updates to driver events.
#[derive(Default)]
pub(crate) struct AcpMapper {
    started: HashSet<String>,
    finished: HashSet<String>,
}

impl AcpMapper {
    pub(crate) fn map(&mut self, update: SessionUpdate) -> Vec<DriverEvent> {
        match update {
            SessionUpdate::AgentMessageChunk(chunk) => block_text(&chunk.content)
                .map(DriverEvent::Text)
                .into_iter()
                .collect(),
            SessionUpdate::AgentThoughtChunk(chunk) => block_text(&chunk.content)
                .map(DriverEvent::Thinking)
                .into_iter()
                .collect(),
            SessionUpdate::ToolCall(call) => {
                let id = call.tool_call_id.to_string();
                let mut events = Vec::new();
                if self.started.insert(id.clone()) {
                    events.push(DriverEvent::ToolStart {
                        id: id.clone(),
                        name: call.name.clone().unwrap_or_else(|| call.title.clone()),
                        input: call
                            .raw_input
                            .clone()
                            .unwrap_or_else(|| json!({ "title": call.title })),
                    });
                }
                events.extend(self.finish(
                    &id,
                    call.status,
                    &call.content,
                    call.raw_output.as_ref(),
                ));
                events
            }
            SessionUpdate::ToolCallUpdate(update) => {
                let id = update.tool_call_id.to_string();
                let fields = update.fields;
                let mut events = Vec::new();
                if self.started.insert(id.clone()) {
                    events.push(DriverEvent::ToolStart {
                        id: id.clone(),
                        name: fields
                            .name
                            .clone()
                            .or_else(|| fields.title.clone())
                            .unwrap_or_else(|| "tool".into()),
                        input: fields.raw_input.clone().unwrap_or_else(|| json!({})),
                    });
                }
                if let Some(status) = fields.status {
                    events.extend(self.finish(
                        &id,
                        status,
                        fields.content.as_deref().unwrap_or_default(),
                        fields.raw_output.as_ref(),
                    ));
                }
                events
            }
            SessionUpdate::UsageUpdate(usage) => vec![DriverEvent::Usage {
                usage: None,
                context_tokens: Some(usage.used),
                context_window: Some(usage.size),
            }],
            SessionUpdate::Plan(plan) => vec![DriverEvent::Plan(
                plan.entries
                    .into_iter()
                    .map(|entry| PlanStep {
                        content: entry.content,
                        done: entry.status == PlanEntryStatus::Completed,
                        active: entry.status == PlanEntryStatus::InProgress,
                    })
                    .collect(),
            )],
            _ => Vec::new(),
        }
    }

    fn finish(
        &mut self,
        id: &str,
        status: ToolCallStatus,
        content: &[ToolCallContent],
        raw_output: Option<&Value>,
    ) -> Option<DriverEvent> {
        if !matches!(status, ToolCallStatus::Completed | ToolCallStatus::Failed)
            || !self.finished.insert(id.to_string())
        {
            return None;
        }
        let mut blocks = content.iter().filter_map(tool_content).collect::<Vec<_>>();
        if blocks.is_empty()
            && let Some(output) = raw_output
        {
            blocks.push(ContentBlock::Text {
                text: output
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| output.to_string()),
            });
        }
        Some(DriverEvent::ToolEnd {
            id: id.to_string(),
            content: blocks,
            is_error: status == ToolCallStatus::Failed,
        })
    }
}

fn block_text(block: &AcpBlock) -> Option<String> {
    match block {
        AcpBlock::Text(text) => Some(text.text.clone()),
        _ => None,
    }
}

fn tool_content(content: &ToolCallContent) -> Option<ContentBlock> {
    match content {
        ToolCallContent::Content(content) => match &content.content {
            AcpBlock::Text(text) => Some(ContentBlock::Text {
                text: text.text.clone(),
            }),
            AcpBlock::Image(image) => Some(ContentBlock::Image {
                data: image.data.clone(),
                mime_type: image.mime_type.clone(),
            }),
            _ => None,
        },
        ToolCallContent::Diff(diff) => Some(ContentBlock::Text {
            text: format!("Edited {}", diff.path.display()),
        }),
        ToolCallContent::Terminal(_) => Some(ContentBlock::Text {
            text: "[terminal output]".into(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(value: Value) -> SessionUpdate {
        serde_json::from_value(value).unwrap()
    }

    fn describe(events: Vec<DriverEvent>) -> Vec<String> {
        events
            .into_iter()
            .map(|event| match event {
                DriverEvent::Text(text) => format!("text:{text}"),
                DriverEvent::Thinking(text) => format!("thinking:{text}"),
                DriverEvent::ToolStart { id, name, input } => format!("start:{id}:{name}:{input}"),
                DriverEvent::ToolEnd {
                    id,
                    content,
                    is_error,
                } => {
                    format!("end:{id}:{is_error}:{content:?}")
                }
                DriverEvent::Plan(steps) => format!("plan:{}", steps.len()),
                other => format!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn session_updates_map_to_text_tools_and_plans() {
        let mut mapper = AcpMapper::default();
        let mut events = Vec::new();
        for value in [
            json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "think"}}),
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hi"}}),
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run ls", "kind": "execute", "status": "pending", "rawInput": {"command": "ls"}}),
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress"}),
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "a.txt"}}]}),
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}),
            json!({"sessionUpdate": "tool_call", "toolCallId": "t2", "title": "Edit", "name": "edit", "status": "failed", "content": [{"type": "diff", "path": "/w/a.rs", "newText": "x"}]}),
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t3", "title": "kordi/reflection", "status": "completed", "rawOutput": "saved"}),
            json!({"sessionUpdate": "plan", "entries": [{"content": "a", "priority": "high", "status": "completed"}]}),
            json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "ignored"}}),
        ] {
            events.extend(mapper.map(update(value)));
        }
        assert_eq!(
            describe(events),
            [
                "thinking:think",
                "text:Hi",
                r#"start:t1:Run ls:{"command":"ls"}"#,
                r#"end:t1:false:[Text { text: "a.txt" }]"#,
                r#"start:t2:edit:{"title":"Edit"}"#,
                r#"end:t2:true:[Text { text: "Edited /w/a.rs" }]"#,
                "start:t3:kordi/reflection:{}",
                r#"end:t3:false:[Text { text: "saved" }]"#,
                "plan:1",
            ]
        );
    }

    #[test]
    fn the_owners_answer_picks_the_agents_matching_option() {
        let options: Vec<PermissionOption> = serde_json::from_value(json!([
            {"optionId": "always", "name": "Always", "kind": "allow_always"},
            {"optionId": "once", "name": "Once", "kind": "allow_once"},
            {"optionId": "no", "name": "No", "kind": "reject_once"},
        ]))
        .unwrap();
        let selected = |outcome: RequestPermissionOutcome| match outcome {
            RequestPermissionOutcome::Selected(selected) => selected.option_id.to_string(),
            _ => "cancelled".into(),
        };
        assert_eq!(selected(permission_outcome(&options, true)), "once");
        assert_eq!(selected(permission_outcome(&options, false)), "no");
        assert_eq!(
            selected(permission_outcome(&options[..2], false)),
            "cancelled"
        );
    }
}
