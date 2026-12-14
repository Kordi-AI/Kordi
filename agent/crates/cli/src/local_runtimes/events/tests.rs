use super::*;

fn transcript() -> Transcript {
    Transcript::new(["reflection".to_string(), "read_session".to_string()])
}

fn text(text: &str) -> DriverEvent {
    DriverEvent::Text(text.into())
}

fn start(id: &str, name: &str) -> DriverEvent {
    DriverEvent::ToolStart {
        id: id.into(),
        name: name.into(),
        input: serde_json::json!({"command": "ls"}),
    }
}

fn end(id: &str) -> DriverEvent {
    DriverEvent::ToolEnd {
        id: id.into(),
        content: vec![ContentBlock::Text { text: "ok".into() }],
        is_error: false,
    }
}

fn roles(messages: &[AgentMessage]) -> Vec<String> {
    messages
        .iter()
        .map(|message| match message {
            AgentMessage::Assistant(message) => format!(
                "assistant:{:?}:{}",
                message.stop_reason,
                message
                    .content
                    .iter()
                    .map(|content| match content {
                        AssistantContent::Text { text } => format!("text={text}"),
                        AssistantContent::Thinking { thinking } => {
                            format!("thinking={thinking}")
                        }
                        AssistantContent::ToolCall { id, name, .. } => {
                            format!("call={id}/{name}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            AgentMessage::ToolResult(result) => {
                format!("result={}:{}", result.tool_call_id, result.is_error)
            }
            _ => "other".into(),
        })
        .collect()
}

#[test]
fn a_turn_streams_once_and_is_stored_as_model_steps_with_tool_results() {
    let mut transcript = transcript();
    let mut live = Vec::new();
    for event in [
        DriverEvent::Thinking("plan".into()),
        text("Let me "),
        text("check."),
        start("t1", "Bash"),
        DriverEvent::ToolOutput {
            id: "t1".into(),
            chunk: "a\n".into(),
        },
        end("t1"),
        end("t1"),
        text("Done."),
    ] {
        live.extend(transcript.apply(event));
    }
    let kinds = live
        .iter()
        .map(|event| match event {
            TurnEvent::TextStart => "text_start".to_string(),
            TurnEvent::TextDelta(text) => format!("text:{text}"),
            TurnEvent::ThinkingDelta(_) => "thinking".into(),
            TurnEvent::ToolCallStart { id, name } => format!("start:{id}:{name}"),
            TurnEvent::ToolCallDelta { args, .. } => format!("args:{args}"),
            TurnEvent::ToolExecuting { .. } => "executing".into(),
            TurnEvent::ToolOutputDelta { chunk, .. } => format!("output:{}", chunk.trim()),
            TurnEvent::ToolResult { id, .. } => format!("result:{id}"),
            other => format!("{other:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            "thinking",
            "text_start",
            "text:Let me ",
            "text:check.",
            "start:t1:Bash",
            r#"args:{"command":"ls"}"#,
            "executing",
            "output:a",
            "result:t1",
            "text_start",
            "text:Done.",
        ]
    );
    assert_eq!(transcript.final_text(), "Done.");
    let messages = transcript.into_messages("claude", true, 1_000);
    assert_eq!(
        roles(&messages),
        [
            "assistant:ToolUse:thinking=plan,text=Let me check.,call=t1/Bash",
            "result=t1:false",
            "assistant:Stop:text=Done.",
        ]
    );
    let timestamps = messages
        .iter()
        .map(|message| match message {
            AgentMessage::Assistant(message) => message.timestamp,
            AgentMessage::ToolResult(message) => message.timestamp,
            _ => 0,
        })
        .collect::<Vec<_>>();
    assert_eq!(timestamps, [1_000, 1_001, 1_002]);
}

#[test]
fn kordi_tool_calls_reported_by_the_runtime_are_dropped_in_favor_of_the_host_report() {
    let mut transcript = transcript();
    let mut live = Vec::new();
    live.extend(transcript.apply(start("rt-1", "mcp__kordi__reflection")));
    live.extend(transcript.host_tool_started(
        "kordi-1",
        "reflection",
        &serde_json::json!({"note": "x"}),
    ));
    transcript.host_tool_finished(
        "kordi-1",
        "reflection",
        vec![ContentBlock::Text {
            text: "saved".into(),
        }],
        Some(serde_json::json!({"durationMs": 1})),
        false,
    );
    live.extend(transcript.apply(DriverEvent::ToolOutput {
        id: "rt-1".into(),
        chunk: "ignored".into(),
    }));
    live.extend(transcript.apply(end("rt-1")));
    let starts = live
        .iter()
        .filter_map(|event| match event {
            TurnEvent::ToolCallStart { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(starts, ["kordi-1"]);
    assert!(!live.iter().any(|event| matches!(
        event,
        TurnEvent::ToolResult { .. } | TurnEvent::ToolOutputDelta { .. }
    )));
    let messages = transcript.into_messages("codex", true, 0);
    assert_eq!(
        roles(&messages),
        [
            "assistant:ToolUse:call=kordi-1/reflection",
            "result=kordi-1:false"
        ]
    );
}

#[test]
fn kordi_tools_are_recognized_in_the_names_each_runtime_reports() {
    let tools = ["reflection", "read_session", "read"]
        .map(String::from)
        .into_iter()
        .collect::<HashSet<_>>();
    for reported in [
        "mcp__kordi__reflection",
        "kordi__reflection",
        "kordi_reflection",
        "mcp__kordi_reflection",
        "kordi/reflection",
        "reflection (kordi MCP Server)",
        "Kordi: reflection",
    ] {
        assert_eq!(
            kordi_tool_in(&tools, reported),
            Some("reflection"),
            "{reported}"
        );
    }
    assert_eq!(
        kordi_tool_in(&tools, "mcp__kordi__read_session"),
        Some("read_session")
    );
    for reported in [
        "reflection",
        "mcp__other__reflection",
        "Read ~/kordi-notes/reflection.md",
        "mcp__kordi__unknown",
        "Bash",
    ] {
        assert_eq!(kordi_tool_in(&tools, reported), None, "{reported}");
    }
}

#[test]
fn an_unfinished_turn_keeps_its_steps_and_closes_calls_that_never_returned() {
    let mut unfinished = transcript();
    unfinished.apply(text("Working"));
    unfinished.apply(start("t1", "Bash"));
    let messages = unfinished.into_messages("omp", false, 0);
    assert_eq!(
        roles(&messages),
        [
            "assistant:ToolUse:text=Working,call=t1/Bash",
            "result=t1:true"
        ]
    );
    assert!(transcript().into_messages("x", false, 0).is_empty());
    assert_eq!(
        roles(&transcript().into_messages("x", true, 0)),
        ["assistant:Stop:"]
    );
}

#[test]
fn plans_become_a_status_line() {
    let step = |content: &str, done, active| PlanStep {
        content: content.into(),
        done,
        active,
    };
    assert_eq!(
        plan_status(&[
            step("Read", true, false),
            step("Fix", false, true),
            step("Test", false, false)
        ]),
        Some("Plan 1/3: Fix".into())
    );
    assert_eq!(
        plan_status(&[step("Read", true, false)]),
        Some("Plan 1/1 done".into())
    );
    assert_eq!(plan_status(&[]), None);
}
