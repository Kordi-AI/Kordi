use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use serde_json::{json, Value};

use super::content::is_agent_authored_message;
use super::*;

fn message(content: Value, attachments: usize) -> MessageSnapshot {
    MessageSnapshot {
        id: Uuid::now_v7(),
        client_message_id: Uuid::now_v7(),
        conversation_id: Uuid::now_v7(),
        conversation_sequence: 4,
        sender_account_id: "sender".to_string(),
        kind: "text".to_string(),
        content,
        reply_to_message_id: None,
        attachment_ids: (0..attachments)
            .map(|index| format!("file-{index}"))
            .collect(),
        version: 1,
        generation_status: None,
        provider_response_id: None,
        created_at: Utc::now(),
        edited_at: None,
        deleted_at: None,
        reactions: Vec::new(),
        attachment_reactions: Vec::new(),
    }
}

fn encoded_envelope(prefix: &str, value: Value) -> String {
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(value.to_string()))
}

#[test]
fn message_preview_is_compact_and_never_empty() {
    let text = message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": "  Hello\n  there  " }] }),
        0,
    );
    assert_eq!(
        message_preview(&text, 0),
        ("text".to_string(), "Hello there".to_string())
    );
    assert_eq!(
        message_preview(&message(json!({ "schema": 1, "blocks": [] }), 3), 0),
        ("files".to_string(), "Sent 3 files".to_string())
    );
    assert_eq!(
        message_preview(&message(json!({ "schema": 1, "blocks": [] }), 1), 1),
        ("image".to_string(), "Sent a photo".to_string())
    );
    assert_eq!(
        message_preview(
            &message(
                json!({ "schema": 1, "blocks": [{ "type": "text", "text": "Hi :blob:blobwave:" }] }),
                0,
            ),
            0,
        ),
        ("text".to_string(), "Hi Emoji".to_string())
    );
}

#[test]
fn protocol_envelopes_use_visible_text_and_hide_control_rows() {
    let direct = encoded_envelope(
        CLOUD_DIRECT_MESSAGE_PREFIX,
        json!({ "kind": "message", "text": "Visible direct text" }),
    );
    let direct = message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": direct }] }),
        0,
    );
    assert_eq!(
        message_preview(&direct, 0),
        ("text".to_string(), "Visible direct text".to_string())
    );

    let agent = encoded_envelope(
        CLOUD_AGENT_RESPONSE_PREFIX,
        json!({ "kind": "agent-response", "text": "Finished the task" }),
    );
    let agent = message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": agent }] }),
        0,
    );
    assert_eq!(
        message_preview(&agent, 0),
        ("text".to_string(), "Finished the task".to_string())
    );

    let group_update = encoded_envelope(
        CLOUD_GROUP_PREFIX,
        json!({ "kind": "group-update", "message": null }),
    );
    let group_update = message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": group_update }] }),
        0,
    );
    assert!(!is_notifiable_message(&group_update));

    let cancel = message(
        json!({
            "schema": 1,
            "blocks": [{
                "type": "text",
                "text": format!("{CLOUD_AGENT_CANCEL_PREFIX}opaque")
            }]
        }),
        0,
    );
    assert!(!is_notifiable_message(&cancel));
}

#[test]
fn only_frontend_visible_messages_can_notify_or_restore_deleted_sessions() {
    let empty = message(json!({ "schema": 1, "blocks": [] }), 0);
    assert!(!is_frontend_visible_message(&empty));
    assert!(!is_notifiable_message(&empty));

    let attachment = message(json!({ "schema": 1, "blocks": [] }), 1);
    assert!(is_frontend_visible_message(&attachment));

    let text = message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": "Visible" }] }),
        0,
    );
    assert!(is_frontend_visible_message(&text));

    let mut snapshot = message(json!({ "schema": 1, "blocks": [] }), 0);
    snapshot.kind = "agent_control".to_string();
    assert!(!is_frontend_visible_message(&snapshot));
    assert!(!is_notifiable_message(&snapshot));
}

#[test]
fn only_agent_envelopes_allow_notifying_the_sender_account() {
    let direct_agent = encoded_envelope(
        CLOUD_AGENT_RESPONSE_PREFIX,
        json!({ "kind": "agent-response", "text": "Finished the task" }),
    );
    assert!(is_agent_authored_message(&message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": direct_agent }] }),
        0,
    )));

    let group_agent = encoded_envelope(
        CLOUD_GROUP_PREFIX,
        json!({
            "kind": "group-message",
            "message": { "senderKind": "agent", "text": "Shared result" }
        }),
    );
    assert!(is_agent_authored_message(&message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": group_agent }] }),
        0,
    )));

    let group_human = encoded_envelope(
        CLOUD_GROUP_PREFIX,
        json!({
            "kind": "group-message",
            "message": { "senderKind": "human", "text": "My own message" }
        }),
    );
    assert!(!is_agent_authored_message(&message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": group_human }] }),
        0,
    )));
    assert!(!is_agent_authored_message(&message(
        json!({ "schema": 1, "blocks": [{ "type": "text", "text": "Plain message" }] }),
        0,
    )));
}

#[test]
fn agent_notifications_use_the_agent_display_name() {
    let direct_agent = encoded_envelope(
        CLOUD_AGENT_RESPONSE_PREFIX,
        json!({ "kind": "agent-response", "text": "Finished" }),
    );
    assert_eq!(
        notification_sender_display_name(
            &message(
                json!({ "schema": 1, "blocks": [{ "type": "text", "text": direct_agent }] }),
                0,
            ),
            "Alex".to_string(),
        ),
        "Kordi"
    );

    let personal_agent = encoded_envelope(
        CLOUD_AGENT_RESPONSE_PREFIX,
        json!({ "kind": "agent-response", "text": "Sam wrote", "agentName": "Scout" }),
    );
    assert_eq!(
        notification_sender_display_name(
            &message(
                json!({ "schema": 1, "blocks": [{ "type": "text", "text": personal_agent }] }),
                0,
            ),
            "Alex".to_string(),
        ),
        "Scout"
    );

    let group_agent = encoded_envelope(
        CLOUD_GROUP_PREFIX,
        json!({
            "kind": "group-message",
            "message": {
                "senderKind": "agent",
                "senderDisplayName": "Researcher · Maya's Agent",
                "text": "Finished"
            }
        }),
    );
    assert_eq!(
        notification_sender_display_name(
            &message(
                json!({ "schema": 1, "blocks": [{ "type": "text", "text": group_agent }] }),
                0,
            ),
            "Maya".to_string(),
        ),
        "Researcher · Maya's Agent"
    );
}

fn attention_event(kind: &str, group_title: Option<&str>) -> MessageAttentionEvent {
    MessageAttentionEvent {
        event_id: Uuid::now_v7(),
        account_id: "recipient".to_string(),
        session_id: Uuid::now_v7(),
        message_id: Uuid::now_v7(),
        message_sequence: 8,
        thread_root_id: Some(Uuid::now_v7()),
        conversation_kind: kind.to_string(),
        group_title: group_title.map(str::to_string),
        sender_display_name: "Maya".to_string(),
        preview_kind: "text".to_string(),
        preview_text: "Hello".to_string(),
        absolute_unread_count: 5,
    }
}

fn attention_payload(event: &MessageAttentionEvent, previews_enabled: bool) -> Value {
    let preferences = MessageDevicePreferences {
        device_id: "test-device".to_string(),
        device_token: "test-token".to_string(),
        sound_enabled: true,
        previews_enabled,
        badge_enabled: true,
        attempt_count: 0,
    };
    let session_id = event.session_id.to_string();
    let message_id = event.message_id.to_string();
    let payload = message_push_payload(
        &preferences,
        event,
        &session_id,
        &message_id,
        NotificationOptions::default(),
    );
    serde_json::from_str(&payload.to_json_string().unwrap()).unwrap()
}

#[test]
fn message_payload_uses_absolute_badge_thread_and_opaque_routing_fields() {
    let event = attention_event("group", Some("Weekend Plans"));
    let value = attention_payload(&event, true);
    assert_eq!(value["aps"]["badge"], 5);
    assert_eq!(value["aps"]["sound"], "default");
    assert_eq!(value["aps"]["category"], MESSAGE_CATEGORY);
    assert_eq!(value["aps"]["thread-id"], event.session_id.to_string());
    assert_eq!(value["session_id"], event.session_id.to_string());
    assert_eq!(
        value["thread_root_id"],
        event.thread_root_id.unwrap().to_string()
    );
    assert_eq!(value["notification_type"], "message");
    assert_eq!(value["message_id"], event.message_id.to_string());
    assert_eq!(value["message_sequence"], 8);
}

#[test]
fn group_alert_puts_the_conversation_first_and_keeps_the_sender_in_the_body() {
    let event = attention_event("group", Some("Weekend Plans"));
    let grouped = attention_payload(&event, true);
    assert_eq!(
        grouped["aps"]["alert"],
        json!({"title": "Weekend Plans", "body": "Maya: Hello"})
    );
    let unnamed = attention_payload(&attention_event("group", None), true);
    assert_eq!(
        unnamed["aps"]["alert"],
        json!({"title": "Group message", "body": "Maya: Hello"})
    );
    let direct = attention_payload(&attention_event("direct", None), true);
    assert_eq!(
        direct["aps"]["alert"],
        json!({"title": "Maya", "body": "Hello"})
    );
    assert_ne!(grouped["aps"]["thread-id"], direct["aps"]["thread-id"]);
}

#[test]
fn support_and_agent_alerts_keep_the_sender_as_the_title() {
    for (kind, sender) in [("direct", "Kordi Support"), ("ai", "Research Agent")] {
        let mut event = attention_event(kind, Some("Unused title"));
        event.sender_display_name = sender.to_string();
        assert_eq!(
            attention_payload(&event, true)["aps"]["alert"],
            json!({"title": sender, "body": "Hello"})
        );
    }
}

#[test]
fn hidden_alerts_omit_the_sender_group_title_and_message() {
    for (kind, group_title) in [("direct", None), ("group", Some("Weekend Plans"))] {
        let event = attention_event(kind, group_title);
        let value = attention_payload(&event, false);
        assert_eq!(
            value["aps"]["alert"],
            json!({"title": "Kordi", "body": "New message"})
        );
        assert_eq!(value["aps"]["thread-id"], event.session_id.to_string());
        let wire = value.to_string();
        for private_value in ["Maya", "Weekend Plans", "Hello"] {
            assert!(!wire.contains(private_value));
        }
    }
}

#[tokio::test]
async fn group_title_lookup_uses_current_state_for_active_members_only() {
    use crate::common_ground::tests::db_fixture::{account, pool};

    let Some(pool) = pool().await else { return };
    let mut message = message(json!({"blocks": []}), 0);
    message.sender_account_id = account(&pool, "Carol").await;
    let recipient = account(&pool, "Recipient").await;
    query(
        "INSERT INTO cloud_chat_conversations \
         (conversation_id, kind, shared_title, group_title, created_by_account_id, \
          client_operation_id, creation_fingerprint) VALUES ($1, 'group', 'main', $2, $3, $4, 'fixture')",
    )
    .bind(message.conversation_id)
    .bind("Weekend Plans")
    .bind(&message.sender_account_id)
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap();
    assert!(load_message_attention_context(&pool, &message, &recipient)
        .await
        .unwrap()
        .is_none());

    query(
        "INSERT INTO cloud_chat_conversation_members (conversation_id, account_id) VALUES ($1, $2)",
    )
    .bind(message.conversation_id)
    .bind(&recipient)
    .execute(&pool)
    .await
    .unwrap();
    let original = load_message_attention_context(&pool, &message, &recipient)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(original.group_title.as_deref(), Some("Weekend Plans"));

    query("UPDATE cloud_chat_conversations SET group_title = $2 WHERE conversation_id = $1")
        .bind(message.conversation_id)
        .bind("Sunday Brunch")
        .execute(&pool)
        .await
        .unwrap();
    let renamed = load_message_attention_context(&pool, &message, &recipient)
        .await
        .unwrap()
        .unwrap();
    let mut event = attention_event(&renamed.conversation_kind, renamed.group_title.as_deref());
    event.sender_display_name = renamed.sender_display_name;
    assert_eq!(
        attention_payload(&event, true)["aps"]["alert"],
        json!({"title": "Sunday Brunch", "body": "Carol: Hello"})
    );

    query(
        "UPDATE cloud_chat_conversation_members SET membership_state = 'removed' \
         WHERE conversation_id = $1 AND account_id = $2",
    )
    .bind(message.conversation_id)
    .bind(&recipient)
    .execute(&pool)
    .await
    .unwrap();
    assert!(load_message_attention_context(&pool, &message, &recipient)
        .await
        .unwrap()
        .is_none());
}

#[test]
fn exchange_control_completions_do_not_notify_or_count_as_unread() {
    for group in [false, true] {
        let response = json!({"kind":"agent-response","senderKind":"agent","deliveryState":"complete","text":r#"{"agentExchangeOutcome":"waiting"}"#});
        let (prefix, envelope) = if group {
            (
                CLOUD_GROUP_PREFIX,
                json!({"kind":"group-message","message":response}),
            )
        } else {
            (CLOUD_AGENT_RESPONSE_PREFIX, response)
        };
        let wire = encoded_envelope(prefix, envelope);
        let row = message(json!({"blocks":[{"type":"text","text":wire}]}), 0);
        assert!(!is_frontend_visible_message(&row));
        assert!(!is_notifiable_message(&row));
    }
}
