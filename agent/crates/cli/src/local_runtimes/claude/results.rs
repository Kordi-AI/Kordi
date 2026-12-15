//! Claude Code's tool results. An edit's result also carries a structured
//! patch, which the transcript shows as a diff.

use kordi_core::types::ContentBlock;
use serde_json::Value;

use super::super::diffs::claude_patch;
use super::super::events::DriverEvent;

/// The tool results in one `user` line of the stream.
pub(super) fn tool_results(line: &Value) -> Vec<DriverEvent> {
    let blocks = line
        .pointer("/message/content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("tool_result"))
        .collect::<Vec<_>>();
    // `tool_use_result` describes the line's only tool result.
    let patch = match blocks.as_slice() {
        [_] => line.get("tool_use_result").and_then(claude_patch),
        _ => None,
    };
    blocks
        .into_iter()
        .filter_map(|block| {
            let is_error = block
                .get("is_error")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let content = match &patch {
                Some(diff) if !is_error => vec![ContentBlock::Text { text: diff.clone() }],
                _ => result_content(block.get("content").unwrap_or(&Value::Null)),
            };
            Some(DriverEvent::ToolEnd {
                id: block.get("tool_use_id")?.as_str()?.to_string(),
                content,
                is_error,
            })
        })
        .collect()
}

fn result_content(content: &Value) -> Vec<ContentBlock> {
    match content {
        Value::String(text) => vec![ContentBlock::Text { text: text.clone() }],
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| match block.get("type").and_then(Value::as_str)? {
                "text" => Some(ContentBlock::Text {
                    text: block.get("text")?.as_str()?.to_string(),
                }),
                "image" => Some(ContentBlock::Image {
                    data: block.pointer("/source/data")?.as_str()?.to_string(),
                    mime_type: block.pointer("/source/media_type")?.as_str()?.to_string(),
                }),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}
