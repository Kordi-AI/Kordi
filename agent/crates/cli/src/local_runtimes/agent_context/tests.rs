use super::*;
use crate::local_runtimes::catalog::spec;

const SYSTEM_PROMPT: &str = "You are Wren, a helpful agent for the Lee family.

## Available tools
Use four big tool groups, then select a callable subtool.

- Observation: read, web_search.
- Execution: bash, edit, write.

Tool descriptions and schemas are the source of truth.

Guidelines:
- Treat an action request as work to complete.

## Available tools
Use these four big tool groups for selection.
- Observation:
  - read: Read a file.
- Reflection:
  - reflection: Save a lesson.

<desktop_memory_context>
- Prefers short answers.
</desktop_memory_context>";

fn tools() -> Vec<Value> {
    vec![
        json!({"name": "reflection", "description": "Save a lesson for later.\n\nMore detail."}),
        json!({"name": "search_sessions", "description": ""}),
    ]
}

#[test]
fn every_runtime_gets_kordi_identity_first_and_kordi_tools_by_their_mcp_server() {
    let folder = tempfile::tempdir().unwrap();
    for id in ["claude", "codex", "omp"] {
        let text = instructions(SYSTEM_PROMPT, spec(id).unwrap(), folder.path(), &tools());
        assert!(text.starts_with(
            "<kordi-agent>\nYou are the agent described in the Kordi instructions below"
        ));
        assert!(text.contains("You are Wren, a helpful agent for the Lee family."));
        assert!(!text.contains("## Available tools"), "{id}: {text}");
        assert!(!text.contains("Execution: bash, edit, write."));
        assert!(!text.contains("reflection: Save a lesson."));
        assert!(text.contains("Guidelines:\n- Treat an action request as work to complete."));
        assert!(text.contains("<desktop_memory_context>\n- Prefers short answers."));
        assert!(text.ends_with(
            "## Kordi tools\nUse your own tools for files, the shell and the web. Kordi's tools come from the MCP server named `kordi`:\n- reflection: Save a lesson for later.\n- search_sessions"
        ));
    }
    let bare = instructions("Be brief.", spec("claude").unwrap(), folder.path(), &[]);
    assert_eq!(
        bare,
        format!("{IDENTITY}\n\nBe brief."),
        "no tool section without tools"
    );
}

#[test]
fn project_files_the_cli_reads_itself_are_left_out() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join(".git")).unwrap();
    std::fs::write(root.path().join("AGENTS.md"), "Use tabs.\n").unwrap();
    let app = root.path().join("app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(app.join("CLAUDE.md"), "Run the app tests.\n").unwrap();
    let prompt =
        "Base.\n\nKordi global notes.\n\n---\n\nUse tabs.\n\n\n---\n\nRun the app tests.\n";
    let for_runtime = |id: &str| instructions(prompt, spec(id).unwrap(), &app, &[]);

    let codex = for_runtime("codex");
    assert!(!codex.contains("Use tabs."));
    assert!(codex.contains("Run the app tests."));
    let claude = for_runtime("claude");
    assert!(claude.contains("Use tabs."));
    assert!(!claude.contains("Run the app tests."));
    let acp = for_runtime("omp");
    assert!(acp.contains("Use tabs.") && acp.contains("Run the app tests."));
    assert!(codex.contains("Kordi global notes.") && claude.contains("Kordi global notes."));
}

#[test]
fn the_digest_changes_only_with_the_instructions() {
    assert_eq!(instructions_digest("a"), instructions_digest("a"));
    assert_ne!(instructions_digest("a"), instructions_digest("b"));
}

#[test]
fn skills_are_read_by_name_and_a_skill_command_becomes_the_skill() {
    let folder = tempfile::tempdir().unwrap();
    let location = folder.path().join("SKILL.md");
    std::fs::write(&location, "# Review\nCheck the tests.\n").unwrap();
    let prompt = format!(
        "Base.\n<available_skills>\n  <skill>\n    <name>review</name>\n    <description>Review code</description>\n    <location>{}</location>\n  </skill>\n  <skill>\n    <name>gone</name>\n    <location>{}</location>\n  </skill>\n</available_skills>",
        location.display(),
        folder.path().join("missing.md").display()
    );
    let skills = skills(&prompt);
    assert_eq!(
        skills,
        [
            Skill {
                name: "review".into(),
                location: location.clone()
            },
            Skill {
                name: "gone".into(),
                location: folder.path().join("missing.md")
            },
        ]
    );
    assert!(super::skills("No skills here.").is_empty());

    assert_eq!(
        expand_skill_command("/skill:review focus on the parser", &skills),
        "# Review\nCheck the tests.\n\nUser: focus on the parser"
    );
    assert_eq!(
        expand_skill_command("/skill:review", &skills),
        "# Review\nCheck the tests.\n"
    );
    for unchanged in [
        "/skill:unknown x",
        "/skill:gone",
        "Please /skill:review",
        "hello",
    ] {
        assert_eq!(expand_skill_command(unchanged, &skills), unchanged);
    }

    let definition = read_skill_definition(&skills).unwrap();
    assert_eq!(definition["name"], READ_SKILL);
    assert_eq!(
        definition["inputSchema"]["properties"]["name"]["enum"],
        json!(["review", "gone"])
    );
    assert!(read_skill_definition(&[]).is_none());

    let read = |name: &str| read_skill(READ_SKILL, &json!({"name": name}), &skills).unwrap();
    let found = read("review");
    assert!(found.ok);
    assert_eq!(found.content[0]["text"], "# Review\nCheck the tests.\n");
    assert!(!read("gone").ok);
    assert!(!read("other").ok);
    assert!(read_skill("reflection", &json!({}), &skills).is_none());
}

#[test]
fn only_the_messages_a_context_hook_adds_are_passed_on() {
    use kordi_core::types::{ContentBlock, UserMessage};
    let user = |text: &str| {
        AgentMessage::User(UserMessage {
            content: vec![ContentBlock::Text { text: text.into() }],
            timestamp: 1,
        })
    };
    let original = [user("first"), user("second")];
    let replacement = [user("first"), user("Today is a holiday."), user("second")]
        .iter()
        .map(|message| serde_json::to_value(message).unwrap())
        .chain([json!({"not": "a message"})])
        .collect();
    let added = added_messages(&original, replacement);
    assert_eq!(
        serde_json::to_value(&added).unwrap(),
        serde_json::to_value([user("Today is a holiday.")]).unwrap()
    );
}
