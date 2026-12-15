//! The model catalog and, per hosted account, the models it can use now and
//! how much of its usage is left.
//!
//! The catalog is built into this binary (`shared/model-catalog/catalog.json`)
//! and served with its version as a strong ETag. An account's models and
//! usage are read by the OMP route worker with the account's own credential,
//! cached here (see [`readings`]), and merged with the catalog by
//! `kordi-model-catalog`. When the worker cannot answer, the catalog's own
//! curated set stands in, so a picker never comes up empty.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use kordi_model_catalog::{AccountListing, Catalog, MergedModels};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx_core::query_as::query_as;

use super::*;
use crate::cloud_agent_runtime::provider_login::omp_not_configured;
use readings::{AccountUsage, Reading, ReadingState};

mod readings;

const WORKER_TIMEOUT: Duration = Duration::from_secs(8);

fn worker_configured() -> Option<(String, String)> {
    let url = std::env::var("KORDI_OMP_ROUTE_WORKER_URL")
        .ok()
        .filter(|value| !value.is_empty())?;
    let token = std::env::var("KORDI_OMP_ROUTE_WORKER_TOKEN")
        .ok()
        .filter(|value| !value.is_empty())?;
    Some((url, token))
}

fn if_none_match(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|candidate| candidate == "*" || candidate.trim_start_matches("W/") == etag)
}

/// `GET /v1/cloud/model-catalog` and its older alias
/// `/v1/cloud/agent-provider-auth/catalog`. Both answer only where hosted
/// sign-in is configured, which clients read as "this server has hosted
/// accounts".
pub(super) async fn catalog(headers: HeaderMap) -> Response {
    if std::env::var("KORDI_OMP_ROUTE_WORKER_URL")
        .ok()
        .filter(|value| !value.is_empty())
        .is_none()
    {
        return omp_not_configured();
    }
    let etag = format!("\"{}\"", Catalog::bundled().version);
    let cache_headers = [
        (
            header::ETAG,
            HeaderValue::from_str(&etag).expect("hex etag"),
        ),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=300"),
        ),
    ];
    if if_none_match(&headers, &etag) {
        return (StatusCode::NOT_MODIFIED, cache_headers).into_response();
    }
    (
        cache_headers,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        )],
        Catalog::bundled_json(),
    )
        .into_response()
}

#[derive(Deserialize)]
pub(super) struct AccountModelsQuery {
    /// Read again unless the last reading is under 30 seconds old.
    #[serde(default)]
    refresh: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadingStatus {
    state: ReadingState,
    fetched_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountModelsResponse {
    catalog_version: &'static str,
    #[serde(flatten)]
    merged: MergedModels,
    listing: ReadingStatus,
    usage: UsageResponse,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageResponse {
    state: ReadingState,
    fetched_at: Option<String>,
    #[serde(flatten)]
    usage: AccountUsage,
}

/// The catalog provider a saved account's models come from: a ChatGPT
/// sign-in lists `openai-codex` models, whatever provider id it was saved under.
pub(crate) fn catalog_provider(provider: &str, auth_choice: &str) -> String {
    match provider.trim().to_ascii_lowercase().as_str() {
        "codex" | "openai-codex" | "openai-codex-device" => "openai-codex".into(),
        "openai" if auth_choice.contains("codex") => "openai-codex".into(),
        "google-gemini" => "google".into(),
        other => other.into(),
    }
}

/// `GET /v1/cloud/agent-provider-auth/accounts/:snapshot_id/models`: the
/// signed-in account's own saved account only.
pub(super) async fn account_models(
    State(state): State<Arc<ServerState>>,
    Extension(session): Extension<CloudSession>,
    Path(snapshot_id): Path<String>,
    Query(query): Query<AccountModelsQuery>,
) -> Response {
    let Some(worker) = worker_configured() else {
        return omp_not_configured();
    };
    let row: Option<(String, String)> = match query_as(
        "SELECT provider, auth_choice FROM cloud_agent_provider_auth_snapshots \
         WHERE snapshot_id = $1 AND account_id = $2 AND revoked_at IS NULL",
    )
    .bind(&snapshot_id)
    .bind(&session.account_id)
    .fetch_optional(state.db_pool())
    .await
    {
        Ok(row) => row,
        Err(error) => {
            eprintln!("[cloud_agent_runtime] read saved account for models: {error}");
            return error_response(
                "server_error",
                "Could not load this account's models.",
                StatusCode::INTERNAL_SERVER_ERROR,
            );
        }
    };
    let Some((provider, auth_choice)) = row else {
        return error_response(
            "account_unavailable",
            "This saved account is unavailable. Choose another account or reconnect it.",
            StatusCode::NOT_FOUND,
        );
    };
    let readings = readings::read(
        &state,
        &worker,
        &session.account_id,
        &snapshot_id,
        &provider,
        &auth_choice,
        query.refresh,
    )
    .await;
    let catalog = Catalog::bundled();
    let listing: Option<&AccountListing> = readings.listing.value.as_ref();
    let response = AccountModelsResponse {
        catalog_version: &catalog.version,
        merged: catalog.merge(&catalog_provider(&provider, &auth_choice), listing),
        listing: ReadingStatus {
            state: listing_state(&readings.listing),
            fetched_at: readings.listing.fetched_at.clone(),
        },
        usage: UsageResponse {
            state: readings.usage.state,
            fetched_at: readings.usage.fetched_at.clone(),
            usage: readings.usage.value.clone().unwrap_or(AccountUsage::None),
        },
    };
    (
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(response),
    )
        .into_response()
}

/// A listing from a provider without a listing endpoint hides nothing: `none`.
fn listing_state(reading: &Reading<AccountListing>) -> ReadingState {
    match &reading.value {
        Some(listing) if !listing.complete => ReadingState::None,
        _ => reading.state,
    }
}

/// Calls one worker route with claimed material. `None` on any failure.
async fn call_worker<T: for<'de> Deserialize<'de>>(
    (url, token): &(String, String),
    path: &str,
    material: &serde_json::Value,
) -> Option<T> {
    let response = reqwest::Client::new()
        .post(format!("{}{path}", url.trim_end_matches('/')))
        .bearer_auth(token)
        .json(&json!({ "material": material }))
        .timeout(WORKER_TIMEOUT)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.json::<T>().await.ok()
}
