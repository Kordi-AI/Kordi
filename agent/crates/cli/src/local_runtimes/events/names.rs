//! Recognizing Kordi's own tools in a runtime's tool names, and the status
//! line a plan becomes.

use std::collections::HashSet;

use super::{KORDI_MCP_SERVER, PlanStep};

pub(super) fn kordi_tool_in<'a>(tools: &'a HashSet<String>, reported: &str) -> Option<&'a str> {
    let lower = reported.trim().to_ascii_lowercase();
    if let Some(tool) = lower.strip_prefix(&format!("mcp__{KORDI_MCP_SERVER}__")) {
        return tools.get(tool).map(String::as_str);
    }
    let tokens = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>();
    // `kordi_reflection`, `kordi__reflection` or `mcp__kordi_reflection` as one token.
    let joined = tokens.iter().find_map(|token| {
        let rest = token
            .strip_prefix("mcp")
            .map(|rest| rest.trim_start_matches('_'))
            .unwrap_or(token)
            .strip_prefix(KORDI_MCP_SERVER)?;
        let tool = rest.trim_start_matches(['_', '-']);
        if tool.len() == rest.len() {
            return None;
        }
        tools.get(tool).map(String::as_str)
    });
    if joined.is_some() {
        return joined;
    }
    // `kordi/reflection` or `reflection (kordi MCP Server)`.
    if !tokens.contains(&KORDI_MCP_SERVER) {
        return None;
    }
    tools
        .iter()
        .filter(|tool| tokens.contains(&tool.as_str()))
        .max_by_key(|tool| tool.len())
        .map(String::as_str)
}

pub(super) fn plan_status(steps: &[PlanStep]) -> Option<String> {
    if steps.is_empty() {
        return None;
    }
    let done = steps.iter().filter(|step| step.done).count();
    let current = steps
        .iter()
        .find(|step| step.active)
        .or_else(|| steps.iter().find(|step| !step.done))
        .map(|step| step.content.trim())
        .filter(|content| !content.is_empty());
    Some(match current {
        Some(current) => format!("Plan {done}/{}: {current}", steps.len()),
        None => format!("Plan {done}/{} done", steps.len()),
    })
}
