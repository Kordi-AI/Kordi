use chrono::{Duration, Utc};
use serde_json::Value;
use sqlx_core::query::query;
use sqlx_core::query_as::query_as;
use sqlx_postgres::PgPool;

use super::mailer::SupportMailer;

const MAX_ATTEMPTS: i32 = 8;
const STALE_CLAIM: Duration = Duration::minutes(5);

#[derive(Debug, Clone)]
pub struct NewSupportTicket<'a> {
    pub account_id: &'a str,
    pub category: &'a str,
    pub subject: &'a str,
    pub description: &'a str,
    pub session_id: Option<&'a str>,
    pub diagnostics: Value,
    pub client_submission_id: &'a str,
}

#[derive(Debug, Clone)]
pub struct StoredSupportTicket {
    pub ticket_id: String,
    pub created_at: String,
    pub notification_status: String,
    pub created: bool,
}

#[derive(Debug, Clone)]
pub struct SupportTicketForDelivery {
    pub ticket_id: String,
    pub account_id: String,
    pub category: String,
    pub subject: String,
    pub description: String,
    pub session_id: Option<String>,
    pub diagnostics: Value,
    pub created_at: String,
    pub display_name: Option<String>,
    pub primary_email: Option<String>,
    pub notification_attempts: i32,
    claimed_at: String,
}

type DeliveryRow = (
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Value,
    String,
    Option<String>,
    Option<String>,
    i32,
    String,
);

fn delivery_row(row: DeliveryRow) -> SupportTicketForDelivery {
    SupportTicketForDelivery {
        ticket_id: row.0,
        account_id: row.1,
        category: row.2,
        subject: row.3,
        description: row.4,
        session_id: row.5,
        diagnostics: row.6,
        created_at: row.7,
        display_name: row.8,
        primary_email: row.9,
        notification_attempts: row.10,
        claimed_at: row.11,
    }
}

pub async fn create_ticket(
    pool: &PgPool,
    input: NewSupportTicket<'_>,
) -> Result<StoredSupportTicket, sqlx_core::Error> {
    let ticket_id = format!("support_{}", uuid::Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let row: (String, String, String, bool) = query_as(
        "INSERT INTO cloud_support_tickets (
             ticket_id, account_id, category, subject, description, session_id,
             diagnostics_json, client_submission_id, notification_status,
             notification_attempts, next_notification_attempt_at, created_at, updated_at
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending', 0, $9, $9, $9)
         ON CONFLICT (account_id, client_submission_id) DO UPDATE
         SET client_submission_id = cloud_support_tickets.client_submission_id
         RETURNING ticket_id, created_at, notification_status, ticket_id = $1",
    )
    .bind(&ticket_id)
    .bind(input.account_id)
    .bind(input.category)
    .bind(input.subject)
    .bind(input.description)
    .bind(input.session_id)
    .bind(input.diagnostics)
    .bind(input.client_submission_id)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    Ok(StoredSupportTicket {
        ticket_id: row.0,
        created_at: row.1,
        notification_status: row.2,
        created: row.3,
    })
}

pub async fn ticket_by_submission_id(
    pool: &PgPool,
    account_id: &str,
    client_submission_id: &str,
) -> Result<Option<StoredSupportTicket>, sqlx_core::Error> {
    let row: Option<(String, String, String)> = query_as(
        "SELECT ticket_id, created_at, notification_status
         FROM cloud_support_tickets
         WHERE account_id = $1 AND client_submission_id = $2",
    )
    .bind(account_id)
    .bind(client_submission_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| StoredSupportTicket {
        ticket_id: row.0,
        created_at: row.1,
        notification_status: row.2,
        created: false,
    }))
}

async fn claim_ticket(
    pool: &PgPool,
    ticket_id: Option<&str>,
) -> Result<Option<SupportTicketForDelivery>, sqlx_core::Error> {
    let now = Utc::now();
    let stale_sending = (now - STALE_CLAIM).to_rfc3339();
    let now = now.to_rfc3339();
    let row = query_as::<_, DeliveryRow>(
        "WITH candidate AS (
             SELECT t.ticket_id
             FROM cloud_support_tickets t
             WHERE ($1::TEXT IS NULL OR t.ticket_id = $1)
               AND t.notification_attempts < $4
               AND (
                    (t.notification_status = 'pending' AND t.next_notification_attempt_at <= $2)
                    OR (t.notification_status = 'sending' AND t.updated_at <= $3)
               )
             ORDER BY t.created_at ASC
             FOR UPDATE SKIP LOCKED
             LIMIT 1
         )
         UPDATE cloud_support_tickets t
         SET notification_status = 'sending',
             notification_attempts = t.notification_attempts + 1,
             next_notification_attempt_at = NULL,
             updated_at = $2
         FROM candidate
         WHERE t.ticket_id = candidate.ticket_id
         RETURNING t.ticket_id, t.account_id, t.category, t.subject, t.description,
             t.session_id, t.diagnostics_json, t.created_at,
             (SELECT display_name FROM cloud_accounts WHERE account_id = t.account_id),
             (SELECT primary_email FROM cloud_accounts WHERE account_id = t.account_id),
             t.notification_attempts, t.updated_at",
    )
    .bind(ticket_id)
    .bind(&now)
    .bind(&stale_sending)
    .bind(MAX_ATTEMPTS)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(delivery_row))
}

pub(super) async fn expire_exhausted_notifications(pool: &PgPool) -> Result<(), sqlx_core::Error> {
    let now = Utc::now();
    query(
        "UPDATE cloud_support_tickets
         SET notification_status = 'failed', next_notification_attempt_at = NULL,
             notification_error = COALESCE(notification_error, 'Final delivery attempt expired'),
             updated_at = $2
         WHERE notification_attempts >= $1
           AND (notification_status = 'pending'
                OR (notification_status = 'sending' AND updated_at <= $3))",
    )
    .bind(MAX_ATTEMPTS)
    .bind(now.to_rfc3339())
    .bind((now - STALE_CLAIM).to_rfc3339())
    .execute(pool)
    .await?;
    Ok(())
}

fn retry_delay_minutes(attempts: i32) -> i64 {
    match attempts {
        0 | 1 => 1,
        2 => 5,
        3 => 15,
        4 => 60,
        _ => 360,
    }
}

pub async fn deliver_ticket(
    pool: &PgPool,
    mailer: &SupportMailer,
    ticket_id: Option<&str>,
) -> Result<bool, sqlx_core::Error> {
    let Some(ticket) = claim_ticket(pool, ticket_id).await? else {
        return Ok(false);
    };
    let result = mailer.send(&ticket).await;
    finish_delivery(pool, &ticket, result).await?;
    Ok(true)
}

async fn finish_delivery(
    pool: &PgPool,
    ticket: &SupportTicketForDelivery,
    result: Result<(), String>,
) -> Result<(), sqlx_core::Error> {
    match result {
        Ok(()) => {
            let now = Utc::now().to_rfc3339();
            query(
                "UPDATE cloud_support_tickets
                 SET notification_status = 'sent', notification_error = NULL,
                     notified_at = $3, updated_at = $3
                 WHERE ticket_id = $1 AND notification_status = 'sending' AND updated_at = $2",
            )
            .bind(&ticket.ticket_id)
            .bind(&ticket.claimed_at)
            .bind(&now)
            .execute(pool)
            .await?;
        }
        Err(error) => {
            let now = Utc::now();
            let (status, next) = if ticket.notification_attempts >= MAX_ATTEMPTS {
                ("failed", None)
            } else {
                let delay = Duration::minutes(retry_delay_minutes(ticket.notification_attempts));
                ("pending", Some((now + delay).to_rfc3339()))
            };
            let safe_error = error.chars().take(500).collect::<String>();
            query(
                "UPDATE cloud_support_tickets
                 SET notification_status = $3, notification_error = $4,
                     next_notification_attempt_at = $5, updated_at = $6
                 WHERE ticket_id = $1 AND notification_status = 'sending' AND updated_at = $2",
            )
            .bind(&ticket.ticket_id)
            .bind(&ticket.claimed_at)
            .bind(status)
            .bind(safe_error)
            .bind(next)
            .bind(now.to_rfc3339())
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_retry_backoff_is_bounded() {
        assert_eq!(retry_delay_minutes(1), 1);
        assert_eq!(retry_delay_minutes(2), 5);
        assert_eq!(retry_delay_minutes(3), 15);
        assert_eq!(retry_delay_minutes(4), 60);
        assert_eq!(retry_delay_minutes(7), 360);
    }

    async fn test_account(pool: &PgPool) -> String {
        let suffix = uuid::Uuid::new_v4().simple().to_string();
        let account_id = format!("acct_support_test_{suffix}");
        let now = Utc::now().to_rfc3339();
        let avatar_url = crate::avatars::generated_avatar_marker(
            crate::avatars::HUMAN_AVATAR_STYLE,
            &account_id,
            1,
        );
        query(
            "INSERT INTO cloud_accounts (
                 account_id, display_name, primary_email, avatar_url, created_at, updated_at,
                 avatar_source, avatar_style, avatar_seed, avatar_renderer_version, avatar_version,
                 avatar_updated_at
             ) VALUES ($1, 'Support test', NULL, $2, $3, $3, 'generated', $4, $1, $5, 1, $3)",
        )
        .bind(&account_id)
        .bind(&avatar_url)
        .bind(&now)
        .bind(crate::avatars::HUMAN_AVATAR_STYLE)
        .bind(crate::avatars::AVATAR_RENDERER_VERSION)
        .execute(pool)
        .await
        .unwrap();
        account_id
    }

    fn ticket_input<'a>(account_id: &'a str, submission_id: &'a str) -> NewSupportTicket<'a> {
        NewSupportTicket {
            account_id,
            category: "issue",
            subject: "The approval card reopened",
            description: "The same proposal must retain its terminal state.",
            session_id: Some("session:support"),
            diagnostics: serde_json::json!({}),
            client_submission_id: submission_id,
        }
    }

    async fn remove_test_account(pool: &PgPool, account_id: &str) {
        query("DELETE FROM cloud_accounts WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await
            .unwrap();
    }

    async fn test_pool() -> Option<PgPool> {
        let database_url = std::env::var("DATABASE_URL").ok()?;
        Some(crate::pg::init_pool(&database_url).await.unwrap())
    }

    #[tokio::test]
    async fn submissions_are_idempotent_and_sent_delivery_is_terminal() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let account_id = test_account(&pool).await;
        let submission_id = "desktop:test:sent";
        let input = || ticket_input(&account_id, submission_id);
        let (first, second) =
            tokio::join!(create_ticket(&pool, input()), create_ticket(&pool, input()),);
        let first = first.unwrap();
        let second = second.unwrap();
        assert_eq!(first.ticket_id, second.ticket_id);
        assert_ne!(first.created, second.created);

        let restored = ticket_by_submission_id(&pool, &account_id, submission_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restored.ticket_id, first.ticket_id);
        assert!(!restored.created);
        assert!(ticket_by_submission_id(&pool, "acct_other", submission_id)
            .await
            .unwrap()
            .is_none());

        query(
            "UPDATE cloud_support_tickets
             SET notification_status = 'sent', updated_at = $2
             WHERE ticket_id = $1",
        )
        .bind(&restored.ticket_id)
        .bind(Utc::now().to_rfc3339())
        .execute(&pool)
        .await
        .unwrap();
        assert!(claim_ticket(&pool, Some(&restored.ticket_id))
            .await
            .unwrap()
            .is_none());

        let repeated = create_ticket(&pool, input()).await.unwrap();
        assert_eq!(repeated.ticket_id, restored.ticket_id);
        assert_eq!(repeated.notification_status, "sent");
        assert!(!repeated.created);

        remove_test_account(&pool, &account_id).await;
    }

    async fn notification_state(
        pool: &PgPool,
        ticket_id: &str,
    ) -> (String, i32, Option<String>, Option<String>) {
        query_as(
            "SELECT notification_status, notification_attempts, notification_error,
                    next_notification_attempt_at FROM cloud_support_tickets WHERE ticket_id = $1",
        )
        .bind(ticket_id)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn requeue(pool: &PgPool, ticket_id: &str) -> bool {
        let (queued,): (bool,) = query_as("SELECT kordi_support_requeue_notification($1)")
            .bind(ticket_id)
            .fetch_one(pool)
            .await
            .unwrap();
        queued
    }

    #[tokio::test]
    async fn earlier_failure_backs_off_and_final_failure_can_be_requeued_once() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let account_id = test_account(&pool).await;
        let submission_id = "desktop:test:requeue";
        let ticket = create_ticket(&pool, ticket_input(&account_id, submission_id))
            .await
            .unwrap();
        let ticket_id = &ticket.ticket_id;
        query("UPDATE cloud_support_tickets SET notification_attempts = 6 WHERE ticket_id = $1")
            .bind(ticket_id)
            .execute(&pool)
            .await
            .unwrap();

        let seventh = claim_ticket(&pool, Some(ticket_id)).await.unwrap().unwrap();
        assert_eq!(seventh.notification_attempts, 7);
        let before = Utc::now();
        finish_delivery(&pool, &seventh, Err("SMTP unavailable".into()))
            .await
            .unwrap();
        let (status, attempts, error, next) = notification_state(&pool, ticket_id).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref()),
            ("pending", 7, Some("SMTP unavailable"))
        );
        let next = chrono::DateTime::parse_from_rfc3339(&next.unwrap()).unwrap();
        assert!(next >= before + Duration::hours(6) && next <= Utc::now() + Duration::hours(6));
        assert!(claim_ticket(&pool, Some(ticket_id))
            .await
            .unwrap()
            .is_none());
        assert!(!requeue(&pool, ticket_id).await);

        query("UPDATE cloud_support_tickets SET next_notification_attempt_at = created_at WHERE ticket_id = $1")
            .bind(ticket_id)
            .execute(&pool)
            .await
            .unwrap();
        let eighth = claim_ticket(&pool, Some(ticket_id)).await.unwrap().unwrap();
        assert_eq!(eighth.notification_attempts, 8);
        finish_delivery(&pool, &eighth, Err("Final SMTP failure".into()))
            .await
            .unwrap();
        let (status, attempts, error, next) = notification_state(&pool, ticket_id).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref(), next),
            ("failed", 8, Some("Final SMTP failure"), None)
        );
        assert!(claim_ticket(&pool, Some(ticket_id))
            .await
            .unwrap()
            .is_none());
        let receipt = ticket_by_submission_id(&pool, &account_id, submission_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (&receipt.ticket_id, receipt.notification_status.as_str()),
            (ticket_id, "failed")
        );

        let (a, b) = tokio::join!(requeue(&pool, ticket_id), requeue(&pool, ticket_id));
        assert_ne!(a, b);
        let recovered = claim_ticket(&pool, Some(ticket_id)).await.unwrap().unwrap();
        assert_eq!(recovered.notification_attempts, 1);
        assert_eq!(
            notification_state(&pool, ticket_id).await.2.as_deref(),
            Some("Final SMTP failure")
        );
        finish_delivery(&pool, &eighth, Err("Late result".into()))
            .await
            .unwrap();
        assert_eq!(notification_state(&pool, ticket_id).await.0, "sending");
        finish_delivery(&pool, &recovered, Ok(())).await.unwrap();
        let (status, attempts, error, next) = notification_state(&pool, ticket_id).await;
        assert_eq!(
            (status.as_str(), attempts, error, next),
            ("sent", 1, None, None)
        );
        assert!(!requeue(&pool, ticket_id).await);
        assert!(claim_ticket(&pool, Some(ticket_id))
            .await
            .unwrap()
            .is_none());
        remove_test_account(&pool, &account_id).await;
    }

    #[tokio::test]
    async fn sweep_fails_stale_final_claims_and_repairs_legacy_pending_rows() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let account_id = test_account(&pool).await;
        let mut tickets = Vec::new();
        for (submission_id, status, stale, error) in [
            ("interrupted", "sending", true, None),
            ("in-flight", "sending", false, None),
            ("legacy", "pending", false, Some("Last SMTP error")),
        ] {
            let ticket = create_ticket(&pool, ticket_input(&account_id, submission_id))
                .await
                .unwrap();
            let now = Utc::now();
            let updated = if stale {
                now - Duration::minutes(6)
            } else {
                now
            };
            query("UPDATE cloud_support_tickets SET notification_status = $2, notification_attempts = 8,
                   updated_at = $3, notification_error = $4, next_notification_attempt_at = $5
                   WHERE ticket_id = $1")
                .bind(&ticket.ticket_id).bind(status).bind(updated.to_rfc3339()).bind(error)
                .bind((now + Duration::hours(6)).to_rfc3339()).execute(&pool).await.unwrap();
            tickets.push(ticket.ticket_id);
        }

        expire_exhausted_notifications(&pool).await.unwrap();
        let (status, attempts, error, next) = notification_state(&pool, &tickets[0]).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref(), next),
            ("failed", 8, Some("Final delivery attempt expired"), None)
        );
        assert!(claim_ticket(&pool, Some(&tickets[0]))
            .await
            .unwrap()
            .is_none());
        assert_eq!(notification_state(&pool, &tickets[1]).await.0, "sending");
        let (status, attempts, error, next) = notification_state(&pool, &tickets[2]).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref(), next),
            ("failed", 8, Some("Last SMTP error"), None)
        );
        remove_test_account(&pool, &account_id).await;
    }
}
