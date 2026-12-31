//! A hosted account's models and remaining usage, read through the mock OMP
//! worker and merged with the bundled model catalog.
//!
//! Every credential below is synthetic.

use super::omp_worker::{mock_worker, LISTED_NEW_MODEL, UNLISTED_MODEL, UNREADABLE_TOKEN};
use super::*;

async fn publish_chatgpt(router: &axum::Router, owner: &TestAccount, access_token: &str) -> String {
    let response = router
        .clone()
        .oneshot(post_json_with_token(
            "/v1/cloud/agent-provider-auth/snapshots?intent=explicit",
            &owner.token,
            json!({
                "provider": "openai-codex",
                "authChoice": "profile:work",
                "label": "Work",
                "payload": {
                    "apiMode": "openai-codex-oauth",
                    "accessToken": access_token,
                    "refreshToken": "synthetic-refresh-models",
                    "expiresAtMs": "4102444800000"
                }
            }),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await["snapshotId"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn account_models(
    router: &axum::Router,
    token: &str,
    snapshot_id: &str,
) -> (StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(get_with_token(
            &format!("/v1/cloud/agent-provider-auth/accounts/{snapshot_id}/models"),
            token,
        ))
        .await
        .unwrap();
    let status = response.status();
    (status, read_json(response).await)
}

fn model_ids(body: &Value) -> Vec<&str> {
    body["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect()
}

fn curated_codex() -> Vec<String> {
    kordi_model_catalog::Catalog::bundled()
        .provider("openai-codex")
        .unwrap()
        .order
        .clone()
        .unwrap()
}

fn set_cipher_key() {
    std::env::set_var(
        "KORDI_CLOUD_PROVIDER_AUTH_ENCRYPTION_KEY",
        "test-provider-auth-key-that-is-long-enough",
    );
}

#[tokio::test]
async fn a_newly_listed_model_appears_and_an_omitted_one_is_hidden_without_code_changes() {
    let Some(pool) = try_pool().await else { return };
    set_cipher_key();
    let (worker, _worker_env) = mock_worker().await;
    let router = test_router(Arc::new(signup_email_fixture::state(pool)));
    let owner = signup(&router, "account-models-owner", "Owner").await;
    let snapshot_id = publish_chatgpt(&router, &owner, "synthetic-models-work").await;

    let (status, body) = account_models(&router, &owner.token, &snapshot_id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut expected: Vec<String> = curated_codex()
        .into_iter()
        .filter(|id| id != UNLISTED_MODEL)
        .collect();
    expected.push(LISTED_NEW_MODEL.into());
    assert_eq!(model_ids(&body), expected);
    let new_row = body["models"].as_array().unwrap().last().unwrap();
    assert_eq!(new_row["new"], true);
    assert_eq!(new_row["efforts"], json!(["low", "medium"]));
    assert_eq!(body["unavailable"], json!([UNLISTED_MODEL]));
    assert_eq!(body["defaultModel"], "gpt-6.2-sol");
    assert_eq!(body["listing"]["state"], "fresh");
    assert_eq!(body["usage"]["kind"], "windows");
    assert_eq!(
        body["usage"]["windows"][1],
        json!({ "label": "Weekly", "usedPercent": 59.0, "resetsAt": null })
    );

    let text = body.to_string();
    assert!(
        !text.contains("synthetic-"),
        "the response leaked a credential: {text}"
    );
    worker.assert_no_violations();
}

#[tokio::test]
async fn an_unreadable_account_falls_back_to_the_curated_set_and_reports_the_failure() {
    let Some(pool) = try_pool().await else { return };
    set_cipher_key();
    let (_worker, _worker_env) = mock_worker().await;
    let router = test_router(Arc::new(signup_email_fixture::state(pool)));
    let owner = signup(&router, "account-models-unreadable", "Owner").await;
    let snapshot_id = publish_chatgpt(&router, &owner, UNREADABLE_TOKEN).await;

    let (status, body) = account_models(&router, &owner.token, &snapshot_id).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(model_ids(&body), curated_codex());
    assert_eq!(body["listing"]["state"], "failed");
    assert_eq!(
        body["usage"],
        json!({ "state": "failed", "fetchedAt": null, "kind": "none" })
    );
}

#[tokio::test]
async fn another_accounts_saved_account_is_unavailable() {
    let Some(pool) = try_pool().await else { return };
    set_cipher_key();
    let (_worker, _worker_env) = mock_worker().await;
    let router = test_router(Arc::new(signup_email_fixture::state(pool)));
    let owner = signup(&router, "account-models-holder", "Owner").await;
    let other = signup(&router, "account-models-other", "Other").await;
    let snapshot_id = publish_chatgpt(&router, &owner, "synthetic-models-holder").await;

    let (status, body) = account_models(&router, &other.token, &snapshot_id).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["errorCode"], "account_unavailable");
}

#[tokio::test]
async fn the_catalog_revalidates_with_its_etag() {
    let Some(pool) = try_pool().await else { return };
    let (_worker, _worker_env) = mock_worker().await;
    let router = test_router(Arc::new(signup_email_fixture::state(pool)));
    let request = |etag: Option<&str>| {
        let mut request = Request::builder().uri("/v1/cloud/model-catalog");
        if let Some(etag) = etag {
            request = request.header("if-none-match", etag);
        }
        request.body(Body::empty()).unwrap()
    };
    let first = router.clone().oneshot(request(None)).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let etag = first.headers()["etag"].to_str().unwrap().to_string();
    assert_eq!(
        etag,
        format!("\"{}\"", kordi_model_catalog::Catalog::bundled().version)
    );
    let body = read_json(first).await;
    let claude = body["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|provider| provider["id"] == "anthropic")
        .unwrap();
    assert_eq!(claude["defaultModel"], "claude-sonnet-5-5");
    for id in ["claude-sonnet-5-6", "claude-opus-5-6"] {
        assert!(claude["order"].as_array().unwrap().contains(&json!(id)));
        let profile = claude["modelThinking"][id].as_str().unwrap();
        assert_eq!(body["thinkingProfiles"][profile]["defaultLevel"], "medium");
    }
    let again = router.clone().oneshot(request(Some(&etag))).await.unwrap();
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    for header in ["*".to_string(), format!("\"other\", W/{etag}")] {
        let cached = router
            .clone()
            .oneshot(request(Some(&header)))
            .await
            .unwrap();
        assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(cached.headers()["etag"], etag);
    }
    let changed = router
        .clone()
        .oneshot(request(Some("\"older\"")))
        .await
        .unwrap();
    assert_eq!(changed.status(), StatusCode::OK);
}

#[tokio::test]
async fn listing_and_usage_fail_independently_and_cached_readings_stay_with_the_owner() {
    let Some(pool) = try_pool().await else { return };
    set_cipher_key();
    let (worker, _worker_env) = mock_worker().await;
    let router = test_router(Arc::new(signup_email_fixture::state(pool)));
    let a = signup(&router, "listing-throttled", "First").await;
    let b = signup(&router, "usage-down", "Second").await;
    let first = publish_chatgpt(&router, &a, "synthetic-models-throttled").await;
    let second = publish_chatgpt(&router, &b, "synthetic-usage-down").await;
    let (status, fallback) = account_models(&router, &a.token, &first).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(model_ids(&fallback), curated_codex());
    assert_eq!(fallback["listing"]["state"], "failed");
    assert_eq!(fallback["usage"]["kind"], "windows");
    let (status, live) = account_models(&router, &b.token, &second).await;
    assert_eq!(status, StatusCode::OK);
    assert!(model_ids(&live).contains(&LISTED_NEW_MODEL));
    assert_eq!(live["listing"]["state"], "fresh");
    assert_eq!(live["usage"]["state"], "failed");
    assert_eq!(live["usage"]["kind"], "none");
    assert_eq!(
        account_models(&router, &a.token, &second).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(account_models(&router, &a.token, &first).await.1, fallback);
    worker.assert_no_violations();
}
