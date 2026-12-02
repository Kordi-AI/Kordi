//! Private decisions anchored to a public group request. Only the confirmed
//! time is written to the shared conversation.
mod actions;
pub(super) mod disclosure;
mod preferences;
use super::{
    agent::AgentRun,
    wire::{error, Rejection},
};
use crate::{auth::routes::CloudSession, server::ServerState};
use axum::{
    extract::{Path, Query, State},
    http::{header::CACHE_CONTROL, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx_core::query_as::query_as;
use sqlx_postgres::PgPool;
use std::sync::Arc;
use uuid::Uuid;

fn invalid(msg: &str) -> Rejection {
    error("invalid_scheduling_request", msg, StatusCode::BAD_REQUEST)
}
fn absent() -> Rejection {
    error(
        "private_request_not_found",
        "This request is unavailable.",
        StatusCode::NOT_FOUND,
    )
}
fn db(_: sqlx_core::Error) -> Rejection {
    error(
        "private_scheduling_unavailable",
        "Could not load the scheduling request.",
        StatusCode::INTERNAL_SERVER_ERROR,
    )
}
fn conflict() -> Rejection {
    error(
        "private_request_changed",
        "This request changed. Refresh and try again.",
        StatusCode::CONFLICT,
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    recipient_account_id: String,
    duration_minutes: i32,
    candidate_starts: Vec<DateTime<Utc>>,
}

pub(super) async fn open(pool: &PgPool, run: &AgentRun, args: Value) -> Result<Value, Rejection> {
    let input: Open = serde_json::from_value(args)
        .map_err(|_| invalid("Supply the recipient, duration, and candidate start times."))?;
    let mut times = input.candidate_starts;
    times.sort_unstable();
    times.dedup();
    if !(2..=8).contains(&times.len())
        || !(5..=480).contains(&input.duration_minutes)
        || times[0] <= Utc::now()
    {
        return Err(invalid(
            "Provide two to eight distinct future times and a duration between 5 and 480 minutes.",
        ));
    }
    if input.recipient_account_id == run.owner
        || crate::system_account::is_service_account(&input.recipient_account_id)
    {
        return Err(absent());
    }
    let (session,request):(String,String)=query_as("SELECT session_id,request_message_id FROM cloud_agent_fallback_runs WHERE run_id=$1 AND owner_account_id=requester_account_id").bind(&run.root).fetch_optional(pool).await.map_err(db)?.ok_or_else(absent)?;
    let (logical, wire) =
        crate::cloud_agent_runtime::runs::request_identity(pool, &session, &request)
            .await
            .map_err(|_| absent())?
            .ok_or_else(absent)?;
    let wire = Uuid::parse_str(&wire).map_err(|_| absent())?;
    let row:Option<(Uuid,)> =query_as("INSERT INTO cloud_private_scheduling(request_id,source_id,logical_id,conversation_id,owner_id,recipient_id,duration,proposed)
        SELECT $1,m.message_id,$3,c.conversation_id,$5,$6,$7,$8 FROM cloud_chat_conversations c
        JOIN cloud_chat_messages m USING(conversation_id)
        WHERE c.conversation_id=$4 AND c.kind='group' AND m.message_id=$2 AND m.sender_account_id=$5 AND m.deleted_at IS NULL
        AND NOT cloud_accounts_blocked_either_way($5,$6)
        AND (SELECT count(*) FROM cloud_chat_conversation_members WHERE conversation_id=$4 AND account_id IN ($5,$6) AND membership_state='active')=2
        ON CONFLICT(source_id) DO UPDATE SET source_id=EXCLUDED.source_id
        WHERE cloud_private_scheduling.recipient_id=EXCLUDED.recipient_id RETURNING request_id")
        .bind(Uuid::new_v4()).bind(wire).bind(logical).bind(run.conversation).bind(&run.owner).bind(input.recipient_account_id).bind(input.duration_minutes).bind(times).fetch_optional(pool).await.map_err(db)?;
    row.ok_or_else(absent)?;
    Ok(
        json!({"status":"private_request_opened","instruction":"End the turn. Participants complete the private scheduling request in this group."}),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Filter {
    session_id: String,
}

pub(crate) async fn list(
    State(state): State<Arc<ServerState>>,
    Extension(actor): Extension<CloudSession>,
    Query(filter): Query<Filter>,
) -> Response {
    match snapshots(state.db_pool(), &filter.session_id, &actor.account_id).await {
        Ok(rows) => ([(CACHE_CONTROL, "private, no-store")], Json(rows)).into_response(),
        Err(e) => *db(e),
    }
}
async fn snapshots(
    pool: &PgPool,
    session: &str,
    account: &str,
) -> Result<Vec<Value>, sqlx_core::Error> {
    let rows = query_as::<_,(Value,)>("SELECT jsonb_build_object(
      'id',s.request_id,'sourceIds',jsonb_build_array(s.source_id,s.logical_id,m.client_message_id),
      'organizer',s.owner_id=$2,'recipientName',COALESCE(NULLIF(r.display_name,''),'Participant'),
      'ownerName',COALESCE(NULLIF(o.display_name,''),'Participant'),'groupTitle',COALESCE(c.group_title,c.shared_title,'Group'),
      'duration',s.duration,'expiresAt',s.expires_at,'chosen',CASE WHEN s.stage='sent' OR (s.stage='ready' AND s.expires_at>now()) THEN s.chosen ELSE NULL END,
      'candidates',CASE WHEN s.expires_at>now() AND (s.stage='waiting' OR (s.stage='review' AND s.owner_id=$2)) THEN s.candidates ELSE '{}'::timestamptz[] END,
      'stage',CASE WHEN s.expires_at<=now() AND s.stage IN ('request','review','waiting','ready') THEN 'expired' ELSE s.stage END,
      'history',CASE WHEN s.owner_id=$2 THEN s.events ELSE '[]'::jsonb END)
      FROM cloud_private_scheduling s JOIN cloud_chat_conversations c USING(conversation_id)
      JOIN cloud_chat_messages m ON m.message_id=s.source_id
      JOIN cloud_accounts r ON r.account_id=s.recipient_id JOIN cloud_accounts o ON o.account_id=s.owner_id
      WHERE (c.legacy_session_id=$1 OR c.conversation_id::text=$1)
      AND (s.owner_id=$2 OR (s.recipient_id=$2 AND s.shared))
      AND m.deleted_at IS NULL AND NOT cloud_accounts_blocked_either_way(s.owner_id,s.recipient_id)
      AND (SELECT count(*) FROM cloud_chat_conversation_members g WHERE g.conversation_id=c.conversation_id AND g.account_id IN(s.owner_id,s.recipient_id) AND g.membership_state='active')=2
      ORDER BY s.created_at DESC").bind(session).bind(account).fetch_all(pool).await?;
    Ok(rows.into_iter().map(|(x,)| x).collect())
}
pub(crate) async fn act(
    State(state): State<Arc<ServerState>>,
    Extension(actor): Extension<CloudSession>,
    Path(id): Path<Uuid>,
    Json(input): Json<actions::Action>,
) -> Response {
    match actions::apply(state.db_pool(), id, &actor.account_id, input).await {
        Ok(result) => ([(CACHE_CONTROL, "private, no-store")], Json(result)).into_response(),
        Err(e) => *e,
    }
}
