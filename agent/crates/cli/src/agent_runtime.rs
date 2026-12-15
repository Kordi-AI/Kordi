//! One engine selection boundary for every local agent entry point.
//!
//! A turn runs on Kordi's built-in OMP worker, the legacy Rust loop (for
//! development), or an agent CLI installed on this computer. A CLI that is
//! missing, signed out or fails to start hands the turn to the built-in
//! runtime, and the chat says so.

use anyhow::{Result, bail};
use kordi_core::settings::Settings;
use kordi_hooks::Event;
use tokio::sync::mpsc;

use crate::local_runtimes::{self, AgentRuntimeChoice, Availability, RuntimeSpec, StartFailure};
use crate::turn_runner::{self, TurnConfig, TurnEvent};

#[derive(Clone, Debug, PartialEq, Eq)]
enum AgentTurnEngine {
    /// Kordi's packaged OMP worker.
    Omp,
    /// The legacy in-process Rust loop, for development only.
    Rust,
    /// An agent CLI installed on this computer.
    Local {
        spec: &'static RuntimeSpec,
        model: Option<String>,
    },
}

impl AgentTurnEngine {
    fn runtime_id(&self) -> Option<&'static str> {
        match self {
            Self::Omp => Some(local_runtimes::BUILT_IN_RUNTIME),
            Self::Rust => None,
            Self::Local { spec, .. } => Some(spec.id),
        }
    }
}

/// The engine for a turn, and why it is not the one asked for, if it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
struct EnginePlan {
    engine: AgentTurnEngine,
    notice: Option<String>,
}

/// The development engine override: `omp` (or unset) or `rust`.
fn engine_override(value: &str) -> Result<Option<AgentTurnEngine>> {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "omp" => Ok(None),
        "rust" => Ok(Some(AgentTurnEngine::Rust)),
        _ => bail!("Invalid agent engine setting; expected omp or rust"),
    }
}

struct EngineInputs<'a> {
    engine_override: &'a str,
    default_runtime: &'a str,
    runtime_override: Option<&'a str>,
    session_runtime: Option<&'a str>,
    settings: &'a Settings,
    execution_policy: kordi_tools::ExecutionPolicy,
    tool_names: &'a [&'a str],
}

fn select_engine(
    inputs: EngineInputs<'_>,
    availability: impl Fn(&RuntimeSpec) -> Availability,
) -> Result<EnginePlan> {
    let plan = |engine, notice| EnginePlan { engine, notice };
    if let Some(engine) = engine_override(inputs.engine_override)? {
        return Ok(plan(engine, None));
    }
    // Shared and restricted turns never reach a local CLI, so its choice
    // (or its absence) cannot affect them.
    if !local_runtimes::local_runtime_allowed(inputs.execution_policy, inputs.tool_names) {
        return Ok(plan(AgentTurnEngine::Omp, None));
    }
    let resolution = local_runtimes::resolve(
        inputs.runtime_override,
        inputs.session_runtime,
        inputs.settings,
        inputs.default_runtime,
        availability,
    )?;
    let engine = match resolution.choice {
        AgentRuntimeChoice::BuiltIn => AgentTurnEngine::Omp,
        AgentRuntimeChoice::Local { spec, model } => AgentTurnEngine::Local { spec, model },
    };
    Ok(plan(engine, resolution.notice))
}

/// Chooses the engine off the async threads: it reads settings and may ask
/// a CLI whether it is signed in.
async fn plan_turn(config: &TurnConfig, session_runtime: Option<String>) -> Result<EnginePlan> {
    // Keep the old development override usable, but apply it consistently to
    // desktop, CLI, and managed child turns, including release builds.
    let engine = std::env::var("KORDI_AGENT_ENGINE")
        .or_else(|_| std::env::var("KORDI_DESKTOP_TURN_ENGINE"))
        .unwrap_or_default();
    let runtime = std::env::var("KORDI_AGENT_RUNTIME").ok();
    let tool_names = config
        .tool_registry
        .active_tools()
        .iter()
        .map(|tool| tool.name().to_string())
        .collect::<Vec<_>>();
    let cwd = config.tool_ctx.cwd.clone();
    let policy = config.tool_ctx.execution_policy;
    let session_id = config.session_id.clone();
    tokio::task::spawn_blocking(move || {
        let chat = local_runtimes::chat_choice(&session_id);
        let session_runtime =
            session_runtime.or_else(|| chat.as_ref().map(|chat| chat.runtime.clone()));
        let tool_names = tool_names.iter().map(String::as_str).collect::<Vec<_>>();
        let plan = select_engine(
            EngineInputs {
                engine_override: &engine,
                default_runtime: local_runtimes::default_runtime(),
                runtime_override: runtime.as_deref(),
                session_runtime: session_runtime.as_deref(),
                settings: &Settings::load_merged(&cwd),
                execution_policy: policy,
                tool_names: &tool_names,
            },
            local_runtimes::availability,
        )?;
        Ok(with_chat_model(plan, chat.as_ref()))
    })
    .await?
}

/// A model chosen in the chat applies while the chat runs on that runtime.
fn with_chat_model(mut plan: EnginePlan, chat: Option<&local_runtimes::ChatChoice>) -> EnginePlan {
    if let (AgentTurnEngine::Local { spec, model }, Some(chat)) = (&mut plan.engine, chat)
        && chat.runtime == spec.id
        && chat.model.is_some()
    {
        model.clone_from(&chat.model);
    }
    plan
}

/// Stores a visible note about the runtime and shows it live.
async fn record_notice(
    config: &TurnConfig,
    event_tx: &mpsc::UnboundedSender<TurnEvent>,
    text: &str,
) {
    let conn = config.conn.lock().await;
    let parent = turn_runner::get_leaf_raw(&conn, &config.session_id);
    let _ = kordi_session::store::append_entry(
        &conn,
        &config.session_id,
        &local_runtimes::notice_entry(parent, text),
    );
    let _ = event_tx.send(TurnEvent::Status(text.to_string()));
}

/// Notes a change of runtime since the chat's last reply.
async fn note_switch(
    config: &TurnConfig,
    event_tx: &mpsc::UnboundedSender<TurnEvent>,
    engine: &AgentTurnEngine,
) {
    let Some(current) = engine.runtime_id() else {
        return;
    };
    let previous = {
        let conn = config.conn.lock().await;
        local_runtimes::last_runtime(&conn, &config.session_id)
    };
    if let Ok(Some(previous)) = previous
        && previous != current
    {
        let text = format!(
            "Switched from {} to {}. It continues this chat with the recent context.",
            local_runtimes::runtime_label(&previous),
            local_runtimes::runtime_label(current)
        );
        record_notice(config, event_tx, &text).await;
    }
}

/// The note for a CLI that could not start, if `error` is that.
fn start_failure_notice(
    error: &anyhow::Error,
    spec: &RuntimeSpec,
    cancelled: bool,
) -> Option<String> {
    let failure = error
        .downcast_ref::<StartFailure>()
        .filter(|_| !cancelled)?;
    Some(format!(
        "{} could not start ({failure}), so this turn uses Kordi's built-in runtime.",
        spec.label
    ))
}

#[allow(dead_code, reason = "the desktop runtime library runs session turns")]
pub(crate) async fn run_turn(
    config: TurnConfig,
    event_tx: mpsc::UnboundedSender<TurnEvent>,
    prompt: String,
) -> (TurnConfig, Result<()>) {
    run_session_turn(config, event_tx, prompt, None).await
}

/// A turn of a session that may choose its own runtime over the setting.
pub(crate) async fn run_session_turn(
    config: TurnConfig,
    event_tx: mpsc::UnboundedSender<TurnEvent>,
    prompt: String,
    session_runtime: Option<String>,
) -> (TurnConfig, Result<()>) {
    let plan = match plan_turn(&config, session_runtime).await {
        Ok(plan) => plan,
        Err(error) => {
            let _ = turn_runner::append_assistant_error_message(
                &config.conn,
                &config.session_id,
                &config.model,
                &error.to_string(),
            )
            .await;
            let _ = event_tx.send(TurnEvent::Error(error.to_string()));
            return (config, Err(error));
        }
    };
    note_switch(&config, &event_tx, &plan.engine).await;
    if let Some(notice) = &plan.notice {
        record_notice(&config, &event_tx, notice).await;
    }
    match plan.engine {
        AgentTurnEngine::Omp => crate::omp_turn::run_turn(config, event_tx, prompt).await,
        AgentTurnEngine::Rust => turn_runner::run_turn(config, event_tx, prompt).await,
        AgentTurnEngine::Local { spec, model } => {
            let result =
                local_runtimes::run_turn_inner(&config, &event_tx, prompt.clone(), spec, model)
                    .await;
            if let Err(error) = &result
                && let Some(notice) =
                    start_failure_notice(error, spec, config.cancel.is_cancelled())
            {
                let _ = event_tx.send(local_runtimes::runtime_event(
                    spec,
                    "fell_back",
                    Some(notice.clone()),
                ));
                record_notice(&config, &event_tx, &notice).await;
                return crate::omp_turn::run_turn(config, event_tx, prompt).await;
            }
            local_runtimes::finish_turn(&config, &event_tx, &result, spec).await;
            (config, result)
        }
    }
}

#[allow(dead_code, reason = "print mode is compiled in the CLI binary")]
pub(crate) async fn run_print_turn(
    config: &TurnConfig,
    event_tx: &mpsc::UnboundedSender<TurnEvent>,
    prompt: &str,
) -> Result<()> {
    let plan = plan_turn(config, None).await?;
    note_switch(config, event_tx, &plan.engine).await;
    if let Some(notice) = &plan.notice {
        record_notice(config, event_tx, notice).await;
    }
    let result = match plan.engine {
        AgentTurnEngine::Omp => {
            crate::omp_turn::run_turn_inner(config, event_tx, prompt.to_owned()).await
        }
        AgentTurnEngine::Rust => turn_runner::run_turn_inner(config, event_tx, prompt).await,
        AgentTurnEngine::Local { spec, model } => {
            match local_runtimes::run_turn_inner(config, event_tx, prompt.to_owned(), spec, model)
                .await
            {
                Err(error) => {
                    match start_failure_notice(&error, spec, config.cancel.is_cancelled()) {
                        Some(notice) => {
                            record_notice(config, event_tx, &notice).await;
                            crate::omp_turn::run_turn_inner(config, event_tx, prompt.to_owned())
                                .await
                        }
                        None => Err(error),
                    }
                }
                result => result,
            }
        }
    };
    let _ = turn_runner::send_extension_event_safe(
        &config.extensions,
        Event::AgentEnd,
        event_tx,
        "AgentEnd",
    )
    .await;
    result
}

#[cfg(test)]
mod tests;
