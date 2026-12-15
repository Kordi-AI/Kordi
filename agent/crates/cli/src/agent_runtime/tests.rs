use super::*;
use kordi_tools::ExecutionPolicy::{Shared, Yolo};

const OWNER_TOOLS: &[&str] = &["read", "bash", "edit", "write", "reflection"];

fn inputs<'a>(settings: &'a Settings, engine: &'a str) -> EngineInputs<'a> {
    EngineInputs {
        engine_override: engine,
        default_runtime: crate::local_runtimes::DEFAULT_AGENT_RUNTIME,
        runtime_override: None,
        session_runtime: None,
        settings,
        execution_policy: Yolo,
        tool_names: OWNER_TOOLS,
        built_in_available: true,
    }
}

fn ready(_: &RuntimeSpec) -> Availability {
    Availability::Ready
}

fn engine_id(plan: EnginePlan) -> &'static str {
    match plan.engine {
        AgentTurnEngine::Omp => "omp-worker",
        AgentTurnEngine::Rust => "rust",
        AgentTurnEngine::Local { spec, .. } => spec.id,
        AgentTurnEngine::Unavailable(_) => "none",
    }
}

#[test]
fn a_detected_cli_is_the_default_and_legacy_rust_requires_an_explicit_selection() {
    let settings = Settings::default();
    let select = |engine| engine_id(select_engine(inputs(&settings, engine), ready).unwrap());
    assert_eq!(select(""), "claude");
    assert_eq!(
        select(" OMP "),
        "claude",
        "the old override names the default engine"
    );
    assert_eq!(select("rust"), "rust");
    assert!(select_engine(inputs(&settings, "unknown"), ready).is_err());
    let none = select_engine(inputs(&settings, ""), |_| Availability::Missing).unwrap();
    assert_eq!(none.engine, AgentTurnEngine::Omp);
}

#[test]
fn the_runtime_setting_and_a_chats_choice_switch_owner_turns_between_engines() {
    let mut settings = Settings::default();
    for (runtime, expected) in [
        ("claude", "claude"),
        ("codex", "codex"),
        ("omp", "omp"),
        ("kordi", "omp-worker"),
    ] {
        settings.agent_runtime = Some(runtime.into());
        assert_eq!(
            engine_id(select_engine(inputs(&settings, ""), ready).unwrap()),
            expected,
            "{runtime}"
        );
    }
    let mut chat = inputs(&settings, "");
    chat.session_runtime = Some("codex");
    assert_eq!(engine_id(select_engine(chat, ready).unwrap()), "codex");
}

#[test]
fn a_missing_chosen_cli_hands_the_turn_to_the_built_in_runtime_with_a_notice() {
    let settings = Settings {
        agent_runtime: Some("codex".into()),
        ..Settings::default()
    };
    let plan = select_engine(inputs(&settings, ""), |_| Availability::Missing).unwrap();
    assert_eq!(plan.engine, AgentTurnEngine::Omp);
    assert!(plan.notice.unwrap().contains("Codex is not installed"));
}

#[test]
fn shared_and_restricted_turns_stay_on_the_built_in_runtime() {
    let settings = Settings {
        agent_runtime: Some("claude".into()),
        ..Settings::default()
    };
    let mut shared = inputs(&settings, "");
    shared.execution_policy = Shared;
    assert_eq!(
        select_engine(shared, |_| Availability::Missing).unwrap(),
        EnginePlan {
            engine: AgentTurnEngine::Omp,
            notice: None
        },
        "someone else's request does not hear about the owner's CLI"
    );
    let mut report_agent = inputs(&settings, "");
    report_agent.tool_names = &["search_sessions", "read_session"];
    assert_eq!(
        select_engine(report_agent, ready).unwrap().engine,
        AgentTurnEngine::Omp
    );
}

#[test]
fn only_a_start_failure_hands_the_turn_to_the_built_in_runtime() {
    let spec = crate::local_runtimes::RUNTIMES[0];
    let failure = anyhow::Error::new(StartFailure("not signed in".into()));
    let notice = start_failure_notice(&failure, &spec, false, true).unwrap();
    assert_eq!(
        notice,
        "Claude Code could not start (not signed in), so this turn uses Kordi's built-in runtime."
    );
    // Without the built-in runtime, the error itself ends the turn.
    assert_eq!(start_failure_notice(&failure, &spec, false, false), None);
    assert_eq!(start_failure_notice(&failure, &spec, true, true), None);
    assert_eq!(
        start_failure_notice(&anyhow::anyhow!("API error mid-turn"), &spec, false, true),
        None
    );
}

#[test]
fn a_model_chosen_in_the_chat_applies_only_while_the_chat_runs_on_that_runtime() {
    let claude: &'static RuntimeSpec = &crate::local_runtimes::RUNTIMES[0];
    let plan = |model: Option<&str>| EnginePlan {
        engine: AgentTurnEngine::Local {
            spec: claude,
            model: model.map(str::to_string),
            restricted: false,
        },
        notice: None,
    };
    let chat = |runtime: &str, model: Option<&str>| crate::local_runtimes::ChatChoice {
        runtime: runtime.into(),
        model: model.map(str::to_string),
    };
    assert_eq!(
        with_chat_model(plan(Some("haiku")), Some(&chat("claude", Some("opus")))),
        plan(Some("opus"))
    );
    assert_eq!(
        with_chat_model(plan(Some("haiku")), Some(&chat("claude", None))),
        plan(Some("haiku"))
    );
    assert_eq!(
        with_chat_model(plan(None), Some(&chat("codex", Some("gpt-6.3")))),
        plan(None)
    );
    assert_eq!(with_chat_model(plan(None), None), plan(None));
}

#[test]
fn without_the_built_in_runtime_owner_turns_need_a_ready_cli() {
    let settings = Settings::default();
    let mut owner = inputs(&settings, "");
    owner.built_in_available = false;
    let plan = select_engine(owner, |_| Availability::Missing).unwrap();
    match plan.engine {
        AgentTurnEngine::Unavailable(message) => {
            assert!(message.starts_with("No agent CLI is ready on this Mac."));
        }
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(plan.notice, None);
}

#[test]
fn without_the_built_in_runtime_other_peoples_turns_run_on_claude_code_with_only_kordi_tools() {
    let settings = Settings::default();
    let restricted = |runtime: &'static str, shared: bool| {
        let mut turn = inputs(&settings, "");
        turn.built_in_available = false;
        turn.session_runtime = Some(runtime);
        if shared {
            turn.execution_policy = Shared;
        } else {
            turn.tool_names = &["search_sessions", "read_session"];
        }
        select_engine(turn, ready).unwrap().engine
    };
    for shared in [true, false] {
        match restricted("claude", shared) {
            AgentTurnEngine::Local {
                spec, restricted, ..
            } => assert!(spec.id == "claude" && restricted),
            other => panic!("unexpected {other:?}"),
        }
        for runtime in ["codex", "omp", "gemini"] {
            match restricted(runtime, shared) {
                AgentTurnEngine::Unavailable(message) => {
                    assert!(
                        message.starts_with("This request was not run."),
                        "{message}"
                    );
                }
                other => panic!("{runtime}: unexpected {other:?}"),
            }
        }
    }
}
