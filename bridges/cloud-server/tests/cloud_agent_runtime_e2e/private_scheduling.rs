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
    for personal in [false, true] {
        browser_case(address, personal).await;
    }
}

async fn browser_case(address: std::net::SocketAddr, personal: bool) {
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    let f = if personal {
        Fixture::with_request(true, 0, "Help choose an accessible venue.").await
    } else {
        scheduling_group().await
    }
    .expect("disposable test database");
    let (preference, category) = if personal {
        let (status, body) = root_call(
            &f,
            "request_context",
            json!({
                "categories":["health_context"],"purpose":"Choose an accessible venue",
                "audience":"member","recipientAccountId":f.people[1].account_id
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        ("I prefer step-free access.", "health_context")
    } else {
        open(&f).await;
        ("I prefer afternoon meetings.", "coordination_context")
    };
    query("INSERT INTO cloud_account_memories(memory_id,owner_account_id,scope,scope_id,source,text,category,declaration_type) VALUES($1,$2,'global','account','manual',$3,$4,'user-declared')")
        .bind(uuid::Uuid::new_v4().to_string()).bind(&f.people[0].account_id).bind(preference).bind(category).execute(&f.pool).await.unwrap();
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
        .env(
            "CONTEXT_TEST_CASE",
            if personal { "health" } else { "scheduling" },
        )
        .env("SCHEDULING_TEST_PASSWORD", TEST_PASSWORD)
        .env("SCHEDULING_TEST_GROUP", f.session)
        .status()
        .await
        .unwrap();
    serving.abort();
    let _ = serving.await;
    assert!(result.success(), "browser approval flow failed");
}

async fn disclosures(f: &Fixture, person: usize) -> Value {
    let url = format!("/v1/cloud/context-sharing?sessionId={}", f.session);
    let reply = f
        .router
        .clone()
        .oneshot(get_with_token(&url, &f.people[person].token))
        .await
        .unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    read_json(reply).await
}

async fn decision(f: &Fixture, person: usize, id: &str, input: Value) -> (StatusCode, Value) {
    let path = format!("/v1/cloud/context-sharing/{id}");
    let reply = f
        .router
        .clone()
        .oneshot(post_json_with_token(&path, &f.people[person].token, input))
        .await
        .unwrap();
    (reply.status(), read_json(reply).await)
}

#[tokio::test]
async fn personal_context_is_minimized_and_bound_to_the_approved_audience() {
    for audience in ["member", "conversation"] {
        let Some(f) =
            Fixture::with_request(true, 0, "Help choose an accessible meeting venue.").await
        else {
            return;
        };
        let owner = &f.people[0].account_id;
        let mut args = json!({"categories":["health_context"],"purpose":"Choose an accessible venue","audience":audience});
        if audience == "member" {
            args["recipientAccountId"] = json!(&f.people[1].account_id);
        }
        let (status, body) = root_call(&f, "request_context", args.clone()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let cards = disclosures(&f, 0).await;
        let id = cards[0]["id"].as_str().unwrap();
        assert_eq!(cards[0]["kind"], "disclosure");
        assert_eq!(list(&f, 0).await, json!([]));
        assert_eq!(disclosures(&f, 1).await, json!([]));
        args["purpose"] = json!("Use for another purpose");
        assert_eq!(
            root_call(&f, "request_context", args).await.0,
            StatusCode::OK
        );
        let updated = disclosures(&f, 0).await;
        assert_eq!(updated.as_array().unwrap().len(), 2);
        let changed = updated
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["purpose"] == "Use for another purpose")
            .unwrap();
        assert_ne!(changed["id"], id);
        assert_eq!(changed["stage"], "request");
        assert_ne!(
            decision(
                &f,
                0,
                changed["id"].as_str().unwrap(),
                json!({"action":"disclose","text":"Old consent"})
            )
            .await
            .0,
            StatusCode::OK
        );
        let need = "I prefer step-free access.";
        let private = "The venue near my home has an elevator.";
        for (text, categories) in [
            (need, vec!["health_context"]),
            (private, vec!["health_context", "location_context"]),
        ] {
            query("INSERT INTO cloud_account_memories(memory_id,owner_account_id,scope,scope_id,source,text,category,categories,declaration_type) VALUES($1,$2,'global','account','manual',$3,'health_context',$4,'user-declared')")
            .bind(uuid::Uuid::new_v4().to_string()).bind(owner).bind(text).bind(categories).execute(&f.pool).await.unwrap();
        }
        assert_ne!(
            decision(&f, 0, id, json!({"action":"disclose","text":need}))
                .await
                .0,
            StatusCode::OK
        );
        assert_eq!(
            decision(&f, 2, id, json!({"action":"allow"})).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            decision(&f, 0, id, json!({"action":"allow"})).await.1["entries"],
            json!([need])
        );
        let exact = "Please choose a step-free venue.";
        let send = json!({"action":"disclose","text":exact});
        for _ in 0..2 {
            assert_eq!(decision(&f, 0, id, send.clone()).await.0, StatusCode::OK);
        }
        assert_eq!(disclosures(&f, 2).await, json!([]));
        let (count,):(i64,)=query_as("SELECT COUNT(*) FROM cloud_chat_messages WHERE content #>> '{blocks,0,text}'=$1 AND conversation_id=(SELECT conversation_id FROM cloud_context_requests WHERE request_id=$2::text::uuid)").bind(exact).bind(id).fetch_one(&f.pool).await.unwrap();
        assert_eq!(count, if audience == "conversation" { 1 } else { 0 });
        if audience == "member" {
            let peer = disclosures(&f, 1).await;
            assert_eq!(peer[0]["result"], exact);
            assert!(peer[0]["purpose"].is_null());
            assert_eq!(peer[0]["categories"], json!([]));
            assert_eq!(
                decision(&f, 0, id, json!({"action":"stop"})).await.0,
                StatusCode::OK
            );
            assert_eq!(disclosures(&f, 1).await, json!([]));
        }
    }
}

#[tokio::test]
async fn private_handoff_waits_for_owner_and_delivers_only_the_edited_text() {
    let Some(f) = Fixture::for_kind(
        ConversationKind::Ai,
        0,
        "Ask my research agent about the venue.",
    )
    .await
    else {
        return;
    };
    let owner = &f.people[0].account_id;
    let agent = format!("cloud_agent_{}", uuid::Uuid::new_v4().simple());
    query("INSERT INTO cloud_agent_definitions(agent_id,owner_account_id,name,role,system_prompt,created_at,updated_at,avatar_source,avatar_style,avatar_seed,avatar_renderer_version,avatar_version,avatar_updated_at,access_scope) VALUES($1,$2,'Venue researcher','research','Find venues','test','test','generated','thumbs',$1,'test',1,'test','participant_conversations')")
        .bind(&agent).bind(owner).execute(&f.pool).await.unwrap();
    let path = format!("/v1/cloud/agent-runs/desktop/{}/agent-exchange", f.root);
    let draft = "Look for a venue by my private appointment.";
    let result=f.post(0,&path,json!({"claimId":f.claim,"toolCallId":"venue-handoff","arguments":{"target":agent,"targetKind":"agent","message":draft}})).await;
    assert_eq!(result["status"], "owner_approval_requested");
    let count = || {
        query_as::<_, (i64,)>("SELECT count(*) FROM cloud_agent_exchanges WHERE parent_run_id=$1")
            .bind(&f.root)
            .fetch_one(&f.pool)
    };
    assert_eq!(count().await.unwrap().0, 0);
    let cards = disclosures(&f, 0).await;
    assert_eq!(cards[0]["draft"], draft);
    assert_eq!(disclosures(&f, 1).await, json!([]));
    let id = cards[0]["id"].as_str().unwrap();
    let exact = "Find step-free venues.";
    let action = json!({"action":"approveHandoff","text":exact});
    assert_eq!(
        decision(&f, 1, id, action.clone()).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(decision(&f, 0, id, action.clone()).await.0, StatusCode::OK);
    assert_eq!(decision(&f, 0, id, action).await.0, StatusCode::OK);
    assert_eq!(count().await.unwrap().0, 1);
    let (prompt,audience,receiving_agent):(String,String,String)=query_as("SELECT r.prompt,r.connector_audience,r.execution_agent_id FROM cloud_agent_exchanges e JOIN cloud_agent_fallback_runs r ON r.run_id=e.target_run_id WHERE e.parent_run_id=$1").bind(&f.root).fetch_one(&f.pool).await.unwrap();
    assert_eq!(
        (prompt, audience, receiving_agent),
        (exact.into(), "shared".into(), agent)
    );
}

#[tokio::test]
async fn location_profile_requires_its_own_purpose_and_review() {
    let Some(f) = scheduling_group().await else {
        return;
    };
    let args = json!({"source":"profile","categories":["location_context"],"purpose":"Choose a meeting city","audience":"conversation"});
    query("UPDATE cloud_accounts SET location='Synthetic City',time_zone='Asia/Shanghai' WHERE account_id=$1").bind(&f.people[0].account_id).execute(&f.pool).await.unwrap();
    assert_eq!(
        root_call(&f, "request_context", args).await.0,
        StatusCode::OK
    );
    let cards = disclosures(&f, 0).await;
    let id = cards[0]["id"].as_str().unwrap();
    assert_eq!(
        decision(&f, 0, id, json!({"action":"allow"})).await.1["entries"],
        json!(["Synthetic City"])
    );
    query("UPDATE cloud_chat_conversation_members SET membership_state='left' WHERE account_id=$1 AND conversation_id=(SELECT conversation_id FROM cloud_context_requests WHERE request_id=$2::text::uuid)").bind(&f.people[2].account_id).bind(id).execute(&f.pool).await.unwrap();
    assert_ne!(
        decision(
            &f,
            0,
            id,
            json!({"action":"disclose","text":"Synthetic City"})
        )
        .await
        .0,
        StatusCode::OK
    );
}
