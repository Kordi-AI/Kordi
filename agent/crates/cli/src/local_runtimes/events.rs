//! Runtime-neutral events from a local agent CLI, and how they become Kordi's
//! live turn events and stored transcript.
//!
//! Kordi's own tools reach a runtime through Kordi's MCP server. The server
//! runs them and reports them, so a runtime's own report of such a call is
//! dropped and each call appears once.

use std::collections::{HashMap, HashSet};

use kordi_core::types::{
    AgentMessage, AssistantContent, AssistantMessage, ContentBlock, StopReason, ToolResultMessage,
    Usage,
};
use tokio::sync::oneshot;

use crate::turn_runner::TurnEvent;

/// The MCP server name Kordi's tools are offered under.
pub(crate) const KORDI_MCP_SERVER: &str = "kordi";

#[derive(Debug)]
pub(crate) enum DriverEvent {
    /// The runtime's own id for the conversation, kept to resume it later.
    Session(String),
    Model(String),
    Text(String),
    Thinking(String),
    /// A tool call; MCP tools are named `mcp__<server>__<tool>`.
    ToolStart {
        id: String,
        name: String,
        input: serde_json::Value,
    },
    ToolOutput {
        id: String,
        chunk: String,
    },
    ToolEnd {
        id: String,
        content: Vec<ContentBlock>,
        is_error: bool,
    },
    Plan(Vec<PlanStep>),
    Status(String),
    /// Usage of the latest model request, and the context it filled.
    Usage {
        usage: Option<Usage>,
        context_tokens: Option<u64>,
        context_window: Option<u64>,
    },
    /// The runtime's account usage limits.
    Limits(Vec<super::usage::LimitWindow>),
    Permission(PermissionAsk),
    Finished(TurnStop),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanStep {
    pub content: String,
    pub done: bool,
    pub active: bool,
}

#[derive(Debug)]
pub(crate) struct PermissionAsk {
    pub tool_name: String,
    pub title: String,
    pub command: String,
    pub reason: String,
    pub reply: oneshot::Sender<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TurnStop {
    Completed,
    Cancelled,
    Failed(String),
}

#[derive(Default)]
struct Step {
    content: Vec<AssistantContent>,
    results: Vec<ToolResultMessage>,
    usage: Option<Usage>,
}

impl Step {
    fn has_tool_call(&self) -> bool {
        self.content
            .iter()
            .any(|content| matches!(content, AssistantContent::ToolCall { .. }))
    }

    fn calls(&self, id: &str) -> bool {
        self.content.iter().any(
            |content| matches!(content, AssistantContent::ToolCall { id: call, .. } if call == id),
        )
    }

    fn resolved(&self, id: &str) -> bool {
        self.results.iter().any(|result| result.tool_call_id == id)
    }
}

pub(crate) struct Transcript {
    kordi_tools: HashSet<String>,
    steps: Vec<Step>,
    tool_names: HashMap<String, String>,
    suppressed: HashSet<String>,
    in_text: bool,
    pub(crate) model: Option<String>,
    pub(crate) native_session: Option<String>,
    /// The context the last request filled, and the model's context window.
    pub(crate) context_tokens: Option<u64>,
    pub(crate) context_window: Option<u64>,
}

impl Transcript {
    pub(crate) fn new(kordi_tools: impl IntoIterator<Item = String>) -> Self {
        Self {
            kordi_tools: kordi_tools.into_iter().collect(),
            steps: Vec::new(),
            tool_names: HashMap::new(),
            suppressed: HashSet::new(),
            in_text: false,
            model: None,
            native_session: None,
            context_tokens: None,
            context_window: None,
        }
    }

    /// Records a content event and returns the live events it produces.
    /// Permission requests and the end of the turn belong to the caller.
    pub(crate) fn apply(&mut self, event: DriverEvent) -> Vec<TurnEvent> {
        match event {
            DriverEvent::Session(id) => {
                self.native_session = Some(id);
                Vec::new()
            }
            DriverEvent::Model(model) => {
                self.model = Some(model);
                Vec::new()
            }
            DriverEvent::Text(text) => self.text(text),
            DriverEvent::Thinking(text) => self.thinking(text),
            DriverEvent::ToolStart { id, name, input } => self.tool_start(id, name, input),
            DriverEvent::ToolOutput { id, chunk } => {
                if self.suppressed.contains(&id) || chunk.is_empty() {
                    Vec::new()
                } else {
                    vec![TurnEvent::ToolOutputDelta { id, chunk }]
                }
            }
            DriverEvent::ToolEnd {
                id,
                content,
                is_error,
            } => self.tool_end(id, content, is_error),
            DriverEvent::Plan(steps) => plan_status(&steps)
                .map(TurnEvent::Status)
                .into_iter()
                .collect(),
            DriverEvent::Status(status) => vec![TurnEvent::Status(status)],
            DriverEvent::Usage {
                usage,
                context_tokens,
                context_window,
            } => {
                if let (Some(usage), Some(step)) = (usage, self.steps.last_mut()) {
                    step.usage = Some(usage);
                }
                self.context_tokens = context_tokens.or(self.context_tokens);
                self.context_window = context_window.or(self.context_window);
                Vec::new()
            }
            DriverEvent::Limits(_) | DriverEvent::Permission(_) | DriverEvent::Finished(_) => {
                Vec::new()
            }
        }
    }

    fn text(&mut self, text: String) -> Vec<TurnEvent> {
        if text.is_empty() {
            return Vec::new();
        }
        let step = self.step_for_output();
        match step.content.last_mut() {
            Some(AssistantContent::Text { text: last }) => last.push_str(&text),
            _ => step
                .content
                .push(AssistantContent::Text { text: text.clone() }),
        }
        let mut events = Vec::with_capacity(2);
        if !self.in_text {
            self.in_text = true;
            events.push(TurnEvent::TextStart);
        }
        events.push(TurnEvent::TextDelta(text));
        events
    }

    fn thinking(&mut self, text: String) -> Vec<TurnEvent> {
        if text.is_empty() {
            return Vec::new();
        }
        let step = self.step_for_output();
        match step.content.last_mut() {
            Some(AssistantContent::Thinking { thinking }) => thinking.push_str(&text),
            _ => step.content.push(AssistantContent::Thinking {
                thinking: text.clone(),
            }),
        }
        vec![TurnEvent::ThinkingDelta(text)]
    }

    fn tool_start(&mut self, id: String, name: String, input: serde_json::Value) -> Vec<TurnEvent> {
        if self.kordi_tool(&name).is_some() {
            self.suppressed.insert(id);
            return Vec::new();
        }
        if self.tool_names.contains_key(&id) {
            return Vec::new();
        }
        self.push_call(&id, &name, input.clone());
        vec![
            TurnEvent::ToolCallStart {
                id: id.clone(),
                name,
            },
            TurnEvent::ToolCallDelta {
                id: id.clone(),
                args: input.to_string(),
            },
            TurnEvent::ToolExecuting { id },
        ]
    }

    fn tool_end(
        &mut self,
        id: String,
        content: Vec<ContentBlock>,
        is_error: bool,
    ) -> Vec<TurnEvent> {
        if self.suppressed.contains(&id) {
            return Vec::new();
        }
        let mut events = Vec::new();
        if !self.tool_names.contains_key(&id) {
            events.extend(self.tool_start(id.clone(), "tool".into(), serde_json::json!({})));
        }
        let name = self.tool_names[&id].clone();
        if !self.record_result(&id, &name, content.clone(), None, is_error) {
            return events;
        }
        events.push(TurnEvent::ToolResult {
            id,
            name,
            content,
            details: None,
            artifact_path: None,
            is_error,
        });
        events
    }

    /// Records a call Kordi's MCP server is about to run, and returns its start.
    pub(crate) fn host_tool_started(
        &mut self,
        id: &str,
        name: &str,
        input: &serde_json::Value,
    ) -> Vec<TurnEvent> {
        self.push_call(id, name, input.clone());
        vec![
            TurnEvent::ToolCallStart {
                id: id.to_string(),
                name: name.to_string(),
            },
            TurnEvent::ToolCallDelta {
                id: id.to_string(),
                args: input.to_string(),
            },
        ]
    }

    /// Records the result of a call Kordi's MCP server ran; its live result
    /// event has already been sent by the shared tool path.
    pub(crate) fn host_tool_finished(
        &mut self,
        id: &str,
        name: &str,
        content: Vec<ContentBlock>,
        details: Option<serde_json::Value>,
        is_error: bool,
    ) {
        self.record_result(id, name, content, details, is_error);
    }

    fn push_call(&mut self, id: &str, name: &str, input: serde_json::Value) {
        self.in_text = false;
        self.tool_names.insert(id.to_string(), name.to_string());
        if self.steps.is_empty() {
            self.steps.push(Step::default());
        }
        let step = self.steps.last_mut().expect("a step exists");
        step.content.push(AssistantContent::ToolCall {
            id: id.to_string(),
            name: name.to_string(),
            arguments: input,
        });
    }

    fn record_result(
        &mut self,
        id: &str,
        name: &str,
        content: Vec<ContentBlock>,
        details: Option<serde_json::Value>,
        is_error: bool,
    ) -> bool {
        let Some(step) = self.steps.iter_mut().rev().find(|step| step.calls(id)) else {
            return false;
        };
        if step.resolved(id) {
            return false;
        }
        step.results.push(ToolResultMessage {
            tool_call_id: id.to_string(),
            tool_name: name.to_string(),
            content,
            details,
            is_error,
            timestamp: 0,
        });
        true
    }

    /// Output after a tool call starts the next model step.
    fn step_for_output(&mut self) -> &mut Step {
        if self.steps.last().is_none_or(Step::has_tool_call) {
            self.steps.push(Step::default());
        }
        self.steps.last_mut().expect("a step exists")
    }

    /// The Kordi tool a runtime's tool name refers to, if any.
    pub(crate) fn kordi_tool(&self, reported: &str) -> Option<&str> {
        kordi_tool_in(&self.kordi_tools, reported)
    }

    /// Whether the runtime produced nothing at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The reply text: the text of the last step that wrote any.
    pub(crate) fn final_text(&self) -> String {
        self.steps
            .iter()
            .rev()
            .find_map(|step| {
                let text = step
                    .content
                    .iter()
                    .filter_map(|content| match content {
                        AssistantContent::Text { text } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n");
                (!text.trim().is_empty()).then_some(text)
            })
            .unwrap_or_default()
    }

    /// The turn as stored Kordi messages. A call that never finished is
    /// closed with an error result, so the history stays valid for any
    /// engine that later reads it. A turn that did not complete gets its
    /// closing error or cancellation message from the caller.
    pub(crate) fn into_messages(
        mut self,
        provider: &str,
        completed: bool,
        now_ms: i64,
    ) -> Vec<AgentMessage> {
        let model = self.model.clone().unwrap_or_else(|| "default".into());
        let mut messages = Vec::new();
        for step in &mut self.steps {
            let unresolved = step
                .content
                .iter()
                .filter_map(|content| match content {
                    AssistantContent::ToolCall { id, name, .. } if !step.resolved(id) => {
                        Some((id.clone(), name.clone()))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            for (id, name) in unresolved {
                step.results.push(ToolResultMessage {
                    tool_call_id: id,
                    tool_name: name,
                    content: vec![ContentBlock::Text {
                        text: "The tool call did not finish.".into(),
                    }],
                    details: None,
                    is_error: true,
                    timestamp: 0,
                });
            }
            messages.push(AgentMessage::Assistant(AssistantMessage {
                stop_reason: if step.has_tool_call() {
                    StopReason::ToolUse
                } else {
                    StopReason::Stop
                },
                content: std::mem::take(&mut step.content),
                provider: provider.to_string(),
                model: model.clone(),
                usage: step.usage.take().unwrap_or_default(),
                error_message: None,
                timestamp: 0,
            }));
            messages.extend(
                std::mem::take(&mut step.results)
                    .into_iter()
                    .map(AgentMessage::ToolResult),
            );
        }
        if messages.is_empty() && completed {
            messages.push(AgentMessage::Assistant(AssistantMessage {
                content: Vec::new(),
                provider: provider.to_string(),
                model,
                usage: Usage::default(),
                stop_reason: StopReason::Stop,
                error_message: None,
                timestamp: 0,
            }));
        }
        // Distinct, ordered timestamps keep each message's identity stable.
        for (offset, message) in messages.iter_mut().enumerate() {
            let timestamp = now_ms + offset as i64;
            match message {
                AgentMessage::Assistant(message) => message.timestamp = timestamp,
                AgentMessage::ToolResult(message) => message.timestamp = timestamp,
                _ => {}
            }
        }
        messages
    }
}

mod names;
use names::{kordi_tool_in, plan_status};

#[cfg(test)]
mod tests;
