//! Kordi's agent on top of whichever CLI runs a turn: the same identity,
//! instructions, skills and tools on every runtime.
//!
//! A CLI keeps its own system prompt for using its tools. Kordi's text comes
//! after it, so it starts with a short identity block, drops the guide to
//! Kordi's built-in tool names (the CLI has its own tools), lists Kordi's
//! MCP tools instead, and leaves out project instruction files the CLI
//! already reads itself.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use kordi_core::types::AgentMessage;
use kordi_hooks::Event;
use kordi_hooks::events::ContextEvent;
use kordi_omp_runtime::ToolResult;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::catalog::{RuntimeProtocol, RuntimeSpec};
use crate::turn_runner::{self, TurnConfig, TurnEvent};

/// The same on every runtime: who the agent is comes from Kordi.
const IDENTITY: &str = "<kordi-agent>\nYou are the agent described in the Kordi instructions below, working inside Kordi through an agent CLI. Where the CLI's defaults about who you are or how to behave differ, Kordi's instructions apply. Kordi's own tools, such as memory, chats, people and scheduling, come from the MCP server named `kordi`.\n</kordi-agent>";
const TOOL_GUIDE_HEADING: &str = "## Available tools";
const DESCRIPTION_LIMIT_CHARS: usize = 160;
const SKILL_LIMIT_BYTES: u64 = 256 * 1024;
pub(crate) const READ_SKILL: &str = "read_skill";

/// Kordi's instructions for a CLI turn.
pub(crate) fn instructions(
    system_prompt: &str,
    spec: &RuntimeSpec,
    cwd: &Path,
    kordi_tools: &[Value],
) -> String {
    let text = strip_tool_guides(system_prompt);
    let text = strip_project_files(&text, own_project_file(spec), cwd);
    let tools = kordi_tool_section(kordi_tools);
    format!("{IDENTITY}\n\n{}{tools}", text.trim())
}

/// A stable digest of the instructions, so a resumed session that saw
/// other instructions gets the new ones.
pub(crate) fn instructions_digest(instructions: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instructions.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Removes every "Available tools" section, which names Kordi's built-in
/// tools. A section ends at the next heading, a tagged block, the
/// "Guidelines:" paragraph, or the end.
fn strip_tool_guides(text: &str) -> String {
    let mut kept = Vec::new();
    let mut skipping = false;
    for line in text.split('\n') {
        if line.trim_end() == TOOL_GUIDE_HEADING {
            skipping = true;
            continue;
        }
        if skipping
            && (line.starts_with("## ") || line.starts_with('<') || line.starts_with("Guidelines:"))
        {
            skipping = false;
        }
        if !skipping {
            kept.push(line);
        }
    }
    let mut text = kept.join("\n");
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    text
}

/// The project instruction file a CLI reads on its own.
fn own_project_file(spec: &RuntimeSpec) -> Option<&'static str> {
    match spec.protocol {
        RuntimeProtocol::ClaudeStreamJson => Some("CLAUDE.md"),
        RuntimeProtocol::CodexAppServer => Some("AGENTS.md"),
        RuntimeProtocol::Acp => None,
    }
}

/// Leaves out the project files Kordi included (one per folder from `cwd` up
/// to the repository root: AGENTS.md, else CLAUDE.md) that the CLI reads
/// itself. A file that changed since the prompt was built is kept.
fn strip_project_files(text: &str, own_file: Option<&str>, cwd: &Path) -> String {
    let Some(own_file) = own_file else {
        return text.to_string();
    };
    let mut text = text.to_string();
    let mut dir = cwd.to_path_buf();
    loop {
        let included = ["AGENTS.md", "CLAUDE.md"]
            .into_iter()
            .map(|name| dir.join(name))
            .find(|path| path.exists());
        if let Some(path) = included.filter(|path| path.ends_with(own_file))
            && let Ok(content) = std::fs::read_to_string(&path)
            && !content.trim().is_empty()
        {
            for form in [
                format!("\n\n---\n\n{content}"),
                format!("{content}\n\n---\n\n"),
                content.clone(),
            ] {
                if text.contains(&form) {
                    text = text.replacen(&form, "", 1);
                    break;
                }
            }
        }
        if dir.join(".git").exists() || !dir.pop() {
            break;
        }
    }
    text
}

fn kordi_tool_section(tools: &[Value]) -> String {
    let lines = tools
        .iter()
        .filter_map(|tool| {
            let name = tool.get("name")?.as_str()?;
            let description = tool
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let first = description.split("\n\n").next().unwrap_or_default().trim();
            let first = match first.char_indices().nth(DESCRIPTION_LIMIT_CHARS) {
                Some((end, _)) => format!("{}…", &first[..end]),
                None => first.to_string(),
            };
            Some(match first.is_empty() {
                true => format!("- {name}"),
                false => format!("- {name}: {}", first.replace('\n', " ")),
            })
        })
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\n\n## Kordi tools\nUse your own tools for files, the shell and the web. Kordi's tools come from the MCP server named `kordi`:\n{}",
        lines.join("\n")
    )
}

/// What the turn's `context` hooks add to the conversation, as text for the
/// prompt. For Kordi's own runtime a hook replaces the message list; a CLI
/// keeps its own session, so only the messages a hook adds are passed on.
pub(crate) async fn context_hook_additions(
    config: &TurnConfig,
    event_tx: &mpsc::UnboundedSender<TurnEvent>,
) -> Option<String> {
    let messages = {
        let conn = config.conn.lock().await;
        let path = kordi_session::tree::active_path(&conn, &config.session_id).ok()?;
        kordi_session::context::build_context_from_path(&path)
            .ok()?
            .messages
    };
    let hook = turn_runner::send_extension_event_safe(
        &config.extensions,
        Event::Context(ContextEvent::new(messages.clone())),
        event_tx,
        "Context",
    )
    .await?;
    let added = added_messages(&messages, hook.messages?);
    let text = super::history::render(added.iter())?;
    Some(format!("<kordi-context>\n{text}\n</kordi-context>"))
}

/// The messages in a hook's replacement list that were not in the original.
fn added_messages(original: &[AgentMessage], replacement: Vec<Value>) -> Vec<AgentMessage> {
    let original = original
        .iter()
        .filter_map(|message| serde_json::to_value(message).ok())
        .collect::<Vec<_>>();
    replacement
        .into_iter()
        .filter(|message| !original.contains(message))
        .filter_map(|message| serde_json::from_value::<AgentMessage>(message).ok())
        .collect()
}

/// One of Kordi's skills, listed in the instructions by name and file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Skill {
    pub name: String,
    pub location: PathBuf,
}

/// The skills listed in Kordi's `<available_skills>` block.
pub(crate) fn skills(system_prompt: &str) -> Vec<Skill> {
    let Some(start) = system_prompt.find("<available_skills>") else {
        return Vec::new();
    };
    let end = system_prompt[start..]
        .find("</available_skills>")
        .map_or(system_prompt.len(), |end| start + end);
    system_prompt[start..end]
        .split("<skill>")
        .skip(1)
        .filter_map(|block| {
            Some(Skill {
                name: tag(block, "name")?.to_string(),
                location: PathBuf::from(tag(block, "location")?),
            })
        })
        .collect()
}

fn tag<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&format!("</{name}>"))? + start;
    Some(block[start..end].trim()).filter(|value| !value.is_empty())
}

fn read(skill: &Skill) -> Option<String> {
    let metadata = std::fs::metadata(&skill.location).ok()?;
    if !metadata.is_file() || metadata.len() > SKILL_LIMIT_BYTES {
        return None;
    }
    std::fs::read_to_string(&skill.location).ok()
}

/// A `/skill:name args` request becomes the skill's text, as Kordi's own
/// runtime would send it; anything else is unchanged.
pub(crate) fn expand_skill_command(prompt: &str, skills: &[Skill]) -> String {
    let Some(rest) = prompt.trim_start().strip_prefix("/skill:") else {
        return prompt.to_string();
    };
    let (name, args) = match rest.split_once(char::is_whitespace) {
        Some((name, args)) => (name, Some(args.trim()).filter(|args| !args.is_empty())),
        None => (rest.trim(), None),
    };
    let Some(content) = skills
        .iter()
        .find(|skill| skill.name == name)
        .and_then(read)
    else {
        return prompt.to_string();
    };
    match args {
        Some(args) => format!("{}\n\nUser: {args}", content.trim_end()),
        None => content,
    }
}

/// The `read_skill` tool Kordi's MCP server offers when there are skills.
pub(crate) fn read_skill_definition(skills: &[Skill]) -> Option<Value> {
    if skills.is_empty() {
        return None;
    }
    let names = skills
        .iter()
        .map(|skill| skill.name.as_str())
        .collect::<Vec<_>>();
    Some(json!({
        "name": READ_SKILL,
        "description": format!("Read one of Kordi's skills by name. Skills: {}.", names.join(", ")),
        "inputSchema": {
            "type": "object",
            "properties": { "name": { "type": "string", "enum": names } },
            "required": ["name"],
        },
    }))
}

/// Runs `read_skill`; `None` for any other tool.
pub(crate) fn read_skill(name: &str, arguments: &Value, skills: &[Skill]) -> Option<ToolResult> {
    if name != READ_SKILL || skills.is_empty() {
        return None;
    }
    let wanted = arguments
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (ok, text) = match skills.iter().find(|skill| skill.name == wanted) {
        None => (false, format!("No skill named `{wanted}`")),
        Some(skill) => match read(skill) {
            Some(content) => (true, content),
            None => (false, format!("The skill `{wanted}` could not be read")),
        },
    };
    Some(ToolResult {
        ok,
        content: vec![json!({ "type": "text", "text": text })],
        details: None,
    })
}

#[cfg(test)]
mod tests;
