//! First-party disclosure. A tool requests permission using public metadata.
//! The private reviewer selects or edits an exact excerpt before delivery.
use super::*;
use crate::chat_sync::{models::SendMessageRequest, store::send_message_in_transaction};
use crate::cloud_agent_runtime::runs::exchanges::handoff;
use kordi_tools::memory_categories::{is_memory_category, MAX_MEMORY_CATEGORIES};
use sqlx_core::query::query;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    purpose: String,
    categories: Vec<String>,
    audience: String,
    source: Option<String>,
    recipient_account_id: Option<String>,
}

pub(crate) async fn open(
    pool: &PgPool,
    run: &AgentRun,
    arguments: Value,
) -> Result<Value, Rejection> {
    let input: Request = serde_json::from_value(arguments)
        .map_err(|_| invalid("Provide a purpose, categories and an audience."))?;
    let purpose = input.purpose.trim();
    let mut categories = input.categories;
    categories.sort();
    categories.dedup();
    if purpose.is_empty()
        || purpose.chars().count() > 200
        || purpose.chars().any(char::is_control)
        || !(1..=MAX_MEMORY_CATEGORIES).contains(&categories.len())
        || !categories.iter().all(|c| is_memory_category(c))
    {
        return Err(invalid(
            "Choose a specific purpose and up to three personal context categories.",
        ));
    }
    let data_source = input.source.as_deref().unwrap_or("memory");
    match data_source {
        "profile"
            if categories
                .iter()
                .all(|v| matches!(v.as_str(), "location_context" | "coordination_context")) => {}
        "memory" => {}
        _ => {
            return Err(invalid(
                "Profile fields support location and time zone only.",
            ))
        }
    }
    let recipient = match (
        input.audience.as_str(),
        input.recipient_account_id.as_deref(),
    ) {
        ("member", Some(person))
            if person != run.owner && !crate::system_account::is_service_account(person) =>
        {
            person
        }
        ("conversation", None) => &run.owner,
        _ => return Err(invalid("Choose this conversation or one other member.")),
    };
    let (session, source, requester): (String, String, String) = query_as(
        "SELECT session_id,request_message_id,requester_account_id FROM cloud_agent_fallback_runs WHERE run_id=$1")
        .bind(&run.root).fetch_one(pool).await.map_err(db)?;
    let (logical, wire) =
        crate::cloud_agent_runtime::runs::request_identity(pool, &session, &source)
            .await
            .map_err(|_| absent())?
            .ok_or_else(absent)?;
    let wire = Uuid::parse_str(&wire).map_err(|_| absent())?;
    let opened = query(
        "INSERT INTO cloud_context_requests(request_id,source_id,logical_id,conversation_id,owner_id,recipient_id,
          purpose,categories,audience,client_id,data_source,original_members)
         SELECT $1,m.message_id,$3,m.conversation_id,$5,$6,$7,$8,$9,$10,$12,
           ARRAY(SELECT account_id FROM cloud_chat_conversation_members WHERE conversation_id=$4 AND membership_state='active' ORDER BY account_id)
         FROM cloud_chat_messages m
         JOIN cloud_chat_conversation_members recipient ON recipient.conversation_id=m.conversation_id AND recipient.account_id=$6 AND recipient.membership_state='active'
         WHERE m.message_id=$2 AND m.conversation_id=$4 AND m.sender_account_id=$11 AND m.deleted_at IS NULL
           AND NOT cloud_accounts_blocked_either_way($5,$6)
         ON CONFLICT(source_id,owner_id,client_id,purpose,categories,data_source,audience,recipient_id)
         DO UPDATE SET source_id=EXCLUDED.source_id")
        .bind(Uuid::new_v4()).bind(wire).bind(logical).bind(run.conversation).bind(&run.owner).bind(recipient)
        .bind(purpose).bind(categories).bind(input.audience).bind(&run.agent).bind(requester).bind(data_source)
        .execute(pool).await.map_err(db)?;
    if opened.rows_affected() != 1 {
        return Err(conflict());
    }
    Ok(json!({"status":"context_requested"}))
}

// Account-bound visibility applies even when a caller guesses a request ID.
// The source sender is the authenticated requester who opened the task.
const ACTIVE: &str = " FROM cloud_context_requests s JOIN cloud_chat_messages m ON m.message_id=s.source_id
 JOIN cloud_chat_conversations c ON c.conversation_id=s.conversation_id
 JOIN cloud_chat_conversation_members a ON a.conversation_id=c.conversation_id AND a.account_id=s.owner_id AND a.membership_state='active'
 JOIN cloud_chat_conversation_members b ON b.conversation_id=c.conversation_id AND b.account_id=s.recipient_id AND b.membership_state='active'
 JOIN cloud_chat_conversation_members q ON q.conversation_id=c.conversation_id AND q.account_id=m.sender_account_id AND q.membership_state='active'
 JOIN cloud_accounts sender ON sender.account_id=m.sender_account_id
 JOIN cloud_accounts person ON person.account_id=s.recipient_id
 WHERE m.deleted_at IS NULL
 AND NOT cloud_accounts_blocked_either_way(s.owner_id,s.recipient_id)
 AND NOT cloud_accounts_blocked_either_way(s.owner_id,m.sender_account_id) ";

pub(crate) async fn list(
    State(state): State<Arc<ServerState>>,
    Extension(actor): Extension<CloudSession>,
    Query(filter): Query<Filter>,
) -> Response {
    let sql = format!("SELECT jsonb_build_object('kind','disclosure','id',s.request_id,'sourceIds',jsonb_build_array(s.source_id,s.logical_id,m.client_message_id),
      'organizer',s.owner_id=$2,'dataSource',CASE WHEN s.owner_id=$2 THEN s.data_source END,'purpose',CASE WHEN s.owner_id=$2 THEN s.purpose END,'audience',CASE WHEN s.audience='conversation' THEN COALESCE(NULLIF(c.group_title,''),NULLIF(c.shared_title,''),'this conversation') ELSE person.display_name END,
      'requester',CASE WHEN s.owner_id=$2 THEN sender.display_name END,'client',CASE WHEN s.owner_id=$2 THEN COALESCE((SELECT name FROM cloud_agent_definitions WHERE agent_id=s.client_id),'Your Kordi') END,'canStop',(s.owner_id=$2 AND s.audience='member' AND s.stage='sent' AND s.expires_at>now()),'categories',CASE WHEN s.owner_id=$2 THEN s.categories ELSE ARRAY[]::text[] END,
      'stage',CASE WHEN s.expires_at<=now() AND (s.stage IN ('request','review') OR (s.stage='sent' AND s.audience='member')) THEN 'expired' ELSE s.stage END,
      'expiresAt',s.expires_at,'result',CASE WHEN s.stage='sent' AND (s.audience='conversation' OR s.expires_at>now()) THEN s.approved_text END,
      'history',CASE WHEN s.owner_id=$2 THEN s.events ELSE '[]'::jsonb END)
      {ACTIVE} AND (c.legacy_session_id=$1 OR c.conversation_id::text=$1)
      AND (s.owner_id=$2 OR (s.audience='member' AND s.recipient_id=$2 AND s.stage='sent' AND s.expires_at>now()))
      ORDER BY s.created_at DESC");
    match query_as::<_, (Value,)>(&sql)
        .bind(&filter.session_id)
        .bind(&actor.account_id)
        .fetch_all(state.db_pool())
        .await
    {
        Ok(rows) => {
            let mut requests = match super::snapshots(
                state.db_pool(),
                &filter.session_id,
                &actor.account_id,
            )
            .await
            {
                Ok(rows) => rows,
                Err(e) => return *db(e),
            };
            match handoff::list(state.db_pool(), &actor.account_id, &filter.session_id).await {
                Ok(handoffs) => requests.extend(handoffs),
                Err(e) => return *db(e),
            }
            requests.extend(rows.into_iter().map(|r| r.0));
            ([(CACHE_CONTROL, "private, no-store")], Json(requests)).into_response()
        }
        Err(e) => *db(e),
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Decision {
    Allow,
    Manual,
    Disclose { text: String },
    Stop,
    ApproveHandoff { text: String },
    DeclineHandoff,
}

pub(crate) async fn act(
    State(state): State<Arc<ServerState>>,
    Extension(actor): Extension<CloudSession>,
    Path(id): Path<Uuid>,
    Json(input): Json<Decision>,
) -> Response {
    let outcome = match input {
        Decision::ApproveHandoff { text } => {
            handoff::decide(state.db_pool(), &actor.account_id, id, Some(&text))
                .await
                .map_err(|_| absent())
        }
        Decision::DeclineHandoff => handoff::decide(state.db_pool(), &actor.account_id, id, None)
            .await
            .map_err(|_| absent()),
        other => decide(state.db_pool(), id, &actor.account_id, other).await,
    };
    match outcome {
        Ok(value) => ([(CACHE_CONTROL, "private, no-store")], Json(value)).into_response(),
        Err(e) => *e,
    }
}

type DisclosureRow = (
    String,
    String,
    Vec<String>,
    String,
    Uuid,
    DateTime<Utc>,
    Option<String>,
    bool,
);

async fn decide(pool: &PgPool, id: Uuid, owner: &str, input: Decision) -> Result<Value, Rejection> {
    let mut tx = pool.begin().await.map_err(db)?;
    // Membership writers and message publication lock the conversation first.
    // Read the audience in a fresh statement after acquiring that lock.
    let _: (Uuid,) = query_as(
        "SELECT c.conversation_id FROM cloud_chat_conversations c
        JOIN cloud_context_requests s USING(conversation_id)
        WHERE s.request_id=$1 AND s.owner_id=$2 FOR UPDATE OF c",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?
    .ok_or_else(absent)?;
    let sql=format!("SELECT s.stage,s.audience,s.categories,s.data_source,s.conversation_id,s.expires_at,s.approved_text,
      s.original_members=ARRAY(SELECT account_id FROM cloud_chat_conversation_members WHERE conversation_id=c.conversation_id AND membership_state='active' ORDER BY account_id)
      {ACTIVE} AND s.request_id=$1 AND s.owner_id=$2 FOR UPDATE OF s FOR SHARE OF m,a,b,q");
    let (stage, audience, categories, data_source, conversation, deadline, approved, same_members): DisclosureRow = query_as(&sql)
        .bind(id)
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
        .ok_or_else(absent)?;
    if let Decision::Disclose { text } = &input {
        if stage == "sent" && approved.as_deref() == Some(text.trim()) {
            return Ok(json!({"ok":true}));
        }
    }
    if deadline <= Utc::now() {
        return Err(conflict());
    }
    let mut response = json!({"ok":true});
    let mut result = None;
    let (next, event) = match input {
        Decision::Allow if matches!(stage.as_str(), "request" | "review") => {
            let entries = if data_source == "profile" {
                let (location, zone): (Option<String>, Option<String>) = query_as(
                    "SELECT CASE WHEN 'location_context'=ANY($2) THEN NULLIF(location,'') END,
                            CASE WHEN 'coordination_context'=ANY($2) THEN NULLIF(time_zone,'') END FROM cloud_accounts WHERE account_id=$1")
                    .bind(owner).bind(&categories).fetch_one(&mut *tx).await.map_err(db)?;
                location.into_iter().chain(zone).collect()
            } else {
                preferences::read_categories(&mut tx, owner, &categories).await?
            };
            let count = entries.len();
            response = json!({"entries":entries});
            (
                "review",
                format!("You privately reviewed {count} matching saved entries"),
            )
        }
        Decision::Manual if stage == "request" => (
            "review",
            "You chose to write a response without reading saved context".into(),
        ),
        Decision::Stop
            if matches!(stage.as_str(), "request" | "review")
                || (stage == "sent" && audience == "member") =>
        {
            ("stopped", "You stopped access to this request".into())
        }
        Decision::Disclose { text } if stage == "review" => {
            let text = text.trim();
            if text.is_empty() || text.chars().count() > 2000 || text.starts_with("kordi-cloud-") {
                return Err(invalid(
                    "Enter up to 2,000 characters of plain text to share.",
                ));
            }
            if audience == "conversation" {
                if !same_members {
                    return Err(invalid("Conversation membership changed. Start a new request to review its audience."));
                }
                let message = SendMessageRequest {
                    client_message_id: id,
                    kind: "text".into(),
                    content: json!({"schema":1,"blocks":[{"type":"text","text":text}],"legacy_attachments":[]}),
                    reply_to_message_id: None,
                    attachment_ids: vec![],
                };
                send_message_in_transaction(&mut tx, owner, conversation, message)
                    .await
                    .map_err(|_| conflict())?;
            }
            result = Some(text.to_owned());
            ("sent", "You approved and shared the exact response".into())
        }
        _ => return Err(conflict()),
    };
    let updated=query("UPDATE cloud_context_requests SET stage=$2,approved_text=$3,events=events||jsonb_build_array(jsonb_build_object('at',clock_timestamp(),'description',$4::text))
        WHERE request_id=$1 AND expires_at>clock_timestamp()")
        .bind(id).bind(next).bind(result).bind(event).execute(&mut *tx).await.map_err(db)?;
    if updated.rows_affected() != 1 {
        return Err(conflict());
    }
    tx.commit().await.map_err(db)?;
    Ok(response)
}
