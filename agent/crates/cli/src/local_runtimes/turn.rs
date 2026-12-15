//! One Kordi turn on a local agent CLI.
//!
//! The runtime runs the model loop with its own sign-in, model and tools.
//! Kordi gives it the turn's system prompt and conversation, serves Kordi's
//! own tools through a per-turn MCP server, answers its permission questions
//! with the owner's policy, and stores the turn in Kordi's transcript.

use anyhow::{Result, anyhow};
use chrono::Utc;
use kordi_core::types::{ContentBlock, EntryBase, EntryId, SessionEntry};
use kordi_hooks::Event;
use kordi_omp_runtime::ToolCall as HostToolCall;
use kordi_session::store;
use kordi_tools::{ExecutionPolicy, FileQueue, ToolApprovalRequest};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::agent_context::{self, Skill};
use super::catalog::{RuntimeProtocol, RuntimeSpec};
use super::discovery::find_runtime;
use super::events::{DriverEvent, PermissionAsk, Transcript, TurnStop};
use super::history::{self, native_session_entry};
use super::launch::{Access, LaunchRequest};
use super::mcp::{McpEndpoint, ToolHost, ToolOutput, mcp_content};
use super::{acp, claude, codex};
use crate::turn_runner::{self, TurnConfig, TurnEvent, get_leaf_raw};

/// Kordi tools a local runtime already has its own version of.
const NATIVE_TOOLS: &[&str] = &[
    "bash",
    "read",
    "write",
    "edit",
    "find",
    "grep",
    "ls",
    "update_plan",
    "web_search",
    "web_fetch",
];

/// The runtime could not start the turn: nothing ran and nothing was
/// stored, so another runtime can take the same request.
#[derive(Debug)]
pub(crate) struct StartFailure(pub String);

impl std::fmt::Display for StartFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StartFailure {}

pub(crate) fn runtime_event(
    spec: &RuntimeSpec,
    state: &'static str,
    detail: Option<String>,
) -> TurnEvent {
    TurnEvent::Runtime {
        id: spec.id.into(),
        label: spec.label.into(),
        state,
        detail,
    }
}

/// Closes a turn the way every engine does: the extensions hear the end, and
/// a stopped or failed turn leaves its note in the transcript, written as the
/// runtime's own so the next turn knows which runtime last answered.
pub(crate) async fn finish_turn(
    config: &TurnConfig,
    event_tx: &mpsc::UnboundedSender<TurnEvent>,
    result: &Result<()>,
    spec: &RuntimeSpec,
) {
    let mut model = config.model.clone();
    model.provider = spec.id.to_string();
    let _ = turn_runner::send_extension_event_safe(
        &config.extensions,
        Event::AgentEnd,
        event_tx,
        "AgentEnd",
    )
    .await;
    if let Err(error) = result {
        if config.cancel.is_cancelled() {
            let _ = turn_runner::append_assistant_cancelled_message(
                &config.conn,
                &config.session_id,
                &model,
            )
            .await;
        } else {
            let _ = turn_runner::append_assistant_error_message(
                &config.conn,
                &config.session_id,
                &model,
                &error.to_string(),
            )
            .await;
        }
        let _ = event_tx.send(TurnEvent::Error(error.to_string()));
    }
}

pub(crate) async fn run_turn_inner(
    config: &TurnConfig,
    event_tx: &mpsc::UnboundedSender<TurnEvent>,
    prompt: String,
    spec: &'static RuntimeSpec,
    model: Option<String>,
    restricted: bool,
) -> Result<()> {
    // Only Claude Code can run with its own tools turned off.
    if restricted && spec.protocol != RuntimeProtocol::ClaudeStreamJson {
        anyhow::bail!("{} cannot run with only Kordi's tools", spec.label);
    }
    let executable = find_runtime(spec)
        .ok_or_else(|| StartFailure(format!("{} is not installed", spec.label)))?;
    let mut instructions = config.system_prompt.clone();
    if let Some(hook) = turn_runner::send_extension_event_safe(
        &config.extensions,
        Event::BeforeAgentStart {
            prompt: prompt.clone(),
            system_prompt: instructions.clone(),
        },
        event_tx,
        "BeforeAgentStart",
    )
    .await
    {
        if let Some(updated) = hook.system_prompt {
            instructions = updated;
        }
        if let Some(message) = hook.message {
            turn_runner::append_custom_message(&config.conn, &config.session_id, message).await?;
        }
    }
    let cwd = config.tool_ctx.cwd.display().to_string();
    let prepared = {
        let conn = config.conn.lock().await;
        history::prepare(&conn, &config.session_id, spec.id, &cwd)?
    };
    let skills = agent_context::skills(&instructions);
    let prompt = agent_context::expand_skill_command(&prompt, &skills);
    let hooked = agent_context::context_hook_additions(config, event_tx).await;
    let prompt = [Some(prompt), prepared.trailing.clone(), hooked]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n");

    let tools = KordiTools::new(config, event_tx, skills);
    let instructions = agent_context::instructions(
        &instructions,
        spec,
        &config.tool_ctx.cwd,
        &tools.definitions,
    );
    let digest = agent_context::instructions_digest(&instructions);
    let instructions_changed =
        prepared.resume.is_some() && prepared.instructions_digest.as_deref() != Some(&digest);
    let endpoint = McpEndpoint::bind().await?;
    let request = LaunchRequest {
        spec,
        executable,
        cwd: config.tool_ctx.cwd.clone(),
        model,
        instructions,
        prompt,
        images: prepared.images,
        resume: prepared.resume,
        unseen: prepared.unseen,
        full: prepared.full,
        instructions_changed,
        mcp_url: endpoint.url.clone(),
        mcp_token: endpoint.token.clone(),
        access: if restricted {
            Access::KordiToolsOnly
        } else if config.tool_ctx.execution_policy == ExecutionPolicy::Yolo {
            Access::Full
        } else {
            Access::Project
        },
        cancel: config.cancel.child_token(),
    };
    let access = request.access;
    let (driver_tx, mut driver_rx) = mpsc::unbounded_channel();
    let driver = tokio::spawn(async move {
        match request.spec.protocol {
            RuntimeProtocol::ClaudeStreamJson => claude::run(request, driver_tx).await,
            RuntimeProtocol::CodexAppServer => codex::run(request, driver_tx).await,
            RuntimeProtocol::Acp => acp::run(request, driver_tx).await,
        }
    });

    let _ = event_tx.send(runtime_event(spec, "starting", None));
    let _ = event_tx.send(TurnEvent::Status(format!("Starting {}…", spec.label)));
    let _ = turn_runner::send_extension_event_safe(
        &config.extensions,
        Event::TurnStart { turn_index: 0 },
        event_tx,
        "TurnStart",
    )
    .await;
    let _ = event_tx.send(TurnEvent::TurnStart { turn_index: 0 });
    let stop = {
        let serve = endpoint.serve(&tools);
        tokio::pin!(serve);
        loop {
            tokio::select! {
                _ = &mut serve => {}
                event = driver_rx.recv() => match event {
                    None => break TurnStop::Failed(format!("{} stopped unexpectedly", spec.label)),
                    Some(DriverEvent::Finished(stop)) => break stop,
                    Some(DriverEvent::Permission(ask)) => tools.answer(ask, access, spec),
                    Some(DriverEvent::Limits(windows)) => {
                        let _ = super::usage::record_limits(spec.id, windows);
                    }
                    Some(event) => {
                        if matches!(event, DriverEvent::Session(_)) {
                            let _ = event_tx.send(runtime_event(spec, "working", None));
                        }
                        let live = lock(&tools.transcript).apply(event);
                        for event in live {
                            let _ = event_tx.send(event);
                        }
                    }
                },
            }
        }
    };
    drop(endpoint);
    let _ = driver.await;

    let transcript = std::mem::replace(&mut *lock(&tools.transcript), Transcript::new([]));
    if let TurnStop::Failed(reason) = &stop
        && transcript.native_session.is_none()
        && transcript.is_empty()
    {
        return Err(StartFailure(reason.clone()).into());
    }
    let text = transcript.final_text();
    persist(
        config,
        spec,
        &cwd,
        &digest,
        transcript,
        stop == TurnStop::Completed,
    )
    .await?;
    let _ = turn_runner::send_extension_event_safe(
        &config.extensions,
        Event::TurnEnd { turn_index: 0 },
        event_tx,
        "TurnEnd",
    )
    .await;
    let _ = event_tx.send(TurnEvent::TurnEnd);
    match stop {
        TurnStop::Completed => {
            let _ = event_tx.send(TurnEvent::Done { text });
            Ok(())
        }
        TurnStop::Cancelled => Err(anyhow!("{} stopped", spec.label)),
        TurnStop::Failed(message) => Err(anyhow!(message)),
    }
}

/// Stores the turn's steps, then the marker naming the runtime's session.
async fn persist(
    config: &TurnConfig,
    spec: &RuntimeSpec,
    cwd: &str,
    digest: &str,
    transcript: Transcript,
    completed: bool,
) -> Result<()> {
    let native_session = transcript.native_session.clone();
    let context = (transcript.context_tokens, transcript.context_window);
    let now_ms = Utc::now().timestamp_millis();
    let messages = transcript.into_messages(spec.id, completed, now_ms);
    let covered_until = messages
        .last()
        .map(history::timestamp)
        .unwrap_or(now_ms)
        .max(now_ms);
    let mut conn = config.conn.lock().await;
    let tx = conn.transaction()?;
    let mut parent_id = get_leaf_raw(&tx, &config.session_id);
    for message in messages {
        let id = EntryId::generate();
        let entry = SessionEntry::Message {
            base: EntryBase {
                id: id.clone(),
                parent_id,
                timestamp: Utc::now(),
            },
            message,
        };
        store::append_entry(&tx, &config.session_id, &entry)?;
        parent_id = Some(id);
    }
    if let Some(session) = native_session {
        let marker = native_session_entry(
            parent_id,
            spec.id,
            cwd,
            &session,
            covered_until,
            context,
            Some(digest),
        );
        store::append_entry(&tx, &config.session_id, &marker)?;
    }
    tx.commit()?;
    Ok(())
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Kordi's own tools, served to the runtime over MCP.
struct KordiTools<'a> {
    config: &'a TurnConfig,
    event_tx: &'a mpsc::UnboundedSender<TurnEvent>,
    file_queue: FileQueue,
    transcript: std::sync::Mutex<Transcript>,
    definitions: Vec<Value>,
    skills: Vec<Skill>,
}

impl<'a> KordiTools<'a> {
    fn new(
        config: &'a TurnConfig,
        event_tx: &'a mpsc::UnboundedSender<TurnEvent>,
        skills: Vec<Skill>,
    ) -> Self {
        let mut definitions =
            mcp_tool_definitions(&turn_runner::tool_availability::available_definitions(
                config.tool_registry.tool_defs(),
                &config.tool_ctx,
            ));
        definitions.extend(agent_context::read_skill_definition(&skills));
        let names = definitions
            .iter()
            .filter_map(|tool| tool.get("name").and_then(Value::as_str))
            .map(str::to_string)
            .collect::<Vec<_>>();
        Self {
            config,
            event_tx,
            file_queue: FileQueue::new(),
            transcript: std::sync::Mutex::new(Transcript::new(names)),
            definitions,
            skills,
        }
    }

    /// Answers a runtime's permission question with the owner's policy:
    /// Kordi's own tools apply their own checks; full access approves; a
    /// turn limited to Kordi's tools declines everything else; otherwise the
    /// owner is asked, and with no one to ask, it is declined.
    fn answer(&self, ask: PermissionAsk, access: Access, spec: &'static RuntimeSpec) {
        let PermissionAsk {
            tool_name,
            title,
            command,
            reason,
            reply,
        } = ask;
        if lock(&self.transcript).kordi_tool(&tool_name).is_some() || access == Access::Full {
            let _ = reply.send(true);
            return;
        }
        if access == Access::KordiToolsOnly {
            let _ = reply.send(false);
            return;
        }
        let Some(approve) = self.config.tool_ctx.request_approval.clone() else {
            let _ = reply.send(false);
            return;
        };
        let event_tx = self.event_tx.clone();
        let _ = event_tx.send(runtime_event(
            spec,
            "waiting_for_permission",
            Some(title.clone()),
        ));
        tokio::spawn(async move {
            let outcome = approve(ToolApprovalRequest {
                tool_name,
                title,
                command,
                reason,
            })
            .await;
            let _ = reply.send(outcome.approved());
            let _ = event_tx.send(runtime_event(spec, "working", None));
        });
    }
}

#[async_trait::async_trait]
impl ToolHost for KordiTools<'_> {
    fn tools(&self) -> Vec<Value> {
        self.definitions.clone()
    }

    async fn call(&self, name: &str, arguments: Value) -> ToolOutput {
        let id = format!("kordi-{}", uuid::Uuid::new_v4());
        let starts = lock(&self.transcript).host_tool_started(&id, name, &arguments);
        for event in starts {
            let _ = self.event_tx.send(event);
        }
        let result = match agent_context::read_skill(name, &arguments, &self.skills) {
            Some(result) => result,
            None => {
                turn_runner::execute_omp_tool_call(
                    self.config,
                    self.event_tx,
                    &self.file_queue,
                    HostToolCall {
                        call_id: id.clone(),
                        name: name.to_string(),
                        input: arguments,
                    },
                    self.config.cancel.child_token(),
                )
                .await
            }
        };
        let content = result
            .content
            .iter()
            .filter_map(|block| serde_json::from_value::<ContentBlock>(block.clone()).ok())
            .collect();
        lock(&self.transcript).host_tool_finished(
            &id,
            name,
            content,
            result.details.clone(),
            !result.ok,
        );
        ToolOutput {
            content: mcp_content(&result.content),
            is_error: !result.ok,
        }
    }
}

/// The turn's Kordi tools as MCP descriptors, without the ones the runtime
/// brings itself.
fn mcp_tool_definitions(definitions: &[Value]) -> Vec<Value> {
    definitions
        .iter()
        .filter_map(|definition| {
            let function = definition.get("function")?;
            let name = function.get("name")?.as_str()?;
            if NATIVE_TOOLS.contains(&name) {
                return None;
            }
            let mut schema = function
                .get("parameters")
                .cloned()
                .unwrap_or_else(|| json!({ "type": "object" }));
            if schema.get("type").is_none()
                && let Some(object) = schema.as_object_mut()
            {
                object.insert("type".into(), json!("object"));
            }
            Some(json!({
                "name": name,
                "description": function.get("description").cloned().unwrap_or(json!("")),
                "inputSchema": schema,
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests;
