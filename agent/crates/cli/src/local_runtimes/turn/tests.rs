use super::*;

#[test]
fn only_kordis_own_tools_are_offered_to_a_local_runtime() {
    let function = |name: &str| json!({"type": "function", "function": {"name": name, "description": name, "parameters": {"properties": {}}}});
    let offered = mcp_tool_definitions(&[
        function("bash"),
        function("read"),
        function("reflection"),
        function("web_search"),
        function("read_session"),
    ]);
    let names = offered
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(names, ["reflection", "read_session"]);
    assert_eq!(offered[0]["inputSchema"]["type"], "object");
}

/// An agent that exits at once, before any session starts.
#[cfg(unix)]
static EXITS_AT_ONCE: RuntimeSpec = RuntimeSpec {
    id: "omp",
    label: "Exits at once",
    command: "false",
    args: &[],
    env: &[],
    protocol: RuntimeProtocol::Acp,
};

#[cfg(unix)]
#[tokio::test]
async fn a_runtime_that_exits_before_its_session_starts_is_a_start_failure_that_stores_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let conn = store::open_memory().unwrap();
    let session_id = store::create_session(&conn, &folder.path().display().to_string()).unwrap();
    let conn = turn_runner::wrap_conn(conn);
    turn_runner::append_user_message_with_images(&conn, &session_id, "hello", &[])
        .await
        .unwrap();
    let config = super::super::test_support::turn_config(
        conn.clone(),
        &session_id,
        folder.path(),
        "omp",
        tokio_util::sync::CancellationToken::new(),
    );
    let (events, _received) = mpsc::unbounded_channel();
    let error = run_turn_inner(
        &config,
        &events,
        "hello".into(),
        &EXITS_AT_ONCE,
        None,
        false,
    )
    .await
    .unwrap_err();
    assert!(error.downcast_ref::<StartFailure>().is_some(), "{error}");
    let conn = conn.lock().await;
    let entries = kordi_session::tree::active_path(&conn, &session_id).unwrap();
    assert_eq!(entries.len(), 1, "only the request is stored");
}
