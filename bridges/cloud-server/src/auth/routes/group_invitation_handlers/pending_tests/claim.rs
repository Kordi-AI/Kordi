use super::*;

#[tokio::test]
#[ignore = "Requires a task-owned disposable PostgreSQL database"]
async fn claim_is_idempotent_and_accept_joins_once_for_the_owner_only() {
    let h = harness().await;
    let (admin, member) = (h.account("Maya Chen").await, h.account("Ethan").await);
    let (friend, stranger) = (h.account("Ana").await, h.account("Other").await);
    let group = h.group(&admin, &member).await;

    let stored: (String, String) = query_as(
        "SELECT group_title, group_snapshot->>'groupTitle' FROM cloud_group_invitations
         WHERE invitation_id = $1",
    )
    .bind(&group.invitation_id)
    .fetch_one(&h.pool)
    .await
    .unwrap();
    assert_eq!(stored.0, "Reading group");
    assert_eq!(stored.1, "Reading group");

    let (status, first) = h.claim(&friend, &group.token).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let pending = &first["pending"];
    assert_eq!(pending["invitationId"], group.invitation_id.as_str());
    assert_eq!(pending["groupName"], "Reading group");
    assert_eq!(pending["inviterName"], "Maya Chen");
    assert_eq!(pending["memberCount"], 2);
    assert!(pending["expiresAt"].as_str().is_some());
    assert_eq!(
        first["deepLink"],
        group_invite_deep_link(&group.token).as_str()
    );
    let (status, second) = h.claim(&friend, &group.token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second["pending"]["id"], pending["id"]);
    let listed = h.pending(&friend).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0], *pending);
    assert!(h.pending(&stranger).await.is_empty());

    // The same link and a pending claim follow a rename, even if the room keeps its name.
    query("UPDATE cloud_chat_conversations SET group_title = 'Book club' WHERE legacy_session_id = $1")
        .bind(&group.group_id)
        .execute(&h.pool)
        .await
        .unwrap();
    let page = axum::http::Request::get(format!("/g/{}", group.token))
        .body(Body::empty())
        .unwrap();
    let (status, _, html) = h.request(page).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("<title>Maya Chen invited you to Book club · Kordi</title>"));
    assert!(html.contains("<h1>Maya Chen invited you to Book club</h1>"));
    assert!(!html.contains("Book reviews"));
    let resolve = format!("/v1/cloud/invitations/groups/resolve/{}", group.token);
    let (status, preview) = h.send("GET", &resolve, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["group"]["name"], "Book club");
    assert_eq!(h.pending(&friend).await[0]["groupName"], "Book club");

    let id = pending["id"].as_str().unwrap();
    let accept = format!("/v1/cloud/invitations/groups/pending/{id}/accept");
    let dismiss = format!("/v1/cloud/invitations/groups/pending/{id}");
    let (status, body) = h.send("POST", &accept, Some(&stranger.token), None).await;
    assert_eq!(
        (status, body["errorCode"].clone()),
        (StatusCode::NOT_FOUND, json!("invitation_unavailable"))
    );
    let (status, _) = h
        .send("DELETE", &dismiss, Some(&stranger.token), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, joined) = h.send("POST", &accept, Some(&friend.token), None).await;
    assert_eq!(status, StatusCode::OK, "{joined}");
    assert_eq!(joined["conversationId"], group.conversation_id.as_str());
    assert_eq!(joined["status"], "joined");
    assert_eq!(joined["groupId"], group.group_id.as_str());
    assert_eq!(joined["groupTitle"], "Book club");
    assert!(
        h.pending(&friend).await.is_empty(),
        "a member sees no pending invitation"
    );
    let (status, again) = h.send("POST", &accept, Some(&friend.token), None).await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(again["status"], "already_joined");
    assert_eq!(again["conversationId"], group.conversation_id.as_str());

    let (status, body) = h.claim(&friend, &group.token).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["errorCode"], "already_member");
    assert_eq!(body["conversationId"], group.conversation_id.as_str());
    let (status, body) = h.claim(&admin, &group.token).await;
    assert_eq!(
        (status, body["errorCode"].clone()),
        (StatusCode::CONFLICT, json!("already_member"))
    );
}
