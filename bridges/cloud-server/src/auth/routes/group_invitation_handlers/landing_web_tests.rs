//! The `/g/<token>` page in a browser: the signed-in form continuing in the
//! browser application, the device's Kordi and why a link does not work,
//! against a disposable PostgreSQL database at `$DATABASE_URL`. Run with
//! `--ignored`.

use super::pending_tests::{cookie_request, harness};
use super::*;
use crate::auth::routes::web_session_handlers::web_csrf_token;
use axum::body::Body;

const MAC_SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const IPHONE_SAFARI: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1";
const WINDOWS_CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";

#[tokio::test]
#[ignore = "Requires a task-owned disposable PostgreSQL database"]
async fn continue_on_the_web_claims_with_the_csrf_token_and_opens_only_the_web_app() {
    let h = harness().await;
    let (admin, member, friend) = (
        h.account("Maya Chen").await,
        h.account("Ethan").await,
        h.account("Ana Silva").await,
    );
    let group = h.group(&admin, &member).await;
    let origin = crate::distribution::public_origin();
    let csrf = web_csrf_token(&friend.token);
    let page = format!("/g/{}", group.token);
    let post = |origin: Option<&str>, body: String| {
        let mut request = cookie_request("POST", &page, &friend.token)
            .header("Content-Type", "application/x-www-form-urlencoded");
        if let Some(origin) = origin {
            request = request.header("Origin", origin);
        }
        request.body(Body::from(body)).unwrap()
    };

    // The web choice needs the same exact Origin and CSRF token as the app.
    for (origin, body) in [
        (Some(origin.as_str()), "continue=web".to_string()),
        (Some(origin.as_str()), "csrf=wrong&continue=web".to_string()),
        (None, format!("csrf={csrf}&continue=web")),
        (
            Some("https://evil.example.test"),
            format!("csrf={csrf}&continue=web"),
        ),
    ] {
        let (status, headers, _) = h.request(post(origin, body.clone())).await;
        assert!(
            matches!(
                status,
                StatusCode::FORBIDDEN | StatusCode::UNPROCESSABLE_ENTITY
            ),
            "{body}: {status}"
        );
        assert!(headers.get("location").is_none(), "{body}");
    }
    assert!(
        h.pending(&friend).await.is_empty(),
        "refused posts claim nothing"
    );

    let (status, headers, _) = h
        .request(post(Some(&origin), format!("csrf={csrf}&continue=web")))
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(headers.get("location").unwrap(), "/app/");
    assert_eq!(headers.get("cache-control").unwrap(), "no-store");
    assert_eq!(h.pending(&friend).await.len(), 1, "the web choice claims");

    // A destination the server does not know opens the app, never elsewhere.
    for choice in [
        "app",
        "https%3A%2F%2Fevil.example.test%2F",
        "%2F%2Fevil",
        "",
    ] {
        let (status, headers, _) = h
            .request(post(
                Some(&origin),
                format!("csrf={csrf}&continue={choice}"),
            ))
            .await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{choice}");
        assert_eq!(
            headers.get("location").unwrap(),
            group_invite_deep_link(&group.token).as_str(),
            "{choice}"
        );
    }
    assert_eq!(h.pending(&friend).await.len(), 1, "claims stay idempotent");
}

#[tokio::test]
#[ignore = "Requires a task-owned disposable PostgreSQL database"]
async fn the_page_offers_the_devices_kordi_and_says_why_a_link_does_not_work() {
    let h = harness().await;
    let (admin, member, friend) = (
        h.account("Maya Chen").await,
        h.account("Ethan").await,
        h.account("Ana Silva").await,
    );
    let (live, revoked, expired, full) = (
        h.group(&admin, &member).await,
        h.group(&admin, &member).await,
        h.group(&admin, &member).await,
        h.group(&admin, &member).await,
    );
    let get = |path: String, agent: &str| {
        axum::http::Request::get(path)
            .header("User-Agent", agent)
            .body(Body::empty())
            .unwrap()
    };

    let page = format!("/g/{}", live.token);
    let mac_download = format!(
        r#"href="{}/download/mac">Download for Mac</a>"#,
        crate::distribution::public_origin()
    );
    let web = configured_browser_app_url().await.is_some();
    for (agent, offer) in [
        (MAC_SAFARI, mac_download.as_str()),
        (IPHONE_SAFARI, "Get the iPhone beta</a>"),
        (WINDOWS_CHROME, "Sign up</a>"),
    ] {
        let (status, _, body) = h.request(get(page.clone(), agent)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains(offer), "{agent}");
        assert_eq!(body.contains("No download needed."), web);
        let next = if web {
            format!("%2Fapp%2F%3FgroupInvite%3D{}", live.token)
        } else {
            format!("%2Fg%2F{}", live.token)
        };
        for path in ["register", "login"] {
            assert_eq!(
                body.matches(&format!(r#"href="/{path}?next={next}""#))
                    .count(),
                2
            );
        }
        assert!(body.contains("Maya Chen invited you to Reading group"));
    }
    let (_, _, iphone) = h.request(get(page, IPHONE_SAFARI)).await;
    assert!(iphone.contains(IPHONE_BETA_URL));
    assert!(!iphone.contains("Download for Mac"));

    let revoke = format!("/v1/cloud/invitations/groups/{}", revoked.invitation_id);
    let (status, _) = h.send("DELETE", &revoke, Some(&admin.token), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    query("UPDATE cloud_group_invitations SET expires_at = $1 WHERE invitation_id = $2")
        .bind((Utc::now() - ChronoDuration::minutes(1)).to_rfc3339())
        .bind(&expired.invitation_id)
        .execute(&h.pool)
        .await
        .unwrap();
    let conversation = uuid::Uuid::parse_str(&full.conversation_id).unwrap();
    for index in 0..(GROUP_INVITE_MAX_MEMBERS - 2) {
        let filler = h.account(&format!("Filler {index}")).await;
        query("INSERT INTO cloud_chat_conversation_members (conversation_id, account_id) VALUES ($1, $2)")
            .bind(conversation)
            .bind(&filler.id)
            .execute(&h.pool)
            .await
            .unwrap();
    }

    let doesnt_work = "<h1>This link doesn&#39;t work</h1>";
    let cases = [
        (&revoked, StatusCode::NOT_FOUND, doesnt_work),
        (&expired, StatusCode::GONE, "<h1>This link expired</h1>"),
        (&full, StatusCode::CONFLICT, "<h1>This group is full</h1>"),
    ];
    let origin = crate::distribution::public_origin();
    let csrf = web_csrf_token(&friend.token);
    for (group, expected, heading) in cases {
        let page = format!("/g/{}", group.token);
        let (status, _, body) = h.request(get(page.clone(), MAC_SAFARI)).await;
        assert_eq!(
            (status, body.contains(heading)),
            (expected, true),
            "{heading}"
        );
        assert!(!body.contains("Maya Chen"), "{heading}");
        // The signed-in form says the same when the link stopped working
        // after the page was shown.
        let post = cookie_request("POST", &page, &friend.token)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Origin", &origin)
            .body(Body::from(format!("csrf={csrf}&continue=app")))
            .unwrap();
        let (status, headers, body) = h.request(post).await;
        assert_eq!(
            (status, body.contains(heading)),
            (expected, true),
            "{heading}"
        );
        assert!(headers.get("location").is_none(), "{heading}");
    }
    assert!(h.pending(&friend).await.is_empty());

    for path in [
        "/g/".to_string(),
        format!("/g/{}/extra", live.token),
        "/g/kordi_gi_unknown/more/parts".to_string(),
    ] {
        let (status, headers, body) = h.request(get(path.clone(), MAC_SAFARI)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert!(body.contains(doesnt_work), "{path}");
        assert_eq!(headers.get("cache-control").unwrap(), "no-store", "{path}");
    }
}
