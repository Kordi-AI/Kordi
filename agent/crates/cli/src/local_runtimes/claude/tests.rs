use super::*;

fn map_all(lines: &[Value]) -> Vec<String> {
    let mut mapper = ClaudeMapper::default();
    lines
        .iter()
        .flat_map(|line| mapper.map(line))
        .map(|event| match event {
            DriverEvent::Session(id) => format!("session:{id}"),
            DriverEvent::Model(model) => format!("model:{model}"),
            DriverEvent::Text(text) => format!("text:{text}"),
            DriverEvent::Thinking(text) => format!("thinking:{text}"),
            DriverEvent::ToolStart { id, name, input } => format!("start:{id}:{name}:{input}"),
            DriverEvent::ToolEnd {
                id,
                content,
                is_error,
            } => format!("end:{id}:{is_error}:{content:?}"),
            DriverEvent::Plan(steps) => format!("plan:{}", steps.len()),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn stream_json_lines_map_to_one_stream_of_text_tools_and_results() {
    let lines = [
        json!({"type":"system","subtype":"hook_started","session_id":"s"}),
        json!({"type":"system","subtype":"init","session_id":"sess-1","model":"claude-opus-5-5"}),
        json!({"type":"stream_event","event":{"type":"message_start","message":{"id":"m1"}},"parent_tool_use_id":null}),
        json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"hmm"}},"parent_tool_use_id":null}),
        json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Listing"}},"parent_tool_use_id":null}),
        json!({"type":"assistant","message":{"id":"m1","content":[
            {"type":"thinking","thinking":"hmm"},
            {"type":"text","text":"Listing"},
            {"type":"tool_use","id":"tu1","name":"Bash","input":{"command":"ls"}}
        ]},"parent_tool_use_id":null}),
        json!({"type":"assistant","message":{"id":"sub","content":[{"type":"text","text":"subagent"}]},"parent_tool_use_id":"tu9"}),
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu1","content":"a.txt","is_error":false}]},"parent_tool_use_id":null}),
        json!({"type":"assistant","message":{"id":"m2","content":[
            {"type":"text","text":"Unstreamed reply"},
            {"type":"tool_use","id":"tu2","name":"TodoWrite","input":{"todos":[{"content":"a","status":"completed"}]}}
        ]},"parent_tool_use_id":null}),
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu2","content":"ok"}]}}),
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu3","content":[{"type":"text","text":"boom"}],"is_error":true}]}}),
        json!({"type":"rate_limit_event"}),
    ];
    assert_eq!(
        map_all(&lines),
        [
            "session:sess-1",
            "model:claude-opus-5-5",
            "thinking:hmm",
            "text:Listing",
            r#"start:tu1:Bash:{"command":"ls"}"#,
            r#"end:tu1:false:[Text { text: "a.txt" }]"#,
            "text:Unstreamed reply",
            "plan:1",
            r#"end:tu3:true:[Text { text: "boom" }]"#,
        ]
    );
}

#[test]
fn result_lines_end_the_turn() {
    assert_eq!(
        outcome(
            &json!({"type":"result","subtype":"success","is_error":false}),
            false
        ),
        Some(TurnStop::Completed)
    );
    assert_eq!(
        outcome(
            &json!({"type":"result","subtype":"error_during_execution","is_error":true}),
            true
        ),
        Some(TurnStop::Cancelled)
    );
    assert_eq!(
        outcome(
            &json!({"type":"result","subtype":"success","is_error":true,"result":"API Error: overloaded"}),
            false
        ),
        Some(TurnStop::Failed(
            "Claude Code: API Error: overloaded".into()
        ))
    );
    assert_eq!(outcome(&json!({"type":"assistant"}), false), None);
}

#[test]
fn a_prompt_carries_images_before_its_text() {
    let message = user_message("look", &[("AAAA".into(), "image/png".into())]);
    assert_eq!(
        message["message"]["content"][0]["source"]["media_type"],
        "image/png"
    );
    assert_eq!(message["message"]["content"][1]["text"], "look");
}

#[test]
fn an_edit_result_carries_its_patch_as_a_unified_diff() {
    let patch = json!({
        "filePath": "/w/notes.txt",
        "structuredPatch": [{"oldStart": 2, "oldLines": 1, "newStart": 2, "newLines": 1,
                             "lines": ["-beta", "+BETA"]}]
    });
    let lines = [
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"e1",
            "content":"The file /w/notes.txt has been updated."}]},"tool_use_result":patch}),
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"e2",
            "content":"String not found","is_error":true}]},"tool_use_result":patch}),
    ];
    assert_eq!(
        map_all(&lines),
        [
            r#"end:e1:false:[Text { text: "--- /w/notes.txt\n+++ /w/notes.txt\n@@ -2,1 +2,1 @@\n-beta\n+BETA\n" }]"#,
            r#"end:e2:true:[Text { text: "String not found" }]"#,
        ]
    );
}

#[test]
fn a_turn_limited_to_kordi_tools_starts_claude_without_its_own_tools() {
    let spec: &'static crate::local_runtimes::RuntimeSpec = &crate::local_runtimes::RUNTIMES[0];
    let mut request = LaunchRequest::probe(spec, "/bin/claude".into());
    request.instructions = "Be Kordi.".into();
    let owner = launch_args(&request, "/private/mcp.json", Some("s1"));
    assert!(
        owner
            .windows(2)
            .any(|pair| pair == ["--permission-mode", "acceptEdits"])
    );
    assert!(!owner.contains(&"--tools".to_string()));
    assert!(owner.windows(2).any(|pair| pair == ["--resume", "s1"]));

    request.access = Access::KordiToolsOnly;
    let restricted = launch_args(&request, "/private/mcp.json", None);
    assert!(restricted.windows(2).any(|pair| pair == ["--tools", ""]));
    assert!(restricted.contains(&"--strict-mcp-config".to_string()));
    assert!(
        restricted
            .windows(2)
            .any(|pair| pair == ["--mcp-config", "/private/mcp.json"])
    );
    assert!(
        restricted
            .windows(2)
            .any(|pair| pair == ["--permission-mode", "default"])
    );
    assert!(!restricted.contains(&"acceptEdits".to_string()));
}
