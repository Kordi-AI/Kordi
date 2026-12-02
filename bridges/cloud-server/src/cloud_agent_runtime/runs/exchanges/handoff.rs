//! An owner's private agent can read material under its existing private
//! permissions. Changing the receiving agent requires an exact-text review.
use super::store::{self, Parent, Target};
use super::*;
use sqlx_core::transaction::Transaction;
use sqlx_postgres::Postgres;

const PRIVATE: &str = " FROM cloud_private_agent_handoffs h
 JOIN cloud_agent_fallback_runs r ON r.run_id=h.parent_run
 JOIN cloud_chat_messages m ON m.message_id=h.source_id
 JOIN cloud_chat_conversations c ON c.conversation_id=m.conversation_id
 WHERE h.owner_id=$1 AND c.kind='ai' AND c.created_by_account_id=$1
 AND m.deleted_at IS NULL AND m.sender_account_id=$1 AND r.cancel_requested_at IS NULL
 AND r.status NOT IN ('failed','cancelled') AND r.requester_account_id=r.owner_account_id
 AND NOT EXISTS (SELECT 1 FROM cloud_chat_conversation_members x WHERE x.conversation_id=c.conversation_id AND x.account_id<>$1)
 AND EXISTS (SELECT 1 FROM cloud_chat_conversation_members x WHERE x.conversation_id=c.conversation_id AND x.account_id=$1 AND x.membership_state='active')";

pub(super) async fn open(
    pool: &PgPool,
    parent: &Parent,
    target: &Target,
    key: &str,
    draft: &str,
) -> RunResult<Value> {
    if parent.owner != parent.requester
        || parent.owner != target.owner_account_id
        || parent.child
        || parent.answering.is_some()
        || draft.chars().count() > 2000
    {
        return Err(RunError::ContextUnavailable(
            "Open a new private request and propose up to 2,000 characters for this agent.",
        ));
    }
    let (source, purpose): (String,String) = query_as("SELECT request_message_id, left(COALESCE(NULLIF(prompt,''),'Help with this private request'),200) FROM cloud_agent_fallback_runs WHERE run_id=$1 AND connector_audience='owner_private'")
        .bind(&parent.run).fetch_optional(pool).await?.ok_or(RunError::NotFound)?;
    let (logical, wire) = super::super::request_identity(pool, &parent.session, &source)
        .await?
        .ok_or(RunError::NotFound)?;
    let (approval_id,): (Uuid,) = query_as("INSERT INTO cloud_private_agent_handoffs(id,parent_run,source_id,logical_id,owner_id,target_agent,target_owner,purpose,draft,request_key)
        SELECT $1,$2,m.message_id,$4,$5,$6,$7,$8,$9,$10 FROM cloud_chat_messages m JOIN cloud_chat_conversations c USING(conversation_id)
        WHERE m.message_id=$3 AND m.deleted_at IS NULL AND m.sender_account_id=$5 AND c.kind='ai' AND c.created_by_account_id=$5
        AND NOT EXISTS (SELECT 1 FROM cloud_chat_conversation_members x WHERE x.conversation_id=c.conversation_id AND x.account_id<>$5)
        ON CONFLICT(parent_run,request_key) DO UPDATE SET source_id=EXCLUDED.source_id
        WHERE cloud_private_agent_handoffs.parent_run=EXCLUDED.parent_run AND cloud_private_agent_handoffs.target_agent=EXCLUDED.target_agent
          AND cloud_private_agent_handoffs.draft=EXCLUDED.draft AND cloud_private_agent_handoffs.stage='review' AND cloud_private_agent_handoffs.expires_at>now() RETURNING id")
        .bind(Uuid::new_v4()).bind(&parent.run).bind(Uuid::parse_str(&wire).map_err(|_| RunError::NotFound)?).bind(logical)
        .bind(&parent.owner).bind(&target.agent_id).bind(&target.owner_account_id).bind(purpose).bind(draft).bind(key).fetch_optional(pool).await?.ok_or(RunError::NotFound)?;
    Ok(
        json!({"requestId":approval_id,"target":target,"status":"owner_approval_requested","message":"The owner can edit and approve the exact handoff in this chat. End this turn without sending or repeating the draft."}),
    )
}

pub(crate) async fn list(
    pool: &PgPool,
    owner: &str,
    session: &str,
) -> Result<Vec<Value>, sqlx_core::Error> {
    let sql=format!("SELECT jsonb_build_object('kind','disclosure','handoff',true,'id',h.id,'sourceIds',jsonb_build_array(h.source_id,h.logical_id,m.client_message_id),
        'organizer',true,'purpose',h.purpose,'requester',(SELECT display_name FROM cloud_accounts WHERE account_id=$1),
        'client',COALESCE((SELECT name FROM cloud_agent_definitions WHERE agent_id=r.execution_agent_id),'Your Kordi'),
        'audience',COALESCE((SELECT name FROM cloud_agent_definitions WHERE agent_id=h.target_agent),'Kordi') || ' (' || (SELECT display_name FROM cloud_accounts WHERE account_id=h.target_owner) || ')',
        'categories',ARRAY[]::text[],'canStop',false,'expiresAt',h.expires_at,'result',h.approved_text,
        'draft',CASE WHEN h.stage='review' AND h.expires_at>now() THEN h.draft END,
        'stage',CASE WHEN h.stage='review' AND h.expires_at<=now() THEN 'expired' ELSE h.stage END,
        'history',CASE WHEN h.decided_at IS NULL THEN '[]'::jsonb ELSE jsonb_build_array(jsonb_build_object('at',h.decided_at,'description',CASE WHEN h.stage='sent' THEN 'You approved the text for this agent' ELSE 'You declined the handoff' END)) END)
        {PRIVATE} AND (c.legacy_session_id=$2 OR c.conversation_id::text=$2)");
    Ok(query_as::<_, (Value,)>(&sql)
        .bind(owner)
        .bind(session)
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|r| r.0)
        .collect())
}

pub(crate) async fn decide(
    pool: &PgPool,
    owner: &str,
    id: Uuid,
    text: Option<&str>,
) -> RunResult<Value> {
    let sql =
        format!("SELECT h.parent_run,h.target_agent,h.stage,h.approved_text {PRIVATE} AND h.id=$2");
    let (run, agent, stage, approved): (String, String, String, Option<String>) = query_as(&sql)
        .bind(owner)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(RunError::NotFound)?;
    if let Some(text) = text {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 2000 {
            return Err(RunError::NotFound);
        }
        if stage == "sent" && approved.as_deref() == Some(text) {
            return Ok(json!({"ok":true}));
        }
        let parent = store::authorize(pool, &run, None).await?;
        let targets = store::directory(pool, &parent).await?;
        let target = targets
            .iter()
            .find(|t| t.agent_id == agent && t.owner_account_id == owner)
            .ok_or(RunError::NotFound)?;
        store::send_agent(
            pool,
            &parent,
            target,
            &id.to_string(),
            text,
            store::SendAuthority::OwnerApproval(id),
        )
        .await?;
    } else {
        let updated=query("UPDATE cloud_private_agent_handoffs SET stage='stopped',draft='',decided_at=clock_timestamp() WHERE id=$1 AND owner_id=$2 AND stage='review' AND expires_at>clock_timestamp()")
            .bind(id).bind(owner).execute(pool).await?;
        if updated.rows_affected() != 1 && stage != "stopped" {
            return Err(RunError::NotFound);
        }
    }
    Ok(json!({"ok":true}))
}

pub(super) async fn consume(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    parent: &Parent,
    target: &Target,
    text: &str,
) -> RunResult<()> {
    let sql=format!("SELECT h.id {PRIVATE} AND h.id=$2 AND h.target_agent=$3 AND h.target_owner=$1 AND h.parent_run=$4 AND h.stage='review' FOR UPDATE OF h,c FOR SHARE OF m,r");
    query_as::<_, (Uuid,)>(&sql)
        .bind(&parent.owner)
        .bind(id)
        .bind(&target.agent_id)
        .bind(&parent.run)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(RunError::NotFound)?;
    let updated=query("UPDATE cloud_private_agent_handoffs SET stage='sent',draft='',approved_text=$2,decided_at=clock_timestamp() WHERE id=$1 AND expires_at>clock_timestamp()")
        .bind(id).bind(text).execute(&mut **tx).await?;
    if updated.rows_affected() != 1 {
        return Err(RunError::NotFound);
    }
    Ok(())
}
