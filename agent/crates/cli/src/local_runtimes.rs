//! Local agent runtimes: the agent CLIs installed on this computer (Claude
//! Code, Codex, OMP, Gemini CLI and others) as engines for Kordi's turns.
//!
//! The built-in packaged OMP worker stays one runtime among them. A turn on a
//! local runtime keeps Kordi's transcript, system prompt and tools; the CLI
//! brings its own sign-in, model and workspace tools.

mod acp;
mod catalog;
mod chat_choice;
mod claude;
mod codex;
mod diffs;
mod discovery;
mod events;
mod history;
mod launch;
#[cfg(test)]
mod live_tests;
mod mcp;
#[allow(dead_code, reason = "the desktop app lists a runtime's models")]
mod models;
mod report;
mod selection;
mod sign_in;
#[cfg(test)]
mod test_support;
mod turn;
mod usage;

pub use catalog::RuntimeSpec;
#[allow(unused_imports, reason = "the desktop app lists and chooses runtimes")]
pub use catalog::{RUNTIMES, RuntimeProtocol};
#[allow(unused_imports, reason = "the desktop app lists and chooses runtimes")]
pub use chat_choice::set_chat_choice;
pub use chat_choice::{ChatChoice, chat_choice};
#[allow(unused_imports, reason = "the desktop app lists and chooses runtimes")]
pub use discovery::{DiscoveredRuntime, discover};
#[allow(
    unused_imports,
    reason = "the CLI binary has no desktop transcript projection"
)]
pub(crate) use history::NATIVE_SESSION_ENTRY;
#[allow(unused_imports, reason = "the desktop context ring reads it")]
pub(crate) use history::runtime_context;
pub(crate) use history::{last_runtime, notice_entry};
#[allow(unused_imports, reason = "the desktop app lists models and limits")]
pub use models::{RuntimeModel, runtime_models};
pub use report::print_runtimes;
pub use selection::Availability;
#[allow(unused_imports, reason = "the desktop app lists and chooses runtimes")]
pub use selection::{
    AUTO_PREFERENCE, AUTO_RUNTIME, BUILT_IN_RUNTIME, DEFAULT_AGENT_RUNTIME,
    normalize_runtime_setting,
};
pub(crate) use selection::{AgentRuntimeChoice, default_runtime, local_runtime_allowed, resolve};
pub(crate) use turn::{StartFailure, finish_turn, run_turn_inner, runtime_event};
#[allow(unused_imports, reason = "the desktop app lists models and limits")]
pub use usage::{LimitWindow, RuntimeLimits, runtime_limits};

/// Whether `spec` can take a turn now. Runs the CLI's status command the
/// first time, so call it off async threads.
pub fn availability(spec: &RuntimeSpec) -> Availability {
    match discovery::find_runtime(spec) {
        None => Availability::Missing,
        Some(path) => match sign_in::signed_in(spec, &path) {
            Some(false) => Availability::SignedOut,
            _ => Availability::Ready,
        },
    }
}

/// The label a person sees for a runtime id, the built-in one included.
pub fn runtime_label(id: &str) -> &'static str {
    catalog::spec(id).map_or("Kordi", |spec| spec.label)
}

/// The runtime a chat's next owner turn runs on: a CLI id or the built-in
/// one, and the notice a fallback would show. Checks sign-in, so call it off
/// async threads.
pub fn effective_runtime(chat_choice: Option<&str>) -> anyhow::Result<(String, Option<String>)> {
    let settings = kordi_core::settings::Settings::load_global();
    let resolution = resolve(
        None,
        chat_choice,
        &settings,
        default_runtime(),
        availability,
    )?;
    let id = match resolution.choice {
        AgentRuntimeChoice::BuiltIn => BUILT_IN_RUNTIME,
        AgentRuntimeChoice::Local { spec, .. } => spec.id,
    };
    Ok((id.to_string(), resolution.notice))
}
