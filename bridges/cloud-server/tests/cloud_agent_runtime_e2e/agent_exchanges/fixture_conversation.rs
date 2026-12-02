use super::*;

pub(super) async fn create(
    pool: &sqlx_postgres::PgPool,
    people: &[TestAccount],
    kind: ConversationKind,
    requester: usize,
    prompt: &str,
) -> (String, String) {
    let private = matches!(kind, ConversationKind::Ai);
    let group = matches!(kind, ConversationKind::Group);
    let session = if private {
        format!("session:self-agent:{}:default", people[0].account_id)
    } else if group {
        format!("session:group:{}", uuid::Uuid::new_v4())
    } else {
        let mut ids = [people[0].account_id.clone(), people[1].account_id.clone()];
        ids.sort();
        format!("session:direct-person:{}:{}", ids[0], ids[1])
    };
    let owner = &people[0];
    let asker = &people[requester];
    let conversation = create_test_conversation(
        pool,
        &owner.account_id,
        &session,
        kind,
        people[1..if group {
            3
        } else if private {
            1
        } else {
            2
        }]
            .iter()
            .map(|p| p.account_id.clone())
            .collect(),
    )
    .await;
    let logical = uuid::Uuid::new_v4().to_string();
    let participants: Vec<Value> = people
        .iter()
        .map(|p| json!({"accountId":p.account_id,"displayName":"Synthetic participant"}))
        .collect();
    let envelope = json!({"kind":"group-message","groupId":session,"createdByAccountId":owner.account_id,"actor":{"accountId":owner.account_id,"displayName":"Synthetic owner"},"participants":participants,
            "message":{"id":logical,"senderAccountId":asker.account_id,"senderKind":"human","text":prompt,"createdAtMs":chrono::Utc::now().timestamp_millis(),"targetCloudAgentId":format!("cloud-agent:{}",owner.account_id),"targetCloudAgentOwnerAccountId":owner.account_id,"targetCloudAgentName":"Kordi"}});
    let wire = insert_test_message(
        pool,
        &asker.account_id,
        conversation,
        &if group {
            format!(
                "kordi-cloud-group:{}",
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(envelope.to_string())
            )
        } else {
            prompt.into()
        },
    )
    .await;
    let logical = if group { logical } else { wire };
    (session, logical)
}
