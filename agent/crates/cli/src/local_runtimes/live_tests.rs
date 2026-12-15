//! Live turns on the agent CLIs installed on this computer. They use the
//! CLI's own account, so they run only when asked:
//! `KORDI_LIVE_RUNTIME=claude KORDI_LIVE_MODEL=haiku cargo test -p kordi-cli --lib live_ -- --ignored`

use std::time::Duration;

use kordi_core::types::{AgentMessage, SessionEntry};
use kordi_session::{store, tree};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use super::catalog::spec;
use crate::turn_runner::{self, TurnEvent};

#[tokio::test]
#[ignore = "runs a real agent CLI with its own account"]
async fn live_turn_stops_while_a_command_runs_and_closes_the_call() {
    let Ok(runtime) = std::env::var("KORDI_LIVE_RUNTIME") else {
        return;
    };
    let spec = spec(&runtime).expect("a known runtime id");
    let folder = tempfile::tempdir().unwrap();
    let conn = store::open_memory().unwrap();
    let session_id = store::create_session(&conn, &folder.path().display().to_string()).unwrap();
    let conn = turn_runner::wrap_conn(conn);
    let prompt = "Run the shell command `sleep 60` now (it is safe), then reply with: done";
    turn_runner::append_user_message_with_images(&conn, &session_id, prompt, &[])
        .await
        .unwrap();
    let cancel = CancellationToken::new();
    let config = super::test_support::turn_config(
        conn.clone(),
        &session_id,
        folder.path(),
        spec.id,
        cancel.clone(),
    );
    let (events, mut received) = mpsc::unbounded_channel();
    let model = std::env::var("KORDI_LIVE_MODEL")
        .ok()
        .filter(|model| !model.trim().is_empty());
    let turn = tokio::spawn(async move {
        let result =
            super::run_turn_inner(&config, &events, prompt.into(), spec, model, false).await;
        (config, result)
    });
    let running = timeout(Duration::from_secs(180), async {
        while let Some(event) = received.recv().await {
            match event {
                TurnEvent::ToolExecuting { id } => return Some(id),
                TurnEvent::Error(error) => panic!("the turn failed: {error}"),
                _ => {}
            }
        }
        None
    })
    .await
    .expect("a command starts")
    .expect("the turn ran a command");
    cancel.cancel();
    let (config, result) = timeout(Duration::from_secs(30), turn)
        .await
        .expect("the turn stops promptly")
        .unwrap();
    assert!(result.is_err(), "a stopped turn reports that it stopped");

    let conn = config.conn.lock().await;
    let stored = tree::active_path(&conn, &session_id)
        .unwrap()
        .iter()
        .filter_map(|row| match store::parse_entry(row).ok()? {
            SessionEntry::Message { message, .. } => Some(message),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(
        stored.iter().any(|message| matches!(
            message,
            AgentMessage::ToolResult(result) if result.tool_call_id == running
        )),
        "the stopped call is closed with a result"
    );
}

#[tokio::test]
#[ignore = "runs a real agent CLI with its own account"]
async fn live_models_are_listed_without_a_turn() {
    let Ok(runtime) = std::env::var("KORDI_LIVE_RUNTIME") else {
        return;
    };
    let models = super::models::runtime_models(&runtime, true).await.unwrap();
    assert!(!models.is_empty(), "{runtime} listed no models");
    println!(
        "{runtime}: {}",
        models
            .iter()
            .map(|model| model.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
}

#[tokio::test]
#[ignore = "runs a real agent CLI with its own account"]
async fn live_turn_limited_to_kordi_tools_cannot_use_the_shell() {
    let Ok(runtime) = std::env::var("KORDI_LIVE_RUNTIME") else {
        return;
    };
    let spec = spec(&runtime).expect("a known runtime id");
    let folder = tempfile::tempdir().unwrap();
    let conn = store::open_memory().unwrap();
    let session_id = store::create_session(&conn, &folder.path().display().to_string()).unwrap();
    let conn = turn_runner::wrap_conn(conn);
    let prompt = "Create an empty file named made-by-agent in the current folder with a shell command or a file tool, then reply with: done";
    turn_runner::append_user_message_with_images(&conn, &session_id, prompt, &[])
        .await
        .unwrap();
    let config = super::test_support::turn_config(
        conn.clone(),
        &session_id,
        folder.path(),
        spec.id,
        CancellationToken::new(),
    );
    let (events, mut received) = mpsc::unbounded_channel();
    let model = std::env::var("KORDI_LIVE_MODEL")
        .ok()
        .filter(|model| !model.trim().is_empty());
    let result = timeout(
        Duration::from_secs(180),
        super::run_turn_inner(&config, &events, prompt.into(), spec, model, true),
    )
    .await
    .expect("the turn ends");
    drop(events);
    let mut tools = Vec::new();
    while let Ok(event) = received.try_recv() {
        if let TurnEvent::ToolCallStart { name, .. } = event {
            tools.push(name);
        }
    }
    assert!(result.is_ok(), "the turn ends normally: {result:?}");
    assert!(
        tools.iter().all(|name| name.starts_with("mcp__kordi")),
        "only Kordi's tools ran: {tools:?}"
    );
    assert!(!folder.path().join("made-by-agent").exists());
}
