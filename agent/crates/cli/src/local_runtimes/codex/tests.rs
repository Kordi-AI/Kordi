use super::*;

fn describe(events: Vec<DriverEvent>) -> Vec<String> {
    events
        .into_iter()
        .map(|event| match event {
            DriverEvent::Session(id) => format!("session:{id}"),
            DriverEvent::Text(text) => format!("text:{text}"),
            DriverEvent::Thinking(text) => format!("thinking:{text}"),
            DriverEvent::ToolStart { id, name, input } => format!("start:{id}:{name}:{input}"),
            DriverEvent::ToolOutput { id, chunk } => format!("output:{id}:{chunk}"),
            DriverEvent::ToolEnd {
                id,
                content,
                is_error,
            } => {
                format!("end:{id}:{is_error}:{content:?}")
            }
            DriverEvent::Plan(steps) => format!("plan:{steps:?}"),
            DriverEvent::Status(status) => format!("status:{status}"),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn app_server_notifications_map_to_text_tools_and_plans() {
    let mut mapper = CodexMapper::default();
    let mut events = Vec::new();
    for (method, params) in [
        ("thread/started", json!({"thread": {"id": "th-1"}})),
        (
            "item/started",
            json!({"item": {"type": "reasoning", "id": "r1"}}),
        ),
        (
            "item/reasoning/summaryTextDelta",
            json!({"itemId": "r1", "delta": "think"}),
        ),
        (
            "item/started",
            json!({"item": {"type": "commandExecution", "id": "c1", "command": "ls", "cwd": "/w"}}),
        ),
        (
            "item/commandExecution/outputDelta",
            json!({"itemId": "c1", "delta": "a.txt\n"}),
        ),
        (
            "item/completed",
            json!({"item": {"type": "commandExecution", "id": "c1", "status": "completed", "aggregatedOutput": "a.txt\n", "exitCode": 0}}),
        ),
        (
            "item/started",
            json!({"item": {"type": "mcpToolCall", "id": "m1", "server": "kordi", "tool": "reflection", "arguments": {"note": "x"}}}),
        ),
        (
            "item/completed",
            json!({"item": {"type": "mcpToolCall", "id": "m1", "status": "completed", "result": {"content": [{"type": "text", "text": "saved"}]}}}),
        ),
        (
            "turn/plan/updated",
            json!({"plan": [{"step": "Read", "status": "completed"}, {"step": "Fix", "status": "inProgress"}]}),
        ),
        (
            "item/agentMessage/delta",
            json!({"itemId": "a1", "delta": "Done"}),
        ),
        (
            "item/completed",
            json!({"item": {"type": "agentMessage", "id": "a1", "text": "Done"}}),
        ),
        (
            "item/completed",
            json!({"item": {"type": "agentMessage", "id": "a2", "text": "Unstreamed"}}),
        ),
        (
            "item/completed",
            json!({"item": {"type": "commandExecution", "id": "c2", "status": "failed", "aggregatedOutput": "", "exitCode": 2}}),
        ),
        ("account/rateLimits/updated", json!({})),
    ] {
        events.extend(mapper.map(method, &params));
    }
    assert_eq!(
        describe(events),
        [
            "session:th-1",
            "thinking:think",
            r#"start:c1:bash:{"command":"ls","cwd":"/w"}"#,
            "output:c1:a.txt\n",
            r#"end:c1:false:[Text { text: "a.txt\n" }]"#,
            r#"start:m1:mcp__kordi__reflection:{"note":"x"}"#,
            r#"end:m1:false:[Text { text: "saved" }]"#,
            r#"plan:[PlanStep { content: "Read", done: true, active: false }, PlanStep { content: "Fix", done: false, active: true }]"#,
            "text:Done",
            "text:Unstreamed",
            r#"end:c2:true:[Text { text: "\n[exit code 2]" }]"#,
        ]
    );
}

#[test]
fn turn_completion_reports_how_the_turn_ended() {
    let mut mapper = CodexMapper::default();
    let done = |mapper: &CodexMapper, status: &str, interrupted| {
        mapper.outcome(
            "turn/completed",
            &json!({"turn": {"status": status}}),
            interrupted,
        )
    };
    assert_eq!(done(&mapper, "completed", false), Some(TurnStop::Completed));
    assert_eq!(
        done(&mapper, "interrupted", false),
        Some(TurnStop::Cancelled)
    );
    assert_eq!(done(&mapper, "failed", true), Some(TurnStop::Cancelled));
    mapper.map(
        "error",
        &json!({"error": {"message": "usage limit reached"}, "willRetry": false}),
    );
    assert_eq!(
        done(&mapper, "failed", false),
        Some(TurnStop::Failed("Codex: usage limit reached".into()))
    );
    assert_eq!(mapper.outcome("turn/started", &json!({}), false), None);
}

#[test]
fn a_file_change_ends_with_its_unified_diff() {
    let mut mapper = CodexMapper::default();
    let changes = json!([{"path": "/w/a.txt", "kind": {"type": "update", "move_path": null},
                          "diff": "@@ -1 +1 @@\n-x\n+y\n"}]);
    let mut events = mapper.map(
        "item/completed",
        &json!({"item": {"type": "fileChange", "id": "f1", "status": "completed", "changes": changes}}),
    );
    events.extend(mapper.map(
        "item/completed",
        &json!({"item": {"type": "fileChange", "id": "f2", "status": "declined", "changes": changes}}),
    ));
    assert_eq!(
        describe(events),
        [
            r#"end:f1:false:[Text { text: "--- /w/a.txt\n+++ /w/a.txt\n@@ -1 +1 @@\n-x\n+y\n" }]"#,
            r#"end:f2:true:[Text { text: "Changes not applied (declined)" }]"#,
        ]
    );
}
