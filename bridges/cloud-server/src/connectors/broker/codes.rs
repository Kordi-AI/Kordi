pub const INVALID_REQUEST: &str = "invalid_request";
pub const LEASE_INVALID: &str = "lease_invalid";
pub const NOT_FOUND: &str = "connector_not_found";
pub const NOT_CONNECTED: &str = "connector_not_connected";
pub const AGENT_NOT_GRANTED: &str = "agent_not_granted";
pub const UNKNOWN_TOOL: &str = "unknown_tool";
pub const NOT_ON_LEASE: &str = "tool_not_on_lease";
pub const ACT_DISABLED: &str = "act_disabled";
pub const BLOCKED_BACKGROUND: &str = "blocked_background";
pub const REQUESTER_NOT_OWNER: &str = "requester_not_owner";
pub const ACT_REQUIRES_DESKTOP: &str = "act_requires_desktop";
pub const UNAVAILABLE: &str = "connector_unavailable";
pub const PROVIDER_FAILED: &str = "provider_failed";
pub const BUDGET_EXCEEDED: &str = "connector_budget_exceeded";
pub const SERVER_ERROR: &str = "server_error";

/// Codes the HTTP route answers with 403.
pub const FORBIDDEN: [&str; 7] = [
    LEASE_INVALID,
    NOT_ON_LEASE,
    AGENT_NOT_GRANTED,
    ACT_DISABLED,
    BLOCKED_BACKGROUND,
    REQUESTER_NOT_OWNER,
    ACT_REQUIRES_DESKTOP,
];
