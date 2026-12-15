//! Adding people to a group: who may add them, what a repeated add does, and
//! that the invite sent afterwards survives a deadlock with a digest update.
use super::*;
use crate::receipts::group_of;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use std::time::Duration;

fn add(members: &[&String], operation: Uuid) -> AddConversationMembersRequest {
    AddConversationMembersRequest {
        client_operation_id: operation,
        member_account_ids: members.iter().map(|member| member.to_string()).collect(),
        replace: false,
    }
}

fn active(
    conversation: &kordi_cloud_server::chat_sync::models::ConversationSnapshot,
) -> Vec<String> {
    let mut members = conversation
        .members
        .iter()
        .filter(|member| member.membership_state == "active")
        .map(|member| member.account_id.clone())
        .collect::<Vec<_>>();
    members.sort();
    members
}

fn denied_code(result: Result<impl Sized, StoreError>) -> &'static str {
    match result {
        Err(StoreError::Denied { code, .. }) => code,
        Err(error) => panic!("expected a coded refusal, got {error:?}"),
        Ok(_) => panic!("expected a coded refusal, got success"),
    }
}

#[tokio::test]
async fn only_admins_add_people_and_only_their_contacts() {
    let Some(pool) = try_pool().await else { return };
    let (group, [owner, member]) = group_of(&pool, ["Owner", "Member"]).await;
    let newcomer = account(&pool, "Newcomer").await;
    connect_accounts(&pool, &member, &newcomer).await;

    let refused =
        store::add_conversation_members(&pool, &member, group, add(&[&newcomer], Uuid::now_v7()))
            .await;
    assert_eq!(denied_code(refused), store::GROUP_ADMIN_REQUIRED_CODE);
    let not_contact =
        store::add_conversation_members(&pool, &owner, group, add(&[&newcomer], Uuid::now_v7()))
            .await;
    assert_eq!(denied_code(not_contact), store::CONTACT_REQUIRED_CODE);
    let missing = format!("chat-missing-{}", Uuid::new_v4().simple());
    let unavailable =
        store::add_conversation_members(&pool, &owner, group, add(&[&missing], Uuid::now_v7()))
            .await;
    assert_eq!(denied_code(unavailable), store::PERSON_UNAVAILABLE_CODE);

    let bootstrap = store::bootstrap(&pool, &owner).await.unwrap();
    let conversation = bootstrap
        .conversations
        .iter()
        .find(|conversation| conversation.id == group)
        .unwrap();
    let mut expected = vec![owner.clone(), member.clone()];
    expected.sort();
    assert_eq!(
        active(conversation),
        expected,
        "a refused add changes nobody"
    );
}

#[tokio::test]
async fn adding_someone_again_changes_nothing() {
    let Some(pool) = try_pool().await else { return };
    let (group, [owner, member]) = group_of(&pool, ["Owner", "Member"]).await;
    let newcomer = account(&pool, "Newcomer").await;
    connect_accounts(&pool, &owner, &newcomer).await;

    let operation = Uuid::now_v7();
    let added = store::add_conversation_members(&pool, &owner, group, add(&[&newcomer], operation))
        .await
        .unwrap();
    assert!(active(&added).contains(&newcomer));
    let heads = (
        sync_head(&pool, &member).await.0,
        sync_head(&pool, &newcomer).await.0,
    );

    // A retry whose answer was lost repeats the operation and gets the same answer.
    let retried =
        store::add_conversation_members(&pool, &owner, group, add(&[&newcomer], operation))
            .await
            .unwrap();
    assert_eq!(retried.version, added.version);
    // A new add of someone already in the group is not a change.
    let again =
        store::add_conversation_members(&pool, &owner, group, add(&[&newcomer], Uuid::now_v7()))
            .await
            .unwrap();
    assert_eq!(again.version, added.version);
    assert_eq!(active(&again), active(&added));
    assert_eq!(
        (
            sync_head(&pool, &member).await.0,
            sync_head(&pool, &newcomer).await.0
        ),
        heads,
        "nobody hears about an add that changed nothing",
    );
}

fn group_invite(session: &str, actor: &str, joined: &str) -> SendMessageRequest {
    let envelope = json!({
        "kind": "group-invite", "groupId": session, "groupSpaceId": session,
        "groupTitle": "Synthetic group", "createdByAccountId": actor,
        "actor": { "accountId": actor, "displayName": "Owner", "role": "admin" },
        "participants": [
            { "accountId": actor, "displayName": "Owner", "role": "admin" },
            { "accountId": joined, "displayName": "Newcomer", "role": "person" }
        ],
        "memberJoins": [{ "eventId": Uuid::now_v7(), "accountId": joined, "displayName": "Newcomer", "createdAtMs": 1 }]
    });
    SendMessageRequest {
        client_message_id: Uuid::now_v7(),
        kind: "text".to_string(),
        content: content(&format!(
            "kordi-cloud-group:{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&envelope).unwrap())
        )),
        reply_to_message_id: None,
        attachment_ids: Vec::new(),
    }
}

/// The 2026-12 report: the invite after an add lost a deadlock to a member's
/// digest update and the person adding saw "could not be completed".
#[tokio::test]
async fn an_invite_survives_a_deadlock_with_a_digest_update() {
    let Some(pool) = try_pool().await else { return };
    let (group, [owner, newcomer]) = group_of(&pool, ["Owner", "Newcomer"]).await;
    for person in [&owner, &newcomer] {
        query("INSERT INTO cloud_account_digests(account_id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(person)
            .execute(&pool)
            .await
            .unwrap();
    }
    let (session,): (String,) = query_as(
        "SELECT legacy_session_id FROM cloud_chat_conversations WHERE conversation_id = $1",
    )
    .bind(group)
    .fetch_one(&pool)
    .await
    .unwrap();
    let sender_pool = sqlx_postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .unwrap();
    let (sender_pid,): (i32,) = query_as("SELECT pg_backend_pid()")
        .fetch_one(&sender_pool)
        .await
        .unwrap();

    // A digest writer in the order that deadlocked: the digest row, then its hint.
    let mut digest = pool.begin().await.unwrap();
    let (digest_pid,): (i32,) = query_as("SELECT pg_backend_pid()")
        .fetch_one(&mut *digest)
        .await
        .unwrap();
    query("SET LOCAL lock_timeout = '10s'")
        .execute(&mut *digest)
        .await
        .unwrap();
    query("UPDATE cloud_account_digests SET updated_at = now() WHERE account_id = $1")
        .bind(&newcomer)
        .execute(&mut *digest)
        .await
        .unwrap();

    let request = group_invite(&session, &owner, &newcomer);
    let client_message_id = request.client_message_id;
    let sending = {
        let owner = owner.clone();
        tokio::spawn(async move { store::send_message(&sender_pool, &owner, group, request).await })
    };
    // The send takes every member's sync head, then waits for the digest row.
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let (blocked,): (bool,) = query_as("SELECT $1 = ANY(pg_blocking_pids($2))")
                .bind(digest_pid)
                .bind(sender_pid)
                .fetch_one(&pool)
                .await
                .unwrap();
            if blocked {
                break;
            }
            assert!(
                !sending.is_finished(),
                "the send must wait for the digest row"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the send reaches the digest row");
    // The hint now waits for the send's head: Postgres breaks the cycle by
    // rolling the send back, and the send runs again.
    store::append_account_hint(
        &mut digest,
        &newcomer,
        "digest.updated",
        &json!({"updated": true}),
    )
    .await
    .expect("the digest writer finishes once the send yields");
    digest.commit().await.unwrap();

    let sent = tokio::time::timeout(Duration::from_secs(10), sending)
        .await
        .expect("the send finishes")
        .unwrap()
        .expect("the send succeeds after the deadlock");
    assert!(sent.inserted);
    let (stored,): (i64,) = query_as(
        "SELECT COUNT(*) FROM cloud_chat_messages WHERE sender_account_id = $1 AND client_message_id = $2",
    )
    .bind(&owner)
    .bind(client_message_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, 1);
}
