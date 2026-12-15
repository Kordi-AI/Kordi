//! The local agent CLIs a Kordi turn can run on, and the protocol each speaks.
//!
//! Claude Code and Codex are driven through their own structured protocols, so
//! the user's installed CLI and sign-in run the turn.
//! Every other agent is driven over the Agent Client Protocol.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RuntimeProtocol {
    /// `claude -p --input-format stream-json --output-format stream-json`.
    ClaudeStreamJson,
    /// `codex app-server` JSON-RPC over stdio.
    CodexAppServer,
    /// Agent Client Protocol over stdio.
    Acp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub command: &'static str,
    pub args: &'static [&'static str],
    pub env: &'static [(&'static str, &'static str)],
    pub protocol: RuntimeProtocol,
}

pub const RUNTIMES: &[RuntimeSpec] = &[
    RuntimeSpec {
        id: "claude",
        label: "Claude Code",
        command: "claude",
        args: &[],
        env: &[],
        protocol: RuntimeProtocol::ClaudeStreamJson,
    },
    RuntimeSpec {
        id: "codex",
        label: "Codex",
        command: "codex",
        args: &["app-server"],
        env: &[],
        protocol: RuntimeProtocol::CodexAppServer,
    },
    RuntimeSpec {
        id: "omp",
        label: "OMP",
        command: "omp",
        args: &["acp"],
        // A PTY bash would open a terminal overlay that ACP cannot draw.
        env: &[("PI_NO_PTY", "1")],
        protocol: RuntimeProtocol::Acp,
    },
    RuntimeSpec {
        id: "gemini",
        label: "Gemini CLI",
        command: "gemini",
        // A saved auto-approval mode must not bypass Kordi's approval prompt.
        args: &["--acp", "--approval-mode", "default"],
        env: &[("NO_BROWSER", "true")],
        protocol: RuntimeProtocol::Acp,
    },
    RuntimeSpec {
        id: "opencode",
        label: "OpenCode",
        command: "opencode",
        args: &["acp"],
        env: &[
            ("OPENCODE_CLIENT", "acp"),
            ("OPENCODE_ENABLE_QUESTION_TOOL", "false"),
        ],
        protocol: RuntimeProtocol::Acp,
    },
    RuntimeSpec {
        id: "claude-agent-acp",
        label: "Claude Code (ACP adapter)",
        command: "claude-agent-acp",
        args: &[],
        env: &[],
        protocol: RuntimeProtocol::Acp,
    },
    RuntimeSpec {
        id: "codex-acp",
        label: "Codex (ACP adapter)",
        command: "codex-acp",
        args: &[],
        env: &[],
        protocol: RuntimeProtocol::Acp,
    },
];

pub fn spec(id: &str) -> Option<&'static RuntimeSpec> {
    RUNTIMES.iter().find(|spec| spec.id == id)
}
