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
#[path = "tickets_tests.rs"]
mod tests;
