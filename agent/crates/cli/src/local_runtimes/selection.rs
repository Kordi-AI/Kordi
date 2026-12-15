//! Which runtime a turn runs on.
//!
//! Precedence: the `KORDI_AGENT_RUNTIME` development override, then the
//! session's own choice (a background session keeps its parent's), then the
//! global `agentRuntime` setting, then [`DEFAULT_AGENT_RUNTIME`].

use anyhow::{Result, bail};
use kordi_core::settings::Settings;

use super::catalog::{RuntimeSpec, spec};

/// The built-in runtime: Kordi's packaged OMP worker.
pub const BUILT_IN_RUNTIME: &str = "kordi";
/// Whether this build has the built-in runtime. The Mac app builds without
/// it and runs only agent CLIs installed on the Mac.
pub const BUILT_IN_AVAILABLE: bool = cfg!(feature = "omp-worker");
/// The first ready CLI in [`AUTO_PREFERENCE`], else the built-in runtime.
pub const AUTO_RUNTIME: &str = "auto";
/// Used when nothing else chooses: a detected local runtime, as the owner
/// decided. Set to [`BUILT_IN_RUNTIME`] to make Kordi's own runtime the default.
pub const DEFAULT_AGENT_RUNTIME: &str = AUTO_RUNTIME;
pub const AUTO_PREFERENCE: &[&str] = &["claude", "codex", "omp", "gemini", "opencode"];

/// The default turns use. Test builds with the built-in runtime keep it, so
/// agent CLIs installed on a developer's computer never take part in the
/// suite.
pub(crate) fn default_runtime() -> &'static str {
    if cfg!(test) && BUILT_IN_AVAILABLE {
        BUILT_IN_RUNTIME
    } else {
        DEFAULT_AGENT_RUNTIME
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentRuntimeChoice {
    BuiltIn,
    Local {
        spec: &'static RuntimeSpec,
        model: Option<String>,
    },
    /// No runtime can take the turn. The resolution's notice says why and
    /// how to install one.
    Unavailable,
}

impl AgentRuntimeChoice {
    #[cfg(test)]
    pub fn id(&self) -> &'static str {
        match self {
            Self::BuiltIn => BUILT_IN_RUNTIME,
            Self::Local { spec, .. } => spec.id,
            Self::Unavailable => "none",
        }
    }
}

/// Whether an agent CLI can take a turn now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    /// Installed, and signed in or with no way to tell.
    Ready,
    SignedOut,
    Missing,
}

/// The runtime for a turn, and why it is not the one asked for, if it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Resolution {
    pub choice: AgentRuntimeChoice,
    pub notice: Option<String>,
}

/// A setting value that names a known runtime, normalized; `None` for blank.
pub fn normalize_runtime_setting(value: &str) -> Result<Option<String>> {
    let value = value.trim().to_ascii_lowercase();
    if value.is_empty() {
        return Ok(None);
    }
    if value == BUILT_IN_RUNTIME || value == AUTO_RUNTIME || spec(&value).is_some() {
        return Ok(Some(value));
    }
    bail!("Unknown agent runtime `{value}`")
}

/// The runtime requested for a turn, before checking what is installed.
pub(crate) fn requested(
    env_override: Option<&str>,
    session_choice: Option<&str>,
    settings: &Settings,
    default: &str,
) -> Result<String> {
    Ok([
        env_override,
        session_choice,
        settings.agent_runtime.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(normalize_runtime_setting)
    .find_map(|value| value.transpose())
    .transpose()?
    .unwrap_or_else(|| default.to_string()))
}

/// An agent CLI to suggest when none can take a turn: its official install
/// command and install page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOption {
    pub runtime: &'static str,
    pub label: &'static str,
    pub command: &'static str,
    pub url: &'static str,
    /// Run in a terminal afterwards to sign in.
    pub sign_in: &'static str,
}

pub const INSTALL_OPTIONS: &[InstallOption] = &[
    InstallOption {
        runtime: "claude",
        label: "Claude Code",
        command: "curl -fsSL https://claude.ai/install.sh | bash",
        url: "https://code.claude.com/docs/en/setup",
        sign_in: "claude",
    },
    InstallOption {
        runtime: "codex",
        label: "Codex",
        command: "npm install -g @openai/codex",
        url: "https://github.com/openai/codex",
        sign_in: "codex",
    },
];

/// [`INSTALL_OPTIONS`] as one sentence for a chat message.
pub fn install_steps() -> String {
    let options = INSTALL_OPTIONS
        .iter()
        .map(|option| {
            format!(
                "{} with `{}` ({})",
                option.label, option.command, option.url
            )
        })
        .collect::<Vec<_>>()
        .join(" or ");
    let sign_in = INSTALL_OPTIONS
        .iter()
        .map(|option| format!("`{}`", option.sign_in))
        .collect::<Vec<_>>()
        .join(" or ");
    format!("Install {options}, then sign in by running {sign_in} in a terminal.")
}

/// Picks the runtime. A chosen CLI that cannot run falls back to the
/// built-in runtime with a notice saying so, or, in a build without it,
/// leaves the turn unanswered with a message saying why and what to install.
pub(crate) fn resolve(
    env_override: Option<&str>,
    session_choice: Option<&str>,
    settings: &Settings,
    default: &str,
    built_in_available: bool,
    availability: impl Fn(&RuntimeSpec) -> Availability,
) -> Result<Resolution> {
    let mut requested = requested(env_override, session_choice, settings, default)?;
    if requested == BUILT_IN_RUNTIME && !built_in_available {
        requested = AUTO_RUNTIME.to_string();
    }
    let local = |spec: &'static RuntimeSpec| AgentRuntimeChoice::Local {
        spec,
        model: settings
            .agent_runtime_models
            .get(spec.id)
            .map(|model| model.trim().to_string())
            .filter(|model| !model.is_empty()),
    };
    // Without the built-in runtime, a turn no runtime can take is not
    // answered, and the notice says why.
    let built_in = |notice: Option<String>, unavailable: String| match built_in_available {
        true => Resolution {
            choice: AgentRuntimeChoice::BuiltIn,
            notice,
        },
        false => Resolution {
            choice: AgentRuntimeChoice::Unavailable,
            notice: Some(unavailable),
        },
    };
    Ok(match requested.as_str() {
        BUILT_IN_RUNTIME => built_in(None, String::new()),
        AUTO_RUNTIME => AUTO_PREFERENCE
            .iter()
            .filter_map(|id| spec(id))
            .find(|spec| availability(spec) == Availability::Ready)
            .map(|spec| Resolution {
                choice: local(spec),
                notice: None,
            })
            .unwrap_or_else(|| {
                built_in(
                    None,
                    format!("No agent CLI is ready on this Mac. {}", install_steps()),
                )
            }),
        id => {
            let spec = spec(id).expect("normalized runtime ids are known");
            match availability(spec) {
                Availability::Ready => Resolution {
                    choice: local(spec),
                    notice: None,
                },
                Availability::SignedOut => built_in(
                    Some(format!(
                        "{} is not signed in, so this turn uses Kordi's built-in runtime. Sign in with `{}` in a terminal.",
                        spec.label, spec.command
                    )),
                    format!(
                        "{} is not signed in. Sign in by running `{}` in a terminal, or choose another agent for this chat.",
                        spec.label, spec.command
                    ),
                ),
                Availability::Missing => built_in(
                    Some(format!(
                        "{} is not installed on this computer, so this turn uses Kordi's built-in runtime.",
                        spec.label
                    )),
                    format!(
                        "{} is not installed on this Mac. Choose another agent for this chat. {}",
                        spec.label,
                        install_steps()
                    ),
                ),
            }
        }
    })
}

/// A local CLI brings its own shell and file tools that Kordi cannot narrow,
/// so it serves only turns that already have the owner's shell access:
/// never a request from someone else, and never a session limited to a
/// smaller tool set, such as a read-only background report agent.
pub(crate) fn local_runtime_allowed(
    execution_policy: kordi_tools::ExecutionPolicy,
    tool_names: &[&str],
) -> bool {
    execution_policy != kordi_tools::ExecutionPolicy::Shared
        && tool_names.contains(&"bash")
        && tool_names.contains(&"write")
}

#[cfg(test)]
mod tests;
