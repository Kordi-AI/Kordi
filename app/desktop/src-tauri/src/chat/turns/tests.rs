use super::*;

#[tokio::test]
async fn new_admission_preserves_recent_terminal_snapshots_for_publishers() {
    fn handle(id: &str, completed_at_ms: Option<i64>) -> super::super::DesktopChatTurnHandle {
        super::super::DesktopChatTurnHandle {
            snapshot: Arc::new(Mutex::new(DesktopChatTurnSnapshot {
                id: id.into(),
                session_id: id.into(),
                prompt: String::new(),
                status: if completed_at_ms.is_some() {
                    "complete"
                } else {
                    "starting"
                }
                .into(),
                message: String::new(),
                assistant_text: "Result".into(),
                thinking_text: String::new(),
                segments: Vec::new(),
                tools: vec![],
                completed: completed_at_ms.is_some(),
                succeeded: completed_at_ms.is_some(),
                started_at_ms: completed_at_ms.unwrap_or_else(super::super::now_millis),
                completed_at_ms,
                transcript_entry_id: None,
                error: None,
                retry_reason: None,
                transcript_refresh_required: false,
                background_follow_up: None,
                stop_reason: None,
                runtime: None,
            })),
            cancel: tokio_util::sync::CancellationToken::new(),
            execution_lease_deadline: Arc::new(Mutex::new(None)),
            lease_refusal: Default::default(),
        }
    }
    let manager = DesktopChatManager::default();
    let now = super::super::now_millis();
    {
        let mut turns = manager.turns.lock().await;
        turns.insert("recent".into(), handle("recent", Some(now)));
        turns.insert(
            "expired".into(),
            handle("expired", Some(now - 6 * 60 * 1_000)),
        );
    }
    let (_previous, _completion) =
        reserve_turn_in_session(&manager, "next".into(), handle("next", None))
            .await
            .unwrap();
    assert!(
        turn_snapshot_by_id(&manager, "recent")
            .await
            .unwrap()
            .completed
    );
    assert!(turn_snapshot_by_id(&manager, "expired").await.is_err());
    assert!(
        !turn_snapshot_by_id(&manager, "next")
            .await
            .unwrap()
            .completed
    );
}

fn persisted_message(
    role: &str,
    timestamp_ms: i64,
    cancelled: bool,
) -> kordi_cli::desktop_runtime::DesktopChatMessage {
    kordi_cli::desktop_runtime::DesktopChatMessage {
        role: role.to_string(),
        sender: None,
        text: String::new(),
        detail: None,
        time_label: String::new(),
        timestamp_ms,
        failed: false,
        cancelled,
        attachments: Vec::new(),
        thinking_text: None,
        segments: Vec::new(),
        tools: Vec::new(),
        entry_id: cancelled.then(|| "entry:aborted".to_string()),
    }
}

#[test]
fn persisted_abort_completes_only_its_mounted_live_turn() {
    let mut turn = DesktopChatTurnSnapshot {
        id: "turn-live".to_string(),
        session_id: "session-live".to_string(),
        prompt: "work".to_string(),
        status: "tooling".to_string(),
        message: "Tool failed".to_string(),
        assistant_text: String::new(),
        thinking_text: String::new(),
        segments: Vec::new(),
        tools: vec![DesktopChatToolSnapshot {
            id: "tool-failed".to_string(),
            name: "read".to_string(),
            status: "error".to_string(),
            arguments: String::new(),
            live_output: String::new(),
            result_text: Some("late failure".to_string()),
            detail: None,
            artifact_path: None,
            tool_layer: None,
            is_error: true,
        }],
        completed: false,
        succeeded: false,
        started_at_ms: 100,
        completed_at_ms: None,
        transcript_entry_id: None,
        error: Some("tool failed".to_string()),
        retry_reason: None,
        transcript_refresh_required: false,
        background_follow_up: None,
        stop_reason: None,
        runtime: None,
    };

    assert!(!reconcile_persisted_cancelled_turn(
        &mut turn,
        &[persisted_message("assistant", 99, true)],
    ));
    assert!(reconcile_persisted_cancelled_turn(
        &mut turn,
        &[
            persisted_message("user", 100, false),
            persisted_message("assistant", 200, true),
        ],
    ));
    assert!(turn.completed);
    assert_eq!(turn.status, "cancelled");
    assert_eq!(turn.message, "Response stopped");
    assert_eq!(turn.completed_at_ms, Some(200));
    assert_eq!(turn.transcript_entry_id.as_deref(), Some("entry:aborted"));
    assert!(turn.error.is_none());
}

#[test]
fn tool_result_before_start_keeps_the_background_session_result() {
    let snapshot = Arc::new(Mutex::new(DesktopChatTurnSnapshot {
        id: "turn".to_string(),
        session_id: "session".to_string(),
        prompt: String::new(),
        status: "streaming".to_string(),
        message: String::new(),
        assistant_text: String::new(),
        thinking_text: String::new(),
        segments: Vec::new(),
        tools: vec![],
        completed: false,
        succeeded: false,
        started_at_ms: 0,
        completed_at_ms: None,
        transcript_entry_id: None,
        error: None,
        retry_reason: None,
        transcript_refresh_required: false,
        background_follow_up: None,
        stop_reason: None,
        runtime: None,
    }));
    let result = "Background session: {\"sessionId\":\"child\",\"title\":\"Count lines\",\"status\":\"running\"}";
    apply_desktop_turn_event(
        &snapshot,
        &TurnEvent::ToolExecuting {
            id: "call-1".to_string(),
        },
    );
    apply_desktop_turn_event(
        &snapshot,
        &TurnEvent::ToolResult {
            id: "call-1".to_string(),
            name: "task_operator".to_string(),
            content: vec![kordi_core::types::ContentBlock::Text {
                text: result.to_string(),
            }],
            details: None,
            artifact_path: None,
            is_error: false,
        },
    );
    apply_desktop_turn_event(
        &snapshot,
        &TurnEvent::ToolCallStart {
            id: "call-1".to_string(),
            name: "task_operator".to_string(),
        },
    );
    apply_desktop_turn_event(
        &snapshot,
        &TurnEvent::ToolCallDelta {
            id: "call-1".to_string(),
            args: "{\"action\":\"spawn\"}".to_string(),
        },
    );

    let turn = snapshot_turn(&snapshot).unwrap();
    assert_eq!(turn.tools.len(), 1);
    let tool = &turn.tools[0];
    assert_eq!(tool.name, "task_operator");
    assert_eq!(tool.status, "done");
    assert_eq!(tool.result_text.as_deref(), Some(result));
    assert_eq!(tool.arguments, "{\"action\":\"spawn\"}");
}

#[test]
fn a_retry_shows_the_provider_reason_until_it_ends() {
    let snapshot = Arc::new(Mutex::new(DesktopChatTurnSnapshot {
        id: "turn".to_string(),
        session_id: "session".to_string(),
        prompt: String::new(),
        status: "streaming".to_string(),
        message: String::new(),
        assistant_text: String::new(),
        thinking_text: String::new(),
        segments: Vec::new(),
        tools: vec![],
        completed: false,
        succeeded: false,
        started_at_ms: 0,
        completed_at_ms: None,
        transcript_entry_id: None,
        error: None,
        retry_reason: None,
        transcript_refresh_required: false,
        background_follow_up: None,
        stop_reason: None,
        runtime: None,
    }));
    let reason = "Codex is at capacity, please try again later (code=turn_rate_limit_exceeded)";
    apply_desktop_turn_event(
        &snapshot,
        &TurnEvent::AutoRetryStart {
            attempt: 2,
            max_attempts: 10,
            delay_ms: 1_000,
            error_message: reason.to_string(),
        },
    );
    {
        let turn = snapshot.lock().unwrap();
        assert_eq!(turn.status, "retrying");
        assert_eq!(turn.retry_reason.as_deref(), Some(reason));
        assert!(turn.error.is_none());
    }
    apply_desktop_turn_event(&snapshot, &TurnEvent::AutoRetryEnd);
    assert!(snapshot.lock().unwrap().retry_reason.is_none());
}

#[tokio::test]
async fn a_server_lease_longer_than_forty_seconds_keeps_the_turn_running() {
    let now = super::super::now_millis();
    let handle = super::super::DesktopChatTurnHandle {
        snapshot: Arc::new(Mutex::new(DesktopChatTurnSnapshot {
            id: "leased".into(),
            session_id: "leased".into(),
            prompt: String::new(),
            status: "starting".into(),
            message: String::new(),
            assistant_text: String::new(),
            thinking_text: String::new(),
            segments: Vec::new(),
            tools: vec![],
            completed: false,
            succeeded: false,
            started_at_ms: now,
            completed_at_ms: None,
            transcript_entry_id: None,
            error: None,
            retry_reason: None,
            transcript_refresh_required: false,
            background_follow_up: None,
            stop_reason: None,
            runtime: None,
        })),
        cancel: tokio_util::sync::CancellationToken::new(),
        execution_lease_deadline: Arc::new(Mutex::new(None)),
        lease_refusal: Default::default(),
    };
    let watched = handle.clone();
    let manager = DesktopChatManager::default();
    manager.turns.lock().await.insert("leased".into(), handle);
    // A slow server answered with a 120 s lease; the renderer stops 5 s early.
    renew_execution_lease(&manager, "leased", now + 115_000, None)
        .await
        .unwrap();
    let deadline = watched.execution_lease_deadline.lock().unwrap().unwrap();
    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
    assert!(
        remaining > std::time::Duration::from_secs(100),
        "the native watchdog must not cut the server lease to 40 s"
    );
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!watched.cancel.is_cancelled());

    // The first stop reason wins; a later stop does not rename it.
    let owner_stop = super::super::DesktopTurnStopReason {
        account_id: Some("acct_owner".into()),
        ..super::super::DesktopTurnStopReason::of_kind("user")
    };
    let cancelled = cancel_turn_by_id(&manager, "leased", Some(owner_stop.clone()))
        .await
        .unwrap();
    assert_eq!(cancelled.stop_reason, Some(owner_stop.clone()));
    assert!(watched.cancel.is_cancelled());
    let again = cancel_turn_by_id(
        &manager,
        "leased",
        Some(super::super::DesktopTurnStopReason::of_kind("signed_out")),
    )
    .await
    .unwrap();
    assert_eq!(again.stop_reason, Some(owner_stop));
}

#[test]
fn stop_reasons_from_the_web_view_keep_known_kinds_only() {
    use super::super::DesktopTurnStopReason;
    assert_eq!(DesktopTurnStopReason::of_kind("reboot").sanitized(), None);
    let reason = DesktopTurnStopReason {
        status: Some(42),
        code: Some("x".repeat(65)),
        ..DesktopTurnStopReason::of_kind("lease_lapsed")
    }
    .sanitized()
    .unwrap();
    assert_eq!(reason, DesktopTurnStopReason::of_kind("lease_lapsed"));
    assert_eq!(
        serde_json::to_value(DesktopTurnStopReason::lease_lapsed(Some(
            &super::super::DesktopSyncRefusal {
                status: 401,
                code: "unauthorized".into()
            }
        )))
        .unwrap(),
        serde_json::json!({"kind":"lease_lapsed","status":401,"code":"unauthorized"})
    );
}

#[test]
fn streamed_text_starts_a_paragraph_after_a_tool_call_or_message_start() {
    let snapshot = Arc::new(Mutex::new(DesktopChatTurnSnapshot {
        id: "turn".to_string(),
        session_id: "session".to_string(),
        prompt: String::new(),
        status: "streaming".to_string(),
        message: String::new(),
        assistant_text: String::new(),
        thinking_text: String::new(),
        segments: Vec::new(),
        tools: vec![],
        completed: false,
        succeeded: false,
        started_at_ms: 0,
        completed_at_ms: None,
        transcript_entry_id: None,
        error: None,
        retry_reason: None,
        transcript_refresh_required: false,
        background_follow_up: None,
        stop_reason: None,
        runtime: None,
    }));
    for event in [
        TurnEvent::TextStart,
        TurnEvent::TextDelta("You have 50 ".into()),
        TurnEvent::TextDelta("notifications.".into()),
        TurnEvent::ToolCallStart {
            id: "call-reach".into(),
            name: "reach_out".into(),
        },
        TurnEvent::TextStart,
        TurnEvent::TextDelta("Please paste ".into()),
        TurnEvent::TextDelta("the Slack link.".into()),
    ] {
        apply_desktop_turn_event(&snapshot, &event);
    }
    assert_eq!(
        snapshot_turn(&snapshot).unwrap().assistant_text,
        "You have 50 notifications.\n\nPlease paste the Slack link."
    );
}

#[tokio::test]
async fn a_deleted_account_stops_unfinished_turns_as_a_sign_out() {
    fn handle(id: &str, completed: bool) -> super::super::DesktopChatTurnHandle {
        super::super::DesktopChatTurnHandle {
            snapshot: Arc::new(Mutex::new(DesktopChatTurnSnapshot {
                id: id.into(),
                session_id: id.into(),
                prompt: String::new(),
                status: if completed { "complete" } else { "running" }.into(),
                message: String::new(),
                assistant_text: String::new(),
                thinking_text: String::new(),
                segments: Vec::new(),
                tools: vec![],
                completed,
                succeeded: completed,
                started_at_ms: super::super::now_millis(),
                completed_at_ms: None,
                transcript_entry_id: None,
                error: None,
                retry_reason: None,
                transcript_refresh_required: false,
                background_follow_up: None,
                stop_reason: None,
                runtime: None,
            })),
            cancel: tokio_util::sync::CancellationToken::new(),
            execution_lease_deadline: Arc::new(Mutex::new(None)),
            lease_refusal: Default::default(),
        }
    }
    let manager = DesktopChatManager::default();
    let running = handle("running", false);
    let finished = handle("finished", true);
    {
        let mut turns = manager.turns.lock().await;
        turns.insert("running".into(), running.clone());
        turns.insert("finished".into(), finished.clone());
    }
    let signed_out = DesktopTurnStopReason::of_kind("signed_out");
    assert_eq!(
        cancel_unfinished_turns(&manager, signed_out.clone()).await,
        1
    );
    assert!(running.cancel.is_cancelled());
    assert_eq!(
        snapshot_turn(&running.snapshot).unwrap().stop_reason,
        Some(signed_out)
    );
    assert!(!finished.cancel.is_cancelled());
    assert_eq!(snapshot_turn(&finished.snapshot).unwrap().stop_reason, None);
}
