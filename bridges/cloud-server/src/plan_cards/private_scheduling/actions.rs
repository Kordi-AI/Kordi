use super::*;
use crate::chat_sync::{models::SendMessageRequest, store::send_message_in_transaction};
use sqlx_core::query::query;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Action {
    Inspect,
    Allow { zone: String },
    Manual { times: Vec<DateTime<Utc>> },
    Share,
    Choose { time: DateTime<Utc> },
    Decline,
    Stop,
    Publish,
}

type SchedulingRow = (
    String,
    String,
    Uuid,
    String,
    Vec<DateTime<Utc>>,
    Vec<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    DateTime<Utc>,
    i32,
    bool,
);

pub(super) async fn apply(
    pool: &PgPool,
    id: Uuid,
    actor: &str,
    input: Action,
) -> Result<Value, Rejection> {
    let mut tx = pool.begin().await.map_err(db)?;
    let (owner,recipient,conversation,stage,proposed,mut candidates,mut chosen,deadline,duration,shared): SchedulingRow = query_as("SELECT s.owner_id,s.recipient_id,s.conversation_id,s.stage,s.proposed,s.candidates,s.chosen,s.expires_at,s.duration,s.shared FROM cloud_private_scheduling s
        JOIN cloud_chat_messages m ON m.message_id=s.source_id AND m.deleted_at IS NULL
        JOIN cloud_chat_conversation_members a ON a.conversation_id=s.conversation_id AND a.account_id=s.owner_id AND a.membership_state='active'
        JOIN cloud_chat_conversation_members b ON b.conversation_id=s.conversation_id AND b.account_id=s.recipient_id AND b.membership_state='active'
        WHERE s.request_id=$1 AND (s.owner_id=$2 OR (s.shared AND s.recipient_id=$2))
        AND NOT cloud_accounts_blocked_either_way(s.owner_id,s.recipient_id)
        FOR UPDATE OF s FOR SHARE OF m,a,b")
        .bind(id).bind(actor).fetch_optional(&mut *tx).await.map_err(db)?.ok_or_else(absent)?;
    let is_owner = actor == owner;
    if is_owner && matches!(input, Action::Publish) && stage == "sent" {
        return Ok(json!({"ok":true}));
    }
    if deadline <= Utc::now() {
        return Err(conflict());
    }
    let mut result = json!({"ok":true});
    let (next, event) = match input {
        Action::Inspect if is_owner && stage == "request" => {
            let memories = preferences::read(&mut tx, &owner).await?;
            result = json!({"preferences":memories});
            (
                "request",
                "You viewed the scheduling preferences available to this request",
            )
        }
        Action::Allow { zone } if is_owner && stage == "request" => {
            let memories = preferences::read(&mut tx, &owner).await?;
            if memories.is_empty() {
                return Err(invalid(
                    "No saved scheduling preference is available. Enter two times instead.",
                ));
            }
            let zone = zone.parse().map_err(|_| invalid("Unknown time zone."))?;
            candidates = preferences::suggest(&proposed, &memories, zone).ok_or_else(|| {
                invalid("Your saved preference needs more detail for automatic suggestions. Enter two times instead.")
            })?;
            if candidates.len() != 2 {
                return Err(invalid(
                    "The suggested times have passed. Enter two future times.",
                ));
            }
            (
                "review",
                "Your Kordi used scheduling preferences to suggest times",
            )
        }
        Action::Manual { times } if is_owner && matches!(stage.as_str(), "review" | "request") => {
            if times.len() != 2 || times[0] == times[1] || times.iter().any(|t| *t <= Utc::now()) {
                return Err(invalid("Enter two different future times."));
            }
            candidates = times;
            ("review", "You entered two candidate times")
        }
        Action::Share
            if is_owner && stage == "review" && candidates.iter().all(|t| *t > Utc::now()) =>
        {
            ("waiting", "Times shared with recipient")
        }
        Action::Choose { time }
            if actor == recipient
                && stage == "waiting"
                && candidates.contains(&time)
                && time > Utc::now() =>
        {
            chosen = Some(time);
            ("ready", "Recipient approved a time for this group")
        }
        Action::Decline if actor == recipient && stage == "waiting" => {
            ("declined", "Recipient declined the request")
        }
        Action::Stop
            if is_owner && matches!(stage.as_str(), "request" | "review" | "waiting" | "ready") =>
        {
            ("stopped", "You stopped the request")
        }
        Action::Publish if is_owner && stage == "ready" => {
            let start = chosen.filter(|t| *t > Utc::now()).ok_or_else(conflict)?;
            let end = start + chrono::Duration::minutes(i64::from(duration));
            let text = format!(
                "Agreed meeting time: {} to {} UTC ({} minutes).",
                start.format("%a, %d %b %Y %H:%M"),
                end.format("%d %b %H:%M"),
                duration
            );
            let message = SendMessageRequest {
                client_message_id: id,
                kind: "text".into(),
                content: json!({"schema":1,"blocks":[{"type":"text","text":text}],"legacy_attachments":[]}),
                reply_to_message_id: None,
                attachment_ids: vec![],
            };
            send_message_in_transaction(&mut tx, &owner, conversation, message)
                .await
                .map_err(|_| conflict())?;
            ("sent", "You published the agreed time to the group")
        }
        _ => return Err(conflict()),
    };
    // Check wall-clock time after acquiring locks and before committing the
    // message and transition together. A failed deadline rolls back both.
    let updated=query("UPDATE cloud_private_scheduling SET stage=$2,candidates=$3,chosen=$4,shared=$5,
       events=events||jsonb_build_array(jsonb_build_object('description',$6::text,'at',clock_timestamp()))
       WHERE request_id=$1 AND expires_at>clock_timestamp()")
       .bind(id).bind(next).bind(candidates).bind(chosen).bind(shared||next=="waiting").bind(event)
       .execute(&mut *tx).await.map_err(db)?;
    if updated.rows_affected() != 1 {
        return Err(conflict());
    }
    tx.commit().await.map_err(db)?;
    Ok(result)
}
