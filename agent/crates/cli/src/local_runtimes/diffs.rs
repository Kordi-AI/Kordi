//! File edits as unified diffs, so the transcript shows a runtime's edits in
//! its diff view: Claude Code's structured patch for an edit, and the
//! per-file changes Codex reports.

use serde_json::Value;

/// A diff longer than this is cut, so one large file does not fill the
/// transcript.
const DIFF_LIMIT_CHARS: usize = 24_000;

/// Claude Code's `structuredPatch` for one edited file, as a unified diff.
pub(crate) fn claude_patch(result: &Value) -> Option<String> {
    let path = result.get("filePath")?.as_str()?;
    let hunks = result.get("structuredPatch")?.as_array()?;
    if hunks.is_empty() {
        return None;
    }
    let mut diff = format!("--- {path}\n+++ {path}\n");
    for hunk in hunks {
        let number = |key: &str| hunk.get(key).and_then(Value::as_u64).unwrap_or(0);
        diff.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            number("oldStart"),
            number("oldLines"),
            number("newStart"),
            number("newLines")
        ));
        for line in hunk.get("lines")?.as_array()? {
            diff.push_str(line.as_str()?);
            diff.push('\n');
        }
    }
    Some(limited(diff))
}

/// Codex's file changes: an added or deleted file's content, or an
/// update's unified diff.
pub(crate) fn codex_changes(changes: &[Value]) -> Option<String> {
    let mut diff = String::new();
    for change in changes {
        let path = change.get("path")?.as_str()?;
        let text = change
            .get("diff")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match change.pointer("/kind/type").and_then(Value::as_str)? {
            "add" => whole_file(&mut diff, "/dev/null", path, text, '+'),
            "delete" => whole_file(&mut diff, path, "/dev/null", text, '-'),
            _ if text.trim().is_empty() => return None,
            _ => {
                if !text.starts_with("--- ") {
                    diff.push_str(&format!("--- {path}\n+++ {path}\n"));
                }
                diff.push_str(text);
                if !text.ends_with('\n') {
                    diff.push('\n');
                }
            }
        }
    }
    (!diff.is_empty()).then(|| limited(diff))
}

fn whole_file(diff: &mut String, old: &str, new: &str, content: &str, sign: char) {
    let count = content.lines().count();
    let range = format!("{},{count}", usize::from(count > 0));
    let (old_range, new_range) = if sign == '+' {
        ("0,0".to_string(), range)
    } else {
        (range, "0,0".to_string())
    };
    diff.push_str(&format!(
        "--- {old}\n+++ {new}\n@@ -{old_range} +{new_range} @@\n"
    ));
    for line in content.lines() {
        diff.push(sign);
        diff.push_str(line);
        diff.push('\n');
    }
}

fn limited(diff: String) -> String {
    if diff.len() <= DIFF_LIMIT_CHARS {
        return diff;
    }
    let mut end = DIFF_LIMIT_CHARS;
    while !diff.is_char_boundary(end) {
        end -= 1;
    }
    let cut = diff[..end].rfind('\n').map_or(end, |line_end| line_end + 1);
    format!("{}… the rest of the diff is not shown\n", &diff[..cut])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_claude_edit_becomes_a_unified_diff() {
        let result = json!({
            "filePath": "/work/notes.txt", "oldString": "beta", "newString": "BETA",
            "structuredPatch": [{"oldStart": 1, "oldLines": 3, "newStart": 1, "newLines": 3,
                                 "lines": [" alpha", "-beta", "+BETA", " gamma"]}]
        });
        assert_eq!(
            claude_patch(&result).unwrap(),
            "--- /work/notes.txt\n+++ /work/notes.txt\n@@ -1,3 +1,3 @@\n alpha\n-beta\n+BETA\n gamma\n"
        );
        // A new file has no patch, and other results have none either.
        assert!(
            claude_patch(&json!({"type": "create", "filePath": "/w/a", "structuredPatch": []}))
                .is_none()
        );
        assert!(claude_patch(&json!({"type": "text", "file": {}})).is_none());
    }

    #[test]
    fn codex_changes_become_one_unified_diff() {
        let changes = [
            json!({"path": "/w/new.txt", "kind": {"type": "add"}, "diff": "one\ntwo\n"}),
            json!({"path": "/w/old.txt", "kind": {"type": "delete"}, "diff": "gone\n"}),
            json!({"path": "/w/a.rs", "kind": {"type": "update", "move_path": null},
                   "diff": "@@ -1 +1 @@\n-x\n+y"}),
        ];
        assert_eq!(
            codex_changes(&changes).unwrap(),
            "--- /dev/null\n+++ /w/new.txt\n@@ -0,0 +1,2 @@\n+one\n+two\n\
             --- /w/old.txt\n+++ /dev/null\n@@ -1,1 +0,0 @@\n-gone\n\
             --- /w/a.rs\n+++ /w/a.rs\n@@ -1 +1 @@\n-x\n+y\n"
        );
        assert!(codex_changes(&[]).is_none());
        assert!(
            codex_changes(&[json!({"path": "/w/a", "kind": {"type": "update"}, "diff": ""})])
                .is_none()
        );
    }

    #[test]
    fn a_long_diff_is_cut_at_a_line_end() {
        let content = "x".repeat(100) + "\n";
        let long = codex_changes(&[json!({
            "path": "/w/big", "kind": {"type": "add"}, "diff": content.repeat(1_000)
        })])
        .unwrap();
        assert!(long.len() < DIFF_LIMIT_CHARS + 100);
        assert!(long.ends_with("… the rest of the diff is not shown\n"));
        assert!(long.lines().rev().nth(1).unwrap().starts_with('+'));
    }
}
