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
            Some("digest-1"),
        ));
    }

    fn attachment_note(&mut self, text: &str) {
        self.hidden_note("attachment_context", text);
    }

    fn hidden_note(&mut self, custom_type: &str, text: &str) {
        let base = self.base();
        self.append(SessionEntry::CustomMessage {
            base,
            custom_type: custom_type.into(),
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

#[test]
fn an_edited_earlier_message_starts_a_fresh_runtime_session() {
    let mut session = Session::new();
    session.user("first");
    let covered = session.assistant("one");
    session.marker("claude", "/work", "native-1", covered);
    let branch_point = crate::turn_runner::get_leaf_raw(&session.conn, &session.id).unwrap();
    session.user("second");
    let later = session.assistant("two");
    session.marker("claude", "/work", "native-1", later);
    session.user("third");
    assert_eq!(
        session.prepare("claude", "/work").resume.as_deref(),
        Some("native-1")
    );

    // Editing "second" branches from the first marker. The runtime's session
    // already holds "second" and "two", so it is not resumed.
    store::set_leaf(&session.conn, &session.id, Some(branch_point.0.as_str())).unwrap();
    session.user("second, edited");
    let prepared = session.prepare("claude", "/work");
    assert_eq!(prepared.resume, None);
    let full = prepared.full.unwrap();
    assert!(full.contains("first") && full.contains("one"));
    assert!(!full.contains("two"));
}

#[test]
fn hidden_kordi_notes_reach_the_runtime_as_context() {
    let mut session = Session::new();
    session.user("first");
    session.assistant("one");
    session.hidden_note("memory_update", "Remembered: prefers tea.");
    session.hidden_note(crate::omp_message::RAW_OMP_MESSAGE, "raw worker message");
    session.user("second");
    let full = session.prepare("claude", "/work").full.unwrap();
    assert!(
        full.contains("[Kordi context: Remembered: prefers tea.]"),
        "{full}"
    );
    assert!(!full.contains("raw worker message"));
}
