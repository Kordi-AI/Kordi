//! Cloud transports messages; the existing lease still runs tools on the Mac.
use crate::cloud_session_organization::CloudBearerAuth;
use kordi_cli::desktop_runtime::DesktopCloudExecutionLease;
use kordi_core::error::{KordiError, KordiResult};
use kordi_tools::{ReachOutRequest, ReachOutResponse, ReachOutRuntime};
use serde_json::{json, Value};
use std::sync::Arc;

fn unavailable() -> KordiError {
    KordiError::Tool(kordi_tools::reach_out::not_sent(None, None))
}

/// A refused call keeps the server's error code and message, so the agent
/// can correct it and the failure is diagnosable. A server error keeps only
/// its status code, since its message is not meant for the model (as on the
/// cloud runner).
fn refused(status: reqwest::StatusCode, body: &Value) -> KordiError {
    let http_code = || format!("http_{}", status.as_u16());
    let (code, message) = if status.is_server_error() {
        (http_code(), None)
    } else {
        let code = body["errorCode"].as_str().map(str::to_owned);
        (code.unwrap_or_else(http_code), body["message"].as_str())
    };
    KordiError::Tool(kordi_tools::reach_out::not_sent(Some(&code), message))
}
struct Transport {
    lease: DesktopCloudExecutionLease,
    endpoint: String,
    client: reqwest::Client,
}
impl Transport {
    async fn call(&self, action: &str, id: &str, args: Value) -> KordiResult<Value> {
        let token = crate::cloud_session_refresh::fresh_token_for(&self.lease.owner_account_id)
            .await
            .ok_or_else(unavailable)?;
        let response=self.client.post(&self.endpoint).cloud_bearer_auth(token).json(&json!({"claimId":self.lease.claim_id,"action":action,"toolCallId":id,"arguments":args})).send().await.map_err(|_|unavailable())?;
        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(refused(status, &body));
        }
        response.json().await.map_err(|_| unavailable())
    }
}

/// The server decides who this run may reach: everyone for the owner's own
/// request, only the requester for anyone else's, and nobody on an older
/// server, whose capability check refuses requests from other people.
/// `listed_in_identity`: the turn identity's runtime note already lists whom
/// this run can reach (newer servers), so the guidance is the stable text.
pub(super) async fn build(
    lease: Option<&DesktopCloudExecutionLease>,
    listed_in_identity: bool,
) -> Option<(ReachOutRuntime, String)> {
    let lease = lease?.clone();
    let base = crate::cloud_api_base_url_from_env().ok()?;
    let transport = Arc::new(Transport {
        endpoint: format!(
            "{}/v1/cloud/agent-runs/desktop/{}/agent-exchange",
            base.trim_end_matches('/'),
            lease.run_id
        ),
        lease,
        client: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()?,
    });
    // A missing capability on an older backend leaves the tool hidden.
    let capabilities = transport.call("capabilities", "", json!({})).await.ok()?;
    let guidance = if listed_in_identity {
        listed_guidance(&capabilities)?
    } else {
        guidance(&capabilities)?
    };
    Some((
        ReachOutRuntime {
            reach_out: Arc::new(move |request: ReachOutRequest| {
                let transport = transport.clone();
                Box::pin(async move {
                    let id = request.tool_call_id.as_deref().ok_or_else(unavailable)?;
                    let response = transport.call("send", id, send_arguments(&request)).await?;
                    let id = if response["status"] == "owner_approval_requested" {
                        &response["requestId"]
                    } else {
                        &response["exchangeId"]
                    };
                    Ok(ReachOutResponse {
                        conversation_id: id.as_str().ok_or_else(unavailable)?.into(),
                        target_kind: response["targetKind"].as_str().unwrap_or("agent").into(),
                        target_display_name: response["target"]["name"]
                            .as_str()
                            .unwrap_or("Agent")
                            .into(),
                        target_owner_name: None,
                        response_text: Some(
                            response["message"].as_str().unwrap_or_default().into(),
                        ),
                        status: response["status"].as_str().unwrap_or("pending").into(),
                        timed_out: false,
                    })
                })
            }),
        },
        guidance,
    ))
}

fn listed(value: &Value) -> bool {
    value.as_array().is_some_and(|items| !items.is_empty())
}

fn requester_listed(capabilities: &Value) -> bool {
    capabilities["people"]
        .as_array()
        .is_some_and(|people| people.iter().any(|p| p["requester"] == true))
}

/// The stable guidance when the runtime note lists whom this run can reach.
/// Nobody to reach hides the tool, so the owner's private chat with only
/// their own agent gets no reach_out at all, and a run that cannot ask the
/// requester is told to ask them in its reply.
fn listed_guidance(capabilities: &Value) -> Option<String> {
    let anyone = listed(&capabilities["targets"]) || listed(&capabilities["people"]);
    (capabilities["available"] == true && anyone)
        .then(|| kordi_tools::reach_out::guidance(requester_listed(capabilities)).to_owned())
}

/// The directory the agent sees from a server whose turn identity carries no
/// runtime note: other agents, and people it may ask. Older backends list no
/// people, so only agents are offered there.
fn guidance(capabilities: &Value) -> Option<String> {
    let agents = listed(&capabilities["targets"]);
    let people = listed(&capabilities["people"]);
    if capabilities["available"] != true || !(agents || people) {
        return None;
    }
    let only_requester = !agents
        && capabilities["people"]
            .as_array()
            .is_some_and(|people| people.iter().all(|p| p["requester"] == true));
    if only_requester {
        return Some(format!(
            "If you need information or a decision from the person who asked before you can finish, ask them with reach_out (targetKind person, their accountId) instead of ending your turn with a question; their next message in this conversation, or their reply to your question, continues the task. They are the only one you can ask for this request: do not contact other agents or people. Ask only for what is actually missing, in one message, and never share private context or files; never end with a list of open questions. Follow the receipt to end this turn. Do not poll or resend. Person you can ask: {}.",
            capabilities["people"]
        ));
    }
    let mut text = String::from("Use reach_out to contact another agent or ask a person in this conversation. Send only the explicit question, never private context or files.");
    if agents {
        text.push_str(&format!(
            " Agents: use an exact agentId or an unambiguous @handle from this directory: {}.",
            capabilities["targets"]
        ));
    }
    if people {
        text.push_str(&format!(
            " People: set targetKind to person and use an exact accountId or an unambiguous @handle from this directory: {}. Their next message in this conversation, or their reply to your question, is the answer.",
            capabilities["people"]
        ));
    }
    text.push_str(" When the task involves other participants (plans, times, availability, preferences), first reach_out to each other participant's agent (preferred) or to the person for what only they know");
    if requester_listed(capabilities) {
        text.push_str(", and ask the requester with reach_out for what only the requester knows; never end with a list of open questions. If you need information or a decision from the person who asked (marked requester) before you can finish, ask them with reach_out instead of ending your turn with a question; their reply continues the task.");
    } else {
        text.push_str(". The person who asked cannot be reached with reach_out: they read your reply here, so ask them in your reply.");
    }
    text.push_str(" A successful call queues the request. The request is already visible in this conversation. Do not add an acknowledgement or waiting message. Follow the receipt to end this turn; the reply automatically resumes the original task. Do not poll or resend.");
    Some(text)
}

fn send_arguments(request: &ReachOutRequest) -> Value {
    let mut arguments = json!({"target":request.target,"message":request.message});
    if let Some(kind) = request.target_kind.as_deref() {
        arguments["targetKind"] = json!(kind);
    }
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_are_listed_as_reachable_targets() {
        let both = json!({"available":true,"targets":[{"agentId":"cloud-agent:a","handle":"KordiAlex"}],"people":[{"accountId":"p","name":"Maya","handle":"Maya"}]});
        let text = guidance(&both).unwrap();
        assert!(text.contains("KordiAlex") && text.contains("targetKind to person"));
        assert!(text.contains("\"accountId\":\"p\""));
        let people_only = json!({"available":true,"targets":[],"people":[{"accountId":"p"}]});
        assert!(guidance(&people_only).unwrap().contains("People:"));
        assert!(!text.contains("marked requester"));
        let owner_request = json!({"available":true,"targets":[],"people":[{"accountId":"o","requester":true},{"accountId":"p"}]});
        assert!(guidance(&owner_request)
            .unwrap()
            .contains("ask them with reach_out instead of ending your turn with a question"));
        let shared =
            json!({"available":true,"targets":[],"people":[{"accountId":"o","requester":true}]});
        let requester_only = guidance(&shared).unwrap();
        assert!(requester_only.contains("They are the only one you can ask"));
        assert!(!requester_only.contains("contact another agent"));
        assert!(requester_only.contains("never end with a list of open questions"));
        assert!(text.contains("each other participant's agent (preferred)"));
        let older = json!({"available":true,"targets":[{"agentId":"cloud-agent:a"}]});
        assert!(!guidance(&older).unwrap().contains("People:"));
        assert!(guidance(&json!({"available":true,"targets":[],"people":[]})).is_none());
        assert!(guidance(&json!({"available":false,"people":[{"accountId":"p"}]})).is_none());
    }

    #[test]
    fn the_owner_private_chat_offers_no_requester_target() {
        // Only the owner's other agent is reachable: the guidance never tells
        // the agent to ask the owner with reach_out.
        let own_chat = json!({"available":true,"targets":[{"agentId":"cloud-agent:o","ownerAccountId":"o"}],"people":[]});
        let text = listed_guidance(&own_chat).unwrap();
        assert!(text.contains("ask them in your reply; never use reach_out for that"));
        assert!(!text.contains("ask them with reach_out"));
        let legacy = guidance(&own_chat).unwrap();
        assert!(!legacy.contains("ask the requester with reach_out"));
        assert!(legacy.contains("ask them in your reply"));
        // Nobody reachable, as an older server reports it: no tool at all.
        let nobody = json!({"available":true,"targets":[],"people":[]});
        assert!(listed_guidance(&nobody).is_none());
        assert!(listed_guidance(&json!({"available":false,"targets":[],"people":[]})).is_none());
        let shared =
            json!({"available":true,"targets":[],"people":[{"accountId":"o","requester":true}]});
        assert_eq!(
            listed_guidance(&shared).as_deref(),
            Some(kordi_tools::reach_out::GUIDANCE)
        );
    }

    #[test]
    fn a_refusal_keeps_the_server_code_and_message() {
        let body = json!({"errorCode":"context_unavailable","message":"The person who asked cannot be asked with reach_out in this conversation."});
        let text = refused(reqwest::StatusCode::UNPROCESSABLE_ENTITY, &body).to_string();
        assert!(text.contains("(context_unavailable): The person who asked cannot be asked"));
        assert!(text.contains("Do not claim that a request was sent."));
        let bare = refused(reqwest::StatusCode::BAD_GATEWAY, &Value::Null).to_string();
        assert!(bare.contains("(http_502)"));
        // A server error's own code and message never reach the model.
        let internal = json!({"errorCode":"database_error","message":"relation missing"});
        let text = refused(reqwest::StatusCode::INTERNAL_SERVER_ERROR, &internal).to_string();
        assert!(text.contains("(http_500)"), "{text}");
        assert!(!text.contains("relation missing") && !text.contains("database_error"));
        assert!(text.contains("Do not claim that a request was sent."));
    }

    #[test]
    fn the_target_kind_is_passed_through() {
        let mut request = ReachOutRequest {
            tool_call_id: Some("call".into()),
            target: "@Maya".into(),
            target_kind: Some("person".into()),
            message: "Which day?".into(),
            context: None,
            context_policy: "recent-window".into(),
            include_project_context: false,
            wait_for_response: true,
            timeout_seconds: None,
            parent_session_id: None,
            parent_turn_id: None,
            parent_message_id: None,
            project_id: None,
            project_name: None,
        };
        assert_eq!(
            send_arguments(&request),
            json!({"target":"@Maya","targetKind":"person","message":"Which day?"})
        );
        request.target_kind = None;
        assert!(send_arguments(&request).get("targetKind").is_none());
    }
}
