//! Keep memory text on the owner's side. A participant receives instants,
//! never an explanation for why a particular time was suggested.
use super::*;
use chrono::Timelike;
use sqlx_postgres::PgConnection;

pub(super) async fn read(conn: &mut PgConnection, owner: &str) -> Result<Vec<String>, Rejection> {
    read_categories(conn, owner, &["coordination_context".to_string()]).await
}

pub(super) async fn read_categories(
    conn: &mut PgConnection,
    owner: &str,
    categories: &[String],
) -> Result<Vec<String>, Rejection> {
    use kordi_tools::memory_guard::{check_memory_text, MemoryGuardOptions};
    let rows: Vec<(String, bool)> = query_as(
        "SELECT m.text, COALESCE(settings.exclude_sensitive, true)
         FROM cloud_account_memories m
         LEFT JOIN cloud_account_memory_settings settings ON settings.account_id=m.owner_account_id
         WHERE m.owner_account_id=$1 AND m.archived_at IS NULL AND m.scope='global'
           AND cardinality(m.categories)>0 AND m.categories <@ $2::text[]
           AND m.declaration_type='user-declared' AND COALESCE(settings.memory_enabled,true)
         ORDER BY m.updated_at DESC LIMIT 5",
    )
    .bind(owner)
    .bind(categories)
    .fetch_all(conn)
    .await
    .map_err(db)?;
    Ok(rows
        .into_iter()
        .filter_map(|(text, exclude_sensitive)| {
            check_memory_text(
                &text,
                &MemoryGuardOptions {
                    exclude_sensitive,
                    protected_texts: &[],
                },
            )
            .ok()
        })
        .collect())
}

/// Prefer an explicitly stated time of day. The owner sees and can replace
/// the result before any candidate is disclosed.
pub(super) fn suggest(
    proposed: &[DateTime<Utc>],
    memories: &[String],
    zone: chrono_tz::Tz,
) -> Option<Vec<DateTime<Utc>>> {
    let periods = [
        ("prefer morning", 5, 12),
        ("prefer afternoon", 12, 17),
        ("prefer evening", 17, 22),
        ("prefer meetings in the morning", 5, 12),
        ("prefer meetings in the afternoon", 12, 17),
        ("prefer meetings in the evening", 17, 22),
    ];
    let mut times: Vec<_> = proposed
        .iter()
        .copied()
        .filter(|t| *t > Utc::now())
        .collect();
    let preference = memories.iter().find_map(|memory| {
        let text = memory.to_lowercase();
        periods.iter().find(|(phrase, _, _)| text.contains(phrase))
    });
    let (_, start, end) = preference?;
    times.sort_by_key(|time| !(*start..*end).contains(&time.with_timezone(&zone).hour()));
    times.truncate(2);
    Some(times)
}
