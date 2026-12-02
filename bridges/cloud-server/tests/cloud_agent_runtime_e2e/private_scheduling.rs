//! The private scheduling flow through the leased agent and authenticated HTTP routes.
use super::{
    agent_exchanges::Fixture,
    agent_plan_cards::{later, root_call},
    *,
};
use sqlx_core::{query::query, query_as::query_as};

async fn scheduling_group() -> Option<Fixture> {
    Fixture::with_request(
        true,
        0,
        "Find a 30-minute review time with Beta later this week.",
    )
    .await
}

async fn list(f: &Fixture, person: usize) -> Value {
    let url = format!("/v1/cloud/private-scheduling?sessionId={}", f.session);
    let reply = f
        .router
        .clone()
        .oneshot(get_with_token(&url, &f.people[person].token))
        .await
        .unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    read_json(reply).await
}
async fn act(f: &Fixture, person: usize, id: &str, input: Value) -> (StatusCode, Value) {
    let reply = f
        .router
        .clone()
        .oneshot(post_json_with_token(
            &format!("/v1/cloud/private-scheduling/{id}"),
            &f.people[person].token,
            input,
        ))
        .await
        .unwrap();
    (reply.status(), read_json(reply).await)
}
async fn open(f: &Fixture) -> String {
    let args = json!({"recipientAccountId":f.people[1].account_id,"durationMinutes":30,"candidateStarts":[later(2),later(6),later(9)]});
    for _ in 0..2 {
        let (status, result) = root_call(f, "schedule_privately", args.clone()).await;
        assert_eq!(status, StatusCode::OK, "{result}");
        assert_eq!(result["status"], "private_request_opened");
    }
    let cards = list(f, 0).await;
    assert_eq!(cards.as_array().unwrap().len(), 1);
    assert_eq!(list(f, 1).await, json!([]));
    assert_eq!(list(f, 2).await, json!([]));
    cards[0]["id"].as_str().unwrap().to_owned()
}
#[tokio::test]
async fn private_scheduling_two_approvals_one_publication() {
    let Some(f) = scheduling_group().await else {
        return;
    };
    let id = open(&f).await;
    let memory = "I prefer afternoon meetings for a personal reason.";
    query("INSERT INTO cloud_account_memories(memory_id,owner_account_id,scope,scope_id,source,text,category,declaration_type) VALUES($1,$2,'global','account','manual',$3,'coordination_context','user-declared')")
        .bind(uuid::Uuid::new_v4().to_string()).bind(&f.people[0].account_id).bind(memory).execute(&f.pool).await.unwrap();
    assert_eq!(
        act(&f, 0, &id, json!({"action":"inspect"})).await.1["preferences"][0],
        memory
    );
    assert_eq!(
        act(&f, 2, &id, json!({"action":"inspect"})).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        act(&f, 0, &id, json!({"action":"allow","zone":"UTC"}))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(list(&f, 1).await, json!([]));
    assert_eq!(
        act(&f, 0, &id, json!({"action":"share"})).await.0,
        StatusCode::OK
    );
    let seen = list(&f, 1).await;
    assert!(!seen.to_string().contains(memory));
    assert_eq!(seen[0]["history"], json!([]));
    assert_eq!(seen[0]["candidates"].as_array().unwrap().len(), 2);
    let chosen = &seen[0]["candidates"][1];
    assert_eq!(
        act(&f, 1, &id, json!({"action":"choose","time":chosen}))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        act(&f, 1, &id, json!({"action":"publish"})).await.0,
        StatusCode::CONFLICT
    );
    let (first, second) = tokio::join!(
        act(&f, 0, &id, json!({"action":"publish"})),
        act(&f, 0, &id, json!({"action":"publish"}))
    );
    assert_eq!(first.0, StatusCode::OK);
    assert_eq!(second.0, StatusCode::OK);
    assert_eq!(list(&f, 2).await, json!([]));
    let rows:Vec<(String,)>=query_as("SELECT content::text FROM cloud_chat_messages JOIN cloud_chat_conversations USING(conversation_id) WHERE legacy_session_id=$1").bind(&f.session).fetch_all(&f.pool).await.unwrap();
    assert_eq!(
        rows.iter()
            .filter(|r| r.0.contains("Agreed meeting time"))
            .count(),
        1
    );
    assert!(rows
        .iter()
        .all(|r| !r.0.contains(memory) && !r.0.contains("candidateStarts")));
}
#[tokio::test]
async fn private_scheduling_revocation_expiry_decline_and_membership() {
    for end in ["stop", "expiry", "decline", "leave"] {
        let Some(f) = scheduling_group().await else {
            return;
        };
        let id = open(&f).await;
        let times = [later(3), later(4)];
        assert_eq!(
            act(&f, 0, &id, json!({"action":"manual","times":times}))
                .await
                .0,
            StatusCode::OK
        );
        assert_eq!(
            act(&f, 0, &id, json!({"action":"share"})).await.0,
            StatusCode::OK
        );
        let peer = list(&f, 1).await;
        let selected = &peer[0]["candidates"][0];
        if end != "decline" {
            assert_eq!(
                act(&f, 1, &id, json!({"action":"choose","time":selected}))
                    .await
                    .0,
                StatusCode::OK
            );
        }
        match end {
            "stop" => assert_eq!(
                act(&f, 0, &id, json!({"action":"stop"})).await.0,
                StatusCode::OK
            ),
            "decline" => assert_eq!(
                act(&f, 1, &id, json!({"action":"decline"})).await.0,
                StatusCode::OK
            ),
            "expiry" => {
                query("UPDATE cloud_private_scheduling SET expires_at=now() WHERE request_id=$1::text::uuid").bind(&id).execute(&f.pool).await.unwrap();
            }
            _ => {
                query("UPDATE cloud_chat_conversation_members SET membership_state='left',left_at=now() WHERE account_id=$1 AND conversation_id=(SELECT conversation_id FROM cloud_private_scheduling WHERE request_id=$2::text::uuid)").bind(&f.people[1].account_id).bind(&id).execute(&f.pool).await.unwrap();
                assert_eq!(list(&f, 1).await, json!([]));
            }
        }
        if end != "leave" {
            let peer = list(&f, 1).await;
            assert_eq!(peer[0]["candidates"], json!([]));
            assert!(peer[0]["chosen"].is_null());
        }
        assert_ne!(
            act(&f, 1, &id, json!({"action":"choose","time":selected}))
                .await
                .0,
            StatusCode::OK
        );
        assert_ne!(
            act(&f, 0, &id, json!({"action":"publish"})).await.0,
            StatusCode::OK
        );
    }
}

/// Serve the built web app and the real API on a single loopback origin.
/// Requires the web distribution under KORDI_WEB_PAGES_DIR/app, a test-only
/// KORDI_CHAT_SYNC_CURSOR_SECRET and Chromium.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Requires a disposable database, a built web application, and Playwright"]
async fn private_scheduling_browser_approval() {
    assert!(
        std::env::var("KORDI_CHAT_SYNC_CURSOR_SECRET")
            .unwrap_or_default()
            .len()
            >= 32,
        "Set a disposable chat sync cursor secret"
    );
    let origin = std::env::var("KORDI_CLOUD_PUBLIC_BASE_URL").unwrap();
    let address: std::net::SocketAddr = origin.strip_prefix("http://").unwrap().parse().unwrap();
    assert!(address.ip().is_loopback());
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    let f = scheduling_group().await.expect("disposable test database");
    open(&f).await;
    let preference = "I prefer afternoon meetings.";
    query("INSERT INTO cloud_account_memories(memory_id,owner_account_id,scope,scope_id,source,text,category,declaration_type) VALUES($1,$2,'global','account','manual',$3,'coordination_context','user-declared')")
        .bind(uuid::Uuid::new_v4().to_string()).bind(&f.people[0].account_id).bind(preference).execute(&f.pool).await.unwrap();
    let mut emails = Vec::new();
    for person in &f.people {
        let (email,): (String,) =
            query_as("SELECT primary_email FROM cloud_accounts WHERE account_id=$1")
                .bind(&person.account_id)
                .fetch_one(&f.pool)
                .await
                .unwrap();
        emails.push(email);
    }
    let router = f.router;
    let serving = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let result = tokio::process::Command::new("node")
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/web"))
        .arg("tests/backend/privateScheduling.mjs")
        .env(
            "SCHEDULING_TEST_EMAILS",
            serde_json::to_string(&emails).unwrap(),
        )
        .env("SCHEDULING_TEST_PASSWORD", TEST_PASSWORD)
        .env("SCHEDULING_TEST_GROUP", f.session)
        .status()
        .await
        .unwrap();
    serving.abort();
    assert!(result.success(), "browser approval flow failed");
}
