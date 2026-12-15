use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx_core::query::query;
use sqlx_core::query_as::query_as;
use sqlx_core::query_builder::QueryBuilder;
use sqlx_core::transaction::Transaction;
use sqlx_postgres::{PgPool, Postgres};
use uuid::Uuid;

use crate::chat_sync::agent_replies::prepare_agent_reply;
use crate::chat_sync::models::{
    AddConversationMembersRequest, AdvanceConversationCursorRequest, CloudSessionPinSummary,
    ConversationCursorSnapshot, ConversationKind, ConversationPreferencesSnapshot,
    ConversationSnapshot, CreateConversationRequest, HistoryResponse, MemberSnapshot,
    MessageSnapshot, ReactionSnapshot, SendMessageRequest, SyncEventSnapshot,
    UpdateConversationTitleRequest, UpdateMessageRequest, UpdatePersonalTitleRequest,
};
use crate::chat_sync::PROTOCOL_VERSION;

const MAX_GROUP_MEMBERS: usize = 100;
const MAX_HISTORY_LIMIT: i64 = 200;
const DEFAULT_HISTORY_LIMIT: i64 = 50;
const MAX_SYNC_LIMIT: i64 = 1_000;
const DEFAULT_SYNC_LIMIT: i64 = 500;
const MAX_SYNC_BATCH_BYTES: usize = 1_048_576;

#[derive(Debug)]
pub enum StoreError {
    Database(sqlx_core::Error),
    InvalidInput(&'static str),
    NotFound,
    Forbidden,
    /// One of the two accounts blocked the other (direct messages, group
    /// adds, and new conversations with a blocked account).
    Blocked,
    IdempotencyKeyReused,
    VersionConflict(Box<ConversationSnapshot>),
    PreferencesVersionConflict(Box<ConversationPreferencesSnapshot>),
    MessageVersionConflict(Box<MessageSnapshot>),
    CursorExpired,
    CursorAhead,
    InvariantViolation(&'static str),
    /// The request conflicts with the group's current state, such as a last
    /// admin leaving. `code` is the stable error code clients read.
    Conflict {
        code: &'static str,
        message: &'static str,
    },
    /// The account may not make this change, for a reason its client names,
    /// such as a member who is not an admin adding people. `code` is stable.
    Denied {
        code: &'static str,
        message: &'static str,
    },
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "database error: {error}"),
            Self::InvalidInput(message) | Self::InvariantViolation(message) => {
                formatter.write_str(message)
            }
            Self::NotFound => formatter.write_str("conversation or message not found"),
            Self::Forbidden => formatter.write_str("operation is not authorized"),
            Self::Blocked => formatter.write_str("one of the accounts blocked the other"),
            Self::IdempotencyKeyReused => {
                formatter.write_str("client operation id was reused with different input")
            }
            Self::VersionConflict(_) => formatter.write_str("conversation version conflict"),
            Self::PreferencesVersionConflict(_) => {
                formatter.write_str("conversation preferences version conflict")
            }
            Self::MessageVersionConflict(_) => formatter.write_str("message version conflict"),
            Self::CursorExpired => formatter.write_str("sync cursor expired"),
            Self::CursorAhead => formatter.write_str("sync cursor is ahead of the server"),
            Self::Conflict { message, .. } | Self::Denied { message, .. } => {
                formatter.write_str(message)
            }
        }
    }
}

impl std::error::Error for StoreError {}

impl StoreError {
    /// Postgres rolled the whole transaction back to break a deadlock or a
    /// serialization conflict, so running it again can succeed.
    pub fn is_transient_conflict(&self) -> bool {
        matches!(self, Self::Database(error) if is_transient_conflict(error))
    }
}

pub(crate) fn is_transient_conflict(error: &sqlx_core::Error) -> bool {
    error
        .as_database_error()
        .and_then(|database_error| database_error.code())
        .is_some_and(|code| matches!(code.as_ref(), "40P01" | "40001"))
}

/// How many times a write transaction runs before a transient conflict
/// reaches the client.
const TRANSIENT_CONFLICT_ATTEMPTS: u32 = 3;

/// Runs `attempt` again after a deadlock or serialization failure. Each
/// attempt is a whole transaction that rolled back, so a retry repeats
/// nothing that was saved.
async fn retry_transient_conflicts<T, F, Fut>(mut attempt: F) -> Result<T, StoreError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, StoreError>>,
{
    let mut tries = 1;
    loop {
        match attempt().await {
            Err(error) if error.is_transient_conflict() && tries < TRANSIENT_CONFLICT_ATTEMPTS => {
                tokio::time::sleep(std::time::Duration::from_millis(25 * u64::from(tries))).await;
                tries += 1;
            }
            result => return result,
        }
    }
}

impl From<sqlx_core::Error> for StoreError {
    fn from(error: sqlx_core::Error) -> Self {
        // The organization a conversation names stopped admitting its owner.
        if crate::organizations::selection::is_member_owner_violation(&error) {
            return Self::Forbidden;
        }
        Self::Database(error)
    }
}

pub struct InsertOutcome<T> {
    pub value: T,
    pub inserted: bool,
}

pub struct SyncBatch {
    pub events: Vec<SyncEventSnapshot>,
    pub next_stream_seq: i64,
    pub has_more: bool,
}

pub struct BootstrapSnapshot {
    pub session_visibility: super::visibility::SessionVisibilitySnapshot,
    pub conversations: Vec<ConversationSnapshot>,
    pub latest_messages: Vec<MessageSnapshot>,
    pub session_pins: Vec<CloudSessionPinSummary>,
    pub stream_seq: i64,
    pub server_time: DateTime<Utc>,
}

#[derive(Serialize)]
struct CreationIntent<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    source_group_space_id: Option<&'a str>,
    kind: ConversationKind,
    shared_title: &'a Option<String>,
    client_session_id: &'a str,
    member_account_ids: &'a [String],
}

#[derive(Serialize)]
struct MessageIntent<'a> {
    conversation_id: Uuid,
    kind: &'a str,
    content: &'a Value,
    reply_to_message_id: Option<Uuid>,
    attachment_ids: &'a [String],
}

#[derive(Serialize)]
struct SharedTitleIntent<'a> {
    conversation_id: Uuid,
    expected_version: i32,
    shared_title: &'a Option<String>,
}

#[derive(Serialize)]
struct PersonalTitleIntent<'a> {
    conversation_id: Uuid,
    expected_preferences_version: i32,
    personal_title: &'a Option<String>,
}

#[derive(Serialize)]
struct CursorIntent {
    conversation_id: Uuid,
    sequence: i64,
}

#[derive(Serialize)]
struct AddMembersIntent<'a> {
    conversation_id: Uuid,
    member_account_ids: &'a [String],
    replace: bool,
}

type ConversationRow = (
    Uuid,
    String,
    Option<String>,
    i32,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    i64,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<Value>,
);

type BootstrapConversationRow = (
    Uuid,
    String,
    Option<String>,
    i32,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    i64,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<String>,
    i32,
    Option<Value>,
);

type MessageRow = (
    Uuid,
    Uuid,
    Uuid,
    i64,
    String,
    String,
    Value,
    Option<Uuid>,
    i32,
    Option<String>,
    Option<String>,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    String,
    Option<String>,
);

type SyncEventRow = (
    i64,
    Uuid,
    i32,
    String,
    bool,
    Option<Uuid>,
    Option<Uuid>,
    Option<i32>,
    DateTime<Utc>,
    Value,
);

/// The text prefix of an encoded group message envelope.
const CLOUD_GROUP_PREFIX: &str = "kordi-cloud-group:";
mod account_removal;
mod admins;
pub use admins::{set_group_admin, SetGroupAdminRequest, GROUP_OWNER_STAYS_ADMIN_CODE};
mod account_scrub;
pub use account_removal::{
    remove_account_from_conversations, ConversationRemoval, DirectConversations,
};
mod attachment_actions;
mod blocked_writes;
pub use attachment_actions::{delete_attachment, message_for_viewer, set_attachment_reaction};
mod channels;
mod closed_state;
pub use closed_state::{
    conversation_closed_with, conversation_is_closed, group_space_closed,
    session_conversation_closed, GROUP_CLOSED_CODE,
};
#[allow(unused_imports)]
pub(crate) use closed_state::{group_closed_error, require_open};
mod conversation;
pub use channels::create_group_channel;
mod dissolve;
pub use dissolve::{dissolve_group, dissolve_group_channel, DissolveOutcome};
mod group_events;
pub use group_events::{
    group_created_text, group_member_joined_text, group_member_left_text, post_group_created,
    post_member_joined, GROUP_CREATED_EVENT, GROUP_MEMBER_JOINED_EVENT, GROUP_MEMBER_LEFT_EVENT,
};
mod group_leave;
pub use group_leave::{leave_group, LeaveOutcome, LAST_GROUP_ADMIN_CODE, LAST_GROUP_MEMBER_CODE};
mod cursors;
mod grounding_origin;
mod legacy_client_events;
mod live_photo_validation;
mod member_snapshots;
mod members;
mod message;
mod organization;
pub use organization::announce_conversation_change;
mod ownership;
pub use ownership::{transfer_group_owner, TransferGroupOwnerRequest};
mod personal_session;
mod subtyped_attachment_validation;
pub use message::{update_voice_transcript, UpdateVoiceTranscriptRequest};
mod pin_snapshots;
mod reaction;
mod readers;
pub use readers::{message_readers, READERS_UNAVAILABLE_CODE};
mod receipts;
mod service_members;
mod support;
mod sync_events;
mod thread_reads;
mod titles;
pub use thread_reads::{advance_thread_read, thread_reads};

use blocked_writes::require_active_writer;
pub use conversation::{create_conversation, create_conversation_with_trusted_peer};
pub(crate) use conversation::{
    create_conversation_in_transaction, create_personal_session_in_transaction,
    create_room_group_in_transaction,
};
pub use cursors::{bootstrap, history, history_page, sync_batch};
pub use members::{
    accept_invited_conversation_member, add_conversation_members, CONTACT_REQUIRED_CODE,
    GROUP_ADMIN_REQUIRED_CODE, GROUP_FULL_CODE, PERSON_UNAVAILABLE_CODE,
};
pub use message::{
    conversation_id_for_session, delete_message, edit_message, load_message_snapshot,
    refresh_server_message_content, replace_message_snapshot, send_message,
};
pub(crate) use message::{replace_server_message_in_transaction, send_message_in_transaction};
pub(crate) use personal_session::{
    announce_personal_session, personal_session_id, unbind_personal_session,
};
use reaction::reactions_by_message;
pub use reaction::set_reaction;
pub use receipts::{advance_delivery_cursor, advance_read_cursor};
pub use service_members::{join_service_member, remove_service_member};
pub use support::{
    append_user_sync_events_in_transaction, identity_sync_recipient_ids, publish_user_sync_events,
};
pub(crate) use sync_events::insert_noncritical_sync_event;
pub use sync_events::{append_account_hint, lock_account_sync_heads};
use sync_events::{insert_sync_event, insert_sync_event_fanout};
pub use titles::{update_personal_title, update_shared_title};

mod thread_attention;
pub use thread_attention::{thread_attention, thread_page};

pub mod attachment_backfill;

pub(crate) use message::send_message_measured;
