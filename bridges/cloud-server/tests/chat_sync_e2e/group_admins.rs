//! Group admins: any admin makes or removes admins in every channel of the
//! group, the owner stays an admin, and a group keeps at least one admin.
use super::*;
use crate::group_lifecycle::group_request;
use crate::receipts::group_of;
use kordi_cloud_server::chat_sync::store::SetGroupAdminRequest;

fn admin(admin: bool) -> SetGroupAdminRequest {
    SetGroupAdminRequest {
        client_operation_id: Uuid::now_v7(),
        admin,
    }
}

async fn role(pool: &PgPool, conversation: Uuid, account: &str) -> String {
    let (role,): (String,) = query_as(
        "SELECT role FROM cloud_chat_conversation_members WHERE conversation_id = $1 AND account_id = $2",
    )
    .bind(conversation)
    .bind(account)
    .fetch_one(pool)
    .await
    .unwrap();
    role
}

fn add(member: &str) -> AddConversationMembersRequest {
    AddConversationMembersRequest {
        client_operation_id: Uuid::now_v7(),
        member_account_ids: vec![member.to_string()],
        replace: false,
    }
}

async fn space_of(pool: &PgPool, conversation: Uuid) -> String {
    let (space,): (String,) = query_as(
        "SELECT legacy_session_id FROM cloud_chat_conversations WHERE conversation_id = $1",
    )
    .bind(conversation)
    .fetch_one(pool)
    .await
    .unwrap();
    space
}

#[tokio::test]
async fn an_admin_makes_and_removes_admins_in_every_channel() {
    let Some(pool) = try_pool().await else { return };
    let (group, [owner, ava, ben]) = group_of(&pool, ["Owner", "Ava", "Ben"]).await;
    let space = space_of(&pool, group).await;
    let channel = store::create_group_channel(
        &pool,
        &owner,
        &space,
        group_request(vec![ava.clone(), ben.clone()], Some("Synthetic channel")),
    )
    .await
    .unwrap()
    .value
    .id;

    store::set_group_admin(&pool, &owner, &space, &ava, admin(true))
        .await
        .unwrap();
    for conversation in [group, channel] {
        assert_eq!(role(&pool, conversation, &ava).await, "admin");
    }
    // The new admin can do what admins do: add people and make admins.
    let newcomer = account(&pool, "Newcomer").await;
    connect_accounts(&pool, &ava, &newcomer).await;
    store::add_conversation_members(&pool, &ava, group, add(&newcomer))
        .await
        .unwrap();
    store::set_group_admin(&pool, &ava, &space, &ben, admin(true))
        .await
        .unwrap();
    assert_eq!(role(&pool, channel, &ben).await, "admin");

    // Every member's devices hear the new role.
    let head = sync_head(&pool, &newcomer).await.0;
    store::set_group_admin(&pool, &ben, &space, &ava, admin(false))
        .await
        .unwrap();
    for conversation in [group, channel] {
        assert_eq!(role(&pool, conversation, &ava).await, "member");
    }
    assert!(sync_head(&pool, &newcomer).await.0 > head);
    let refused = store::add_conversation_members(&pool, &ava, group, add(&ben)).await;
    assert!(
        matches!(refused, Err(StoreError::Denied { code, .. }) if code == store::GROUP_ADMIN_REQUIRED_CODE)
    );
}

#[tokio::test]
async fn a_member_cannot_change_admins() {
    let Some(pool) = try_pool().await else { return };
    let (group, [_owner, ava, ben]) = group_of(&pool, ["Owner", "Ava", "Ben"]).await;
    let space = space_of(&pool, group).await;
    let refused = store::set_group_admin(&pool, &ava, &space, &ben, admin(true)).await;
    assert!(
        matches!(refused, Err(StoreError::Denied { code, .. }) if code == store::GROUP_ADMIN_REQUIRED_CODE)
    );
    let self_promotion = store::set_group_admin(&pool, &ava, &space, &ava, admin(true)).await;
    assert!(matches!(self_promotion, Err(StoreError::Denied { .. })));
    assert_eq!(role(&pool, group, &ben).await, "member");
    assert_eq!(role(&pool, group, &ava).await, "member");
}

#[tokio::test]
async fn the_owner_and_the_last_admin_keep_the_role() {
    let Some(pool) = try_pool().await else { return };
    let (group, [owner, ava]) = group_of(&pool, ["Owner", "Ava"]).await;
    let space = space_of(&pool, group).await;
    let owner_demoted = store::set_group_admin(&pool, &owner, &space, &owner, admin(false)).await;
    assert!(
        matches!(owner_demoted, Err(StoreError::Conflict { code, .. }) if code == store::GROUP_OWNER_STAYS_ADMIN_CODE)
    );

    // A retry of the same promotion is the same operation.
    let promotion = admin(true);
    let first = store::set_group_admin(&pool, &owner, &space, &ava, promotion.clone())
        .await
        .unwrap();
    let again = store::set_group_admin(&pool, &owner, &space, &ava, promotion)
        .await
        .unwrap();
    assert_eq!(first.version, again.version);

    // Leaving hands the owner role on, so only a group without an owner, as
    // older servers could leave behind, reaches its last admin.
    query("UPDATE cloud_chat_conversation_members SET role = 'member' WHERE conversation_id = $1 AND account_id = $2")
        .bind(group)
        .bind(&owner)
        .execute(&pool)
        .await
        .unwrap();
    let last = store::set_group_admin(&pool, &ava, &space, &ava, admin(false)).await;
    assert!(
        matches!(last, Err(StoreError::Conflict { code, .. }) if code == store::LAST_GROUP_ADMIN_CODE)
    );
    assert_eq!(role(&pool, group, &ava).await, "admin");
}
