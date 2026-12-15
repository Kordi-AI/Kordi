use super::*;

fn settings(runtime: Option<&str>) -> Settings {
    Settings {
        agent_runtime: runtime.map(str::to_string),
        ..Settings::default()
    }
}

fn ready(_: &RuntimeSpec) -> Availability {
    Availability::Ready
}

fn only(ids: &'static [&'static str]) -> impl Fn(&RuntimeSpec) -> Availability {
    move |spec| {
        if ids.contains(&spec.id) {
            Availability::Ready
        } else {
            Availability::Missing
        }
    }
}

fn id(resolution: Result<Resolution>) -> String {
    resolution.unwrap().choice.id().to_string()
}

#[test]
fn precedence_is_override_then_session_then_setting_then_default() {
    assert_eq!(
        id(resolve(
            None,
            None,
            &settings(Some("kordi")),
            DEFAULT_AGENT_RUNTIME,
            ready
        )),
        "kordi"
    );
    assert_eq!(
        id(resolve(
            None,
            None,
            &settings(Some("codex")),
            DEFAULT_AGENT_RUNTIME,
            ready
        )),
        "codex"
    );
    assert_eq!(
        id(resolve(
            None,
            Some("claude"),
            &settings(Some("codex")),
            DEFAULT_AGENT_RUNTIME,
            ready
        )),
        "claude"
    );
    assert_eq!(
        id(resolve(
            Some(" OMP "),
            Some("claude"),
            &settings(Some("codex")),
            DEFAULT_AGENT_RUNTIME,
            ready
        )),
        "omp"
    );
    assert_eq!(
        id(resolve(
            None,
            Some("  "),
            &settings(Some("gemini")),
            DEFAULT_AGENT_RUNTIME,
            ready
        )),
        "gemini"
    );
    assert_eq!(
        id(resolve(
            None,
            Some("kordi"),
            &settings(Some("gemini")),
            DEFAULT_AGENT_RUNTIME,
            ready
        )),
        "kordi"
    );
}

#[test]
fn by_default_the_first_ready_cli_runs_claude_code_then_codex_then_the_others() {
    let default = settings(None);
    assert_eq!(
        id(resolve(None, None, &default, DEFAULT_AGENT_RUNTIME, ready)),
        "claude"
    );
    assert_eq!(
        id(resolve(
            None,
            None,
            &default,
            DEFAULT_AGENT_RUNTIME,
            only(&["codex", "omp"])
        )),
        "codex"
    );
    assert_eq!(
        id(resolve(
            None,
            None,
            &default,
            DEFAULT_AGENT_RUNTIME,
            only(&["gemini", "omp"])
        )),
        "omp"
    );
    let claude_signed_out = |spec: &RuntimeSpec| match spec.id {
        "claude" => Availability::SignedOut,
        _ => Availability::Ready,
    };
    assert_eq!(
        id(resolve(
            None,
            None,
            &default,
            DEFAULT_AGENT_RUNTIME,
            claude_signed_out
        )),
        "codex"
    );
    let nothing = resolve(None, None, &default, DEFAULT_AGENT_RUNTIME, only(&[])).unwrap();
    assert_eq!(nothing.choice, AgentRuntimeChoice::BuiltIn);
    assert_eq!(nothing.notice, None, "no CLI is no surprise worth a notice");
}

#[test]
fn a_chosen_cli_that_cannot_run_falls_back_to_the_built_in_runtime_and_says_so() {
    let missing = resolve(
        None,
        None,
        &settings(Some("claude")),
        DEFAULT_AGENT_RUNTIME,
        only(&[]),
    )
    .unwrap();
    assert_eq!(missing.choice, AgentRuntimeChoice::BuiltIn);
    assert!(
        missing
            .notice
            .unwrap()
            .contains("Claude Code is not installed")
    );
    let signed_out = resolve(
        None,
        Some("gemini"),
        &settings(None),
        DEFAULT_AGENT_RUNTIME,
        |_| Availability::SignedOut,
    )
    .unwrap();
    assert_eq!(signed_out.choice, AgentRuntimeChoice::BuiltIn);
    assert!(signed_out.notice.unwrap().contains("Sign in with `gemini`"));
    assert!(
        resolve(
            None,
            None,
            &settings(Some("cursor")),
            DEFAULT_AGENT_RUNTIME,
            ready
        )
        .is_err()
    );
}

#[test]
fn the_model_for_the_chosen_cli_comes_from_its_own_entry() {
    let mut settings = settings(Some("claude"));
    settings
        .agent_runtime_models
        .insert("claude".into(), " haiku ".into());
    settings
        .agent_runtime_models
        .insert("codex".into(), "gpt-5".into());
    match resolve(None, None, &settings, DEFAULT_AGENT_RUNTIME, ready)
        .unwrap()
        .choice
    {
        AgentRuntimeChoice::Local { spec, model } => {
            assert_eq!(spec.id, "claude");
            assert_eq!(model.as_deref(), Some("haiku"));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn local_runtimes_serve_only_turns_that_already_have_owner_shell_access() {
    use kordi_tools::ExecutionPolicy::{Safety, Shared, Yolo};
    let full = ["read", "bash", "edit", "write", "reflection"];
    assert!(local_runtime_allowed(Yolo, &full));
    assert!(local_runtime_allowed(Safety, &full));
    assert!(!local_runtime_allowed(Shared, &full));
    assert!(!local_runtime_allowed(
        Yolo,
        &["search_sessions", "read_session"]
    ));
    assert!(!local_runtime_allowed(Yolo, &["read", "bash"]));
}
