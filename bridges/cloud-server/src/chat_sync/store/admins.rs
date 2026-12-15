//! Making a group member an admin, or taking the role back. Any owner or
//! admin of the group may do either, and the change applies in every channel
//! of the group where the person takes part. The owner always stays an
//! admin, and a group never loses its last admin.

use serde::{Deserialize, Serialize};

use super::dissolve::{group_channels, normalized_space};
use super::group_leave::LAST_GROUP_ADMIN_CODE;
use super::members::GROUP_ADMIN_REQUIRED_CODE;
use super::service_members::{is_service_member, service_member_ids};
use super::support::*;
use super::*;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SetGroupAdminRequest {
    pub client_operation_id: Uuid,
    pub admin: bool,
}

#[derive(Serialize)]
struct AdminIntent<'a> {
    group_space_id: &'a str,
    account_id: &'a str,
    admin: bool,
}

const OPERATION: &str = "group.admin.set";

/// The owner keeps the admin role; handing the group over changes owners.
pub const GROUP_OWNER_STAYS_ADMIN_CODE: &str = "group_owner_stays_admin";

/// Sets whether `member_account_id` is an admin of the group, and returns the
/// group's first channel as the caller sees it.
pub async fn set_group_admin(
    pool: &PgPool,
    account_id: &str,
    group_space_id: &str,
    member_account_id: &str,
    request: SetGroupAdminRequest,
) -> Result<ConversationSnapshot, StoreError> {
    retry_transient_conflicts(|| {
        set_group_admin_once(
            pool,
            account_id,
            group_space_id,
            member_account_id,
            request.clone(),
        )
    })
    .await
}

async fn set_group_admin_once(
    pool: &PgPool,
    account_id: &str,
    group_space_id: &str,
    member_account_id: &str,
    request: SetGroupAdminRequest,
) -> Result<ConversationSnapshot, StoreError> {
    let space = normalized_space(group_space_id).ok_or(StoreError::NotFound)?;
    let member = member_account_id.trim();
    if member.is_empty() || is_service_member(member) {
        return Err(StoreError::InvalidInput("the person is not in this group"));
    }
    let request_fingerprint = fingerprint(&AdminIntent {
        group_space_id: space,
        account_id: member,
        admin: request.admin,
    })?;
    let mut transaction = pool.begin().await?;
    advisory_operation_lock(&mut transaction, account_id, request.client_operation_id).await?;
    if let Some(existing) = existing_operation::<ConversationSnapshot>(
        &mut transaction,
        account_id,
        request.client_operation_id,
        OPERATION,
        &request_fingerprint,
    )
    .await?
    {
        transaction.commit().await?;
        return Ok(existing);
    }
    let channels = group_channels(&mut transaction, space).await?;
    let Some(&(authority, _)) = channels.first() else {
        return Err(StoreError::NotFound);
    };
    match active_role(&mut transaction, authority, account_id)
        .await?
        .as_deref()
    {
        Some("owner" | "admin") => {}
        Some(_) => {
            return Err(StoreError::Denied {
                code: GROUP_ADMIN_REQUIRED_CODE,
                message: "Only group admins can change admins.",
            })
        }
        None => return Err(StoreError::Forbidden),
    }
    super::closed_state::require_open(&mut transaction, authority).await?;
    let Some(current) = active_role(&mut transaction, authority, member).await? else {
        return Err(StoreError::InvalidInput("the person is not in this group"));
    };
    if current == "owner" && !request.admin {
        return Err(StoreError::Conflict {
            code: GROUP_OWNER_STAYS_ADMIN_CODE,
            message: "The group owner stays an admin.",
        });
    }
    if !request.admin && current == "admin" {
        let (other_admins,): (i64,) = query_as(
            "SELECT COUNT(*) FROM cloud_chat_conversation_members \
             WHERE conversation_id = $1 AND account_id <> $2 AND membership_state = 'active' \
               AND role IN ('owner', 'admin') AND NOT (account_id = ANY($3))",
        )
        .bind(authority)
        .bind(member)
        .bind(service_member_ids())
        .fetch_one(&mut *transaction)
        .await?;
        if other_admins == 0 {
            return Err(StoreError::Conflict {
                code: LAST_GROUP_ADMIN_CODE,
                message: "A group needs at least one admin. Make someone else an admin first.",
            });
        }
    }
    let role = if request.admin { "admin" } else { "member" };
    for (channel, _) in &channels {
        let changed = query(
            "UPDATE cloud_chat_conversation_members \
             SET role = $3, version = version + 1 \
             WHERE conversation_id = $1 AND account_id = $2 AND membership_state = 'active' \
               AND role <> 'owner' AND role <> $3",
        )
        .bind(channel)
        .bind(member)
        .bind(role)
        .execute(&mut *transaction)
        .await?;
        if changed.rows_affected() > 0 {
            super::organization::announce_conversation_change(&mut transaction, *channel).await?;
        }
    }
    let conversation = load_conversation(&mut transaction, authority, account_id).await?;
    record_operation(
        &mut transaction,
        account_id,
        request.client_operation_id,
        OPERATION,
        &request_fingerprint,
        &conversation,
    )
    .await?;
    transaction.commit().await?;
    Ok(conversation)
}

async fn active_role(
    transaction: &mut Transaction<'_, Postgres>,
    conversation_id: Uuid,
    account_id: &str,
) -> Result<Option<String>, StoreError> {
    let role: Option<(String,)> = query_as(
        "SELECT role FROM cloud_chat_conversation_members \
         WHERE conversation_id = $1 AND account_id = $2 AND membership_state = 'active'",
    )
    .bind(conversation_id)
    .bind(account_id)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(role.map(|(role,)| role))
}
