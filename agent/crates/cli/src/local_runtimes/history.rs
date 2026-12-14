//! What a local runtime needs from Kordi's transcript, and how Kordi
//! remembers the runtime's own conversation.
//!
//! After each turn Kordi stores a marker naming the runtime's native session
//! for this folder. The next turn resumes that session and replays only the
//! messages it has not seen, such as replies from another runtime. Without a
//! usable session the runtime starts fresh with the whole conversation as text.

use anyhow::{Result, anyhow};
use chrono::Utc;
use kordi_core::types::{
    AgentMessage, AssistantContent, ContentBlock, EntryBase, EntryId, SessionEntry,
};
use kordi_session::{context, store, tree};

pub(crate) const NATIVE_SESSION_ENTRY: &str = "local_runtime_session";
/// A note in the chat about the runtime itself, such as a fallback or a
/// switch. It is shown to people and never sent to a runtime.
pub(crate) const RUNTIME_NOTICE: &str = "runtime_notice";
const REPLAY_LIMIT_CHARS: usize = 48_000;
const TOOL_TEXT_LIMIT_CHARS: usize = 600;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct PreparedPrompt {
    /// The runtime's session to resume, if this folder has one.
    pub resume: Option<String>,
    /// Messages the resumed session has not seen.
    pub unseen: Option<String>,
    /// The whole earlier conversation, for a fresh session.
    pub full: Option<String>,
    /// Context stored with the request, such as attachment notes.
    pub trailing: Option<String>,
    pub images: Vec<(String, String)>,
}

pub(crate) fn prepare(
    conn: &rusqlite::Connection,
    session_id: &str,
    runtime: &str,
    cwd: &str,
) -> Result<PreparedPrompt> {
    let path = tree::active_path(conn, session_id)?;
    let marker = path
        .iter()
        .rev()
        .find_map(|row| match store::parse_entry(row).ok()? {
            SessionEntry::Custom {
                custom_type,
                data: Some(data),
                ..
            } if custom_type == NATIVE_SESSION_ENTRY
                && data.get("runtime").and_then(|value| value.as_str()) == Some(runtime)
                && data.get("cwd").and_then(|value| value.as_str()) == Some(cwd) =>
            {
                Some((
                    data.get("sessionId")?.as_str()?.to_string(),
                    data.get("coveredUntilMs")
                        .and_then(|value| value.as_i64())
                        .unwrap_or(i64::MAX),
                ))
            }
            _ => None,
        });
    let messages = context::build_context_from_path(&path)?.messages;
    let prompt_index = messages
        .iter()
        .rposition(|message| matches!(message, AgentMessage::User(_)))
        .ok_or_else(|| anyhow!("The turn has no stored request"))?;
    let images = match &messages[prompt_index] {
        AgentMessage::User(user) => user
            .content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Image { data, mime_type } => Some((data.clone(), mime_type.clone())),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let trailing = non_empty(
        messages[prompt_index + 1..]
            .iter()
            .filter_map(|message| match message {
                AgentMessage::Custom(custom) if custom.custom_type != RUNTIME_NOTICE => {
                    Some(blocks_text(&custom.content))
                }
                _ => None,
            })
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
    );
    let earlier = &messages[..prompt_index];
    let full = render(earlier.iter());
    let (resume, unseen) = match marker {
        Some((session, covered_until)) => (
            Some(session),
            render(
                earlier
                    .iter()
                    .filter(|message| timestamp(message) > covered_until),
            ),
        ),
        None => (None, None),
    };
    Ok(PreparedPrompt {
        resume,
        unseen,
        full,
        trailing,
        images,
    })
}

/// The marker entry recording the runtime's session after a turn.
pub(crate) fn native_session_entry(
    parent_id: Option<EntryId>,
    runtime: &str,
    cwd: &str,
    session: &str,
    covered_until_ms: i64,
    context: (Option<u64>, Option<u64>),
) -> SessionEntry {
    SessionEntry::Custom {
        base: EntryBase {
            id: EntryId::generate(),
            parent_id,
            timestamp: Utc::now(),
        },
        custom_type: NATIVE_SESSION_ENTRY.to_string(),
        data: Some(serde_json::json!({
            "runtime": runtime,
            "cwd": cwd,
            "sessionId": session,
            "coveredUntilMs": covered_until_ms,
            "contextTokens": context.0,
            "contextWindow": context.1,
        })),
    }
}

/// The context a local runtime's last reply left, as tokens used of its
/// context window. `None` when another runtime wrote the latest reply or the
/// runtime reported neither.
#[allow(dead_code, reason = "the desktop context ring reads it")]
pub(crate) fn runtime_context(conn: &rusqlite::Connection, session_id: &str) -> Option<(u64, u64)> {
    let path = tree::active_path(conn, session_id).ok()?;
    for row in path.iter().rev() {
        match store::parse_entry(row).ok()? {
            SessionEntry::Custom {
                custom_type,
                data: Some(data),
                ..
            } if custom_type == NATIVE_SESSION_ENTRY => {
                let number = |key: &str| data.get(key).and_then(serde_json::Value::as_u64);
                return Some((number("contextTokens")?, number("contextWindow")?));
            }
            // A local turn's closing error note sits after its marker.
            SessionEntry::Message {
                message: AgentMessage::Assistant(reply),
                ..
            } if super::catalog::spec(&reply.provider).is_none() => return None,
            _ => {}
        }
    }
    None
}

/// A visible note about the runtime, stored after the request.
pub(crate) fn notice_entry(parent_id: Option<EntryId>, text: &str) -> SessionEntry {
    SessionEntry::CustomMessage {
        base: EntryBase {
            id: EntryId::generate(),
            parent_id,
            timestamp: Utc::now(),
        },
        custom_type: RUNTIME_NOTICE.to_string(),
        content: vec![ContentBlock::Text { text: text.into() }],
        display: true,
        details: None,
    }
}

/// The runtime that wrote the chat's last reply: a local CLI's id, or the
/// built-in runtime's. `None` before the first reply.
pub(crate) fn last_runtime(
    conn: &rusqlite::Connection,
    session_id: &str,
) -> Result<Option<String>> {
    let path = tree::active_path(conn, session_id)?;
    Ok(context::build_context_from_path(&path)?
        .messages
        .iter()
        .rev()
        .find_map(|message| match message {
            AgentMessage::Assistant(reply) => Some(
                super::catalog::spec(&reply.provider)
                    .map(|spec| spec.id)
                    .unwrap_or(super::selection::BUILT_IN_RUNTIME)
                    .to_string(),
            ),
            _ => None,
        }))
}

/// The text a prompt carries for earlier messages.
pub(crate) fn replay_block(text: &str) -> String {
    format!(
        "<earlier-conversation>\nThe conversation so far in this Kordi chat, for context. Earlier tool results are shortened.\n\n{text}\n</earlier-conversation>"
    )
}

fn render<'a>(messages: impl Iterator<Item = &'a AgentMessage>) -> Option<String> {
    let lines = messages.filter_map(render_message).collect::<Vec<_>>();
    let mut text = lines.join("\n\n");
    if text.chars().count() > REPLAY_LIMIT_CHARS {
        let skip = text.chars().count() - REPLAY_LIMIT_CHARS;
        text = format!(
            "[Older messages omitted]\n\n{}",
            text.chars().skip(skip).collect::<String>()
        );
    }
    non_empty(text)
}

fn render_message(message: &AgentMessage) -> Option<String> {
    let text = match message {
        AgentMessage::User(user) => format!("User: {}", blocks_text(&user.content)),
        AgentMessage::Assistant(assistant) => {
            let parts = assistant
                .content
                .iter()
                .filter_map(|content| match content {
                    AssistantContent::Text { text } => non_empty(text.trim().to_string()),
                    AssistantContent::ToolCall {
                        name, arguments, ..
                    } => Some(format!(
                        "[Called {name} {}]",
                        shorten(&arguments.to_string())
                    )),
                    AssistantContent::Thinking { .. } => None,
                })
                .collect::<Vec<_>>();
            if parts.is_empty() {
                return None;
            }
            format!("Assistant: {}", parts.join("\n"))
        }
        AgentMessage::ToolResult(result) => format!(
            "[{} result{}: {}]",
            result.tool_name,
            if result.is_error { " (error)" } else { "" },
            shorten(&blocks_text(&result.content))
        ),
        AgentMessage::BashExecution(bash) => {
            format!("[Shell: {} → {}]", bash.command, shorten(&bash.output))
        }
        AgentMessage::Custom(custom) if custom.display && custom.custom_type != RUNTIME_NOTICE => {
            blocks_text(&custom.content)
        }
        AgentMessage::Custom(_) => return None,
        AgentMessage::BranchSummary(summary) => format!("Summary: {}", summary.summary),
        AgentMessage::CompactionSummary(summary) => format!("Summary: {}", summary.summary),
    };
    non_empty(text.trim().to_string())
}

fn blocks_text(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .map(|block| match block {
            ContentBlock::Text { text } => text.as_str(),
            ContentBlock::Image { .. } => "[image]",
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn shorten(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= TOOL_TEXT_LIMIT_CHARS {
        return text.to_string();
    }
    format!(
        "{}…",
        text.chars().take(TOOL_TEXT_LIMIT_CHARS).collect::<String>()
    )
}

fn non_empty(text: String) -> Option<String> {
    (!text.trim().is_empty()).then_some(text)
}

pub(crate) fn timestamp(message: &AgentMessage) -> i64 {
    match message {
        AgentMessage::User(value) => value.timestamp,
        AgentMessage::Assistant(value) => value.timestamp,
        AgentMessage::ToolResult(value) => value.timestamp,
        AgentMessage::BashExecution(value) => value.timestamp,
        AgentMessage::Custom(value) => value.timestamp,
        AgentMessage::BranchSummary(value) => value.timestamp,
        AgentMessage::CompactionSummary(value) => value.timestamp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kordi_core::types::{AssistantMessage, CustomMessage, StopReason, Usage, UserMessage};

    struct Session {
        conn: rusqlite::Connection,
        id: String,
        clock: i64,
    }

    impl Session {
        fn new() -> Self {
            let conn = store::open_memory().unwrap();
            let id = store::create_session(&conn, "/work").unwrap();
            Self {
                conn,
                id,
                clock: 1_000,
            }
        }

        fn append(&mut self, entry: SessionEntry) {
            store::append_entry(&self.conn, &self.id, &entry).unwrap();
        }

        fn base(&mut self) -> EntryBase {
            self.clock += 10;
            EntryBase {
                id: EntryId::generate(),
                parent_id: crate::turn_runner::get_leaf_raw(&self.conn, &self.id),
                timestamp: chrono::DateTime::from_timestamp_millis(self.clock).unwrap(),
            }
        }

        fn user(&mut self, text: &str) {
            let base = self.base();
            let timestamp = self.clock;
            self.append(SessionEntry::Message {
                base,
                message: AgentMessage::User(UserMessage {
                    content: vec![ContentBlock::Text { text: text.into() }],
                    timestamp,
                }),
            });
        }

        fn assistant(&mut self, text: &str) -> i64 {
            let base = self.base();
            let timestamp = self.clock;
            self.append(SessionEntry::Message {
                base,
                message: AgentMessage::Assistant(AssistantMessage {
                    content: vec![AssistantContent::Text { text: text.into() }],
                    provider: "p".into(),
                    model: "m".into(),
                    usage: Usage::default(),
                    stop_reason: StopReason::Stop,
                    error_message: None,
                    timestamp,
                }),
            });
            timestamp
        }

        fn marker(&mut self, runtime: &str, cwd: &str, session: &str, covered: i64) {
            let parent = crate::turn_runner::get_leaf_raw(&self.conn, &self.id);
            self.append(native_session_entry(
                parent,
                runtime,
                cwd,
                session,
                covered,
                (Some(1_200), Some(200_000)),
            ));
        }

        fn attachment_note(&mut self, text: &str) {
            let base = self.base();
            self.append(SessionEntry::CustomMessage {
                base,
                custom_type: "attachment_context".into(),
                content: vec![ContentBlock::Text { text: text.into() }],
                display: false,
                details: None,
            });
        }

        fn prepare(&self, runtime: &str, cwd: &str) -> PreparedPrompt {
            prepare(&self.conn, &self.id, runtime, cwd).unwrap()
        }
    }

    #[test]
    fn a_first_turn_has_nothing_to_resume_or_replay() {
        let mut session = Session::new();
        session.user("hello");
        assert_eq!(
            session.prepare("claude", "/work"),
            PreparedPrompt::default()
        );
    }

    #[test]
    fn a_resumed_session_replays_only_replies_it_has_not_seen() {
        let mut session = Session::new();
        session.user("first question");
        let covered = session.assistant("claude answer");
        session.marker("claude", "/work", "native-1", covered);
        session.user("second question");
        session.assistant("codex answer");
        session.user("third question");
        session.attachment_note("Attached: notes.txt");

        let prepared = session.prepare("claude", "/work");
        assert_eq!(prepared.resume.as_deref(), Some("native-1"));
        assert_eq!(
            prepared.unseen.as_deref(),
            Some("User: second question\n\nAssistant: codex answer")
        );
        let full = prepared.full.unwrap();
        assert!(full.starts_with("User: first question\n\nAssistant: claude answer"));
        assert!(!full.contains("third question"));
        assert_eq!(prepared.trailing.as_deref(), Some("Attached: notes.txt"));

        let other_folder = session.prepare("claude", "/elsewhere");
        assert_eq!(other_folder.resume, None);
        let other_runtime = session.prepare("codex", "/work");
        assert_eq!(other_runtime.resume, None);
        assert!(other_runtime.full.is_some());
    }

    #[test]
    fn a_session_that_answered_last_replays_nothing() {
        let mut session = Session::new();
        session.user("q");
        let covered = session.assistant("a");
        session.marker("codex", "/work", "thread-9", covered);
        session.user("next");
        let prepared = session.prepare("codex", "/work");
        assert_eq!(prepared.resume.as_deref(), Some("thread-9"));
        assert_eq!(prepared.unseen, None);
    }

    #[test]
    fn a_long_conversation_keeps_its_newest_part() {
        let long = "x".repeat(REPLAY_LIMIT_CHARS);
        let messages = [
            AgentMessage::User(UserMessage {
                content: vec![ContentBlock::Text { text: long }],
                timestamp: 1,
            }),
            AgentMessage::Custom(CustomMessage {
                custom_type: "note".into(),
                content: vec![ContentBlock::Text {
                    text: "newest".into(),
                }],
                display: true,
                details: None,
                timestamp: 2,
            }),
        ];
        let text = render(messages.iter()).unwrap();
        assert!(text.starts_with("[Older messages omitted]"));
        assert!(text.ends_with("newest"));
        assert!(text.chars().count() <= REPLAY_LIMIT_CHARS + 30);
    }

    #[test]
    fn the_context_ring_follows_a_local_reply_until_another_runtime_answers() {
        let mut session = Session::new();
        session.user("q");
        assert_eq!(runtime_context(&session.conn, &session.id), None);
        let covered = session.assistant("a");
        session.marker("claude", "/work", "native-1", covered);
        assert_eq!(
            runtime_context(&session.conn, &session.id),
            Some((1_200, 200_000))
        );
        session.user("next");
        session.assistant("built-in reply");
        assert_eq!(runtime_context(&session.conn, &session.id), None);
    }
}
