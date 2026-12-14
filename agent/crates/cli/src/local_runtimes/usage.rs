//! Token usage and usage limits the runtimes report about themselves in
//! their own events. The last limits of each runtime are kept on this
//! computer so Settings and the composer can show them between turns.

use std::path::{Path, PathBuf};

use anyhow::Result;
use kordi_core::types::{CacheMetricsSource, Usage};
use serde_json::Value;

const FILE_NAME: &str = "agent-runtime-limits.json";

/// One usage limit window, such as the weekly limit.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitWindow {
    pub label: String,
    pub used_percent: f64,
    /// Unix seconds.
    pub resets_at: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeLimits {
    pub windows: Vec<LimitWindow>,
    pub observed_at_ms: i64,
}

fn store_path() -> PathBuf {
    kordi_core::config::preferred_global_settings_dir().join(FILE_NAME)
}

fn read(path: &Path) -> std::collections::BTreeMap<String, RuntimeLimits> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The limits `runtime` last reported, if it ever did.
pub fn runtime_limits(runtime: &str) -> Option<RuntimeLimits> {
    read(&store_path()).remove(runtime)
}

pub(crate) fn record_limits(runtime: &str, windows: Vec<LimitWindow>) -> Result<()> {
    record_in(
        &store_path(),
        runtime,
        windows,
        chrono::Utc::now().timestamp_millis(),
    )
}

/// A report replaces the windows it names and keeps the others, because a
/// runtime may report one window per event.
fn record_in(path: &Path, runtime: &str, windows: Vec<LimitWindow>, now_ms: i64) -> Result<()> {
    if windows.is_empty() {
        return Ok(());
    }
    let mut all = read(path);
    let entry = all.entry(runtime.to_string()).or_default();
    entry
        .windows
        .retain(|kept| windows.iter().all(|window| window.label != kept.label));
    entry.windows.extend(windows);
    entry.observed_at_ms = now_ms;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("json.{}", uuid::Uuid::new_v4()));
    std::fs::write(&temporary, serde_json::to_vec_pretty(&all)?)?;
    std::fs::rename(&temporary, path)?;
    Ok(())
}

fn number(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn usage(input: u64, output: u64, cache_read: u64, cache_write: u64) -> Usage {
    Usage {
        input,
        output,
        cache_read,
        cache_write,
        total_tokens: input + output + cache_read + cache_write,
        cache_metrics_source: Some(CacheMetricsSource::Official),
        ..Usage::default()
    }
}

/// A Claude message's `usage`, whose input tokens exclude the cached ones.
pub(crate) fn claude_usage(value: &Value) -> Option<Usage> {
    value.as_object()?;
    Some(usage(
        number(value, "input_tokens"),
        number(value, "output_tokens"),
        number(value, "cache_read_input_tokens"),
        number(value, "cache_creation_input_tokens"),
    ))
}

/// A Codex token breakdown, whose input tokens include the cached ones.
pub(crate) fn codex_usage(value: &Value) -> Option<Usage> {
    value.as_object()?;
    let cached = number(value, "cachedInputTokens");
    Some(usage(
        number(value, "inputTokens").saturating_sub(cached),
        number(value, "outputTokens"),
        cached,
        number(value, "cacheWriteInputTokens"),
    ))
}

/// Claude's `rate_limit_info`: every window it lists, else the one it names.
pub(crate) fn claude_limits(info: &Value) -> Vec<LimitWindow> {
    let window = |name: &str, value: &Value| {
        let utilization = value.get("utilization")?.as_f64()?;
        Some(LimitWindow {
            label: window_label(name, None),
            used_percent: (utilization * 100.0).clamp(0.0, 100.0),
            resets_at: value.get("resetsAt").and_then(Value::as_i64),
        })
    };
    if let Some(windows) = info.get("unifiedWindows").and_then(Value::as_object) {
        let listed = windows
            .iter()
            .filter_map(|(name, value)| window(name, value))
            .collect::<Vec<_>>();
        if !listed.is_empty() {
            return listed;
        }
    }
    let name = info
        .get("rateLimitType")
        .and_then(Value::as_str)
        .unwrap_or("usage");
    window(name, info).into_iter().collect()
}

/// Codex's rate-limit snapshot: its primary and secondary windows.
pub(crate) fn codex_limits(snapshot: &Value) -> Vec<LimitWindow> {
    ["primary", "secondary"]
        .iter()
        .filter_map(|key| {
            let window = snapshot.get(key)?;
            Some(LimitWindow {
                label: window_label(
                    key,
                    window.get("windowDurationMins").and_then(Value::as_u64),
                ),
                used_percent: window.get("usedPercent")?.as_f64()?.clamp(0.0, 100.0),
                resets_at: window.get("resetsAt").and_then(Value::as_i64),
            })
        })
        .collect()
}

fn window_label(name: &str, minutes: Option<u64>) -> String {
    match (name, minutes) {
        ("five_hour", _) | (_, Some(300)) => "5-hour".into(),
        ("seven_day", _) | (_, Some(10_080)) => "Weekly".into(),
        (_, Some(minutes)) if minutes % 1_440 == 0 => format!("{}-day", minutes / 1_440),
        (_, Some(minutes)) if minutes % 60 == 0 => format!("{}-hour", minutes / 60),
        (_, Some(minutes)) => format!("{minutes}-minute"),
        (name, None) => {
            let words = name.replace('_', " ");
            let mut chars = words.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn usage_is_split_the_same_way_for_both_runtimes() {
        let claude = claude_usage(&json!({
            "input_tokens": 2, "cache_creation_input_tokens": 100,
            "cache_read_input_tokens": 300, "output_tokens": 4
        }))
        .unwrap();
        assert_eq!(
            (
                claude.input,
                claude.output,
                claude.cache_read,
                claude.cache_write,
                claude.total_tokens
            ),
            (2, 4, 300, 100, 406)
        );
        let codex = codex_usage(&json!({
            "inputTokens": 1000, "cachedInputTokens": 800, "outputTokens": 50,
            "reasoningOutputTokens": 20, "totalTokens": 1050
        }))
        .unwrap();
        assert_eq!(
            (
                codex.input,
                codex.output,
                codex.cache_read,
                codex.cache_write,
                codex.total_tokens
            ),
            (200, 50, 800, 0, 1050)
        );
        assert!(claude_usage(&json!(null)).is_none());
    }

    #[test]
    fn limit_windows_are_read_from_each_runtimes_report() {
        let claude = claude_limits(&json!({
            "rateLimitType": "seven_day", "utilization": 0.83, "resetsAt": 1797494400,
            "unifiedWindows": {"seven_day": {"utilization": 0.83, "resetsAt": 1797494400},
                               "five_hour": {"utilization": 0.1}}
        }));
        assert_eq!(claude.len(), 2);
        assert!(claude.iter().any(|window| window.label == "Weekly"
            && (window.used_percent - 83.0).abs() < 1e-9
            && window.resets_at == Some(1797494400)));
        assert!(
            claude
                .iter()
                .any(|window| window.label == "5-hour" && window.resets_at.is_none())
        );
        assert_eq!(
            claude_limits(&json!({"rateLimitType": "overage_hourly", "utilization": 0.5}))[0].label,
            "Overage hourly"
        );
        let codex = codex_limits(&json!({
            "primary": {"usedPercent": 29, "windowDurationMins": 10080, "resetsAt": 1797805489},
            "secondary": {"usedPercent": 4, "windowDurationMins": 300},
        }));
        assert_eq!(
            codex,
            [
                LimitWindow {
                    label: "Weekly".into(),
                    used_percent: 29.0,
                    resets_at: Some(1797805489)
                },
                LimitWindow {
                    label: "5-hour".into(),
                    used_percent: 4.0,
                    resets_at: None
                },
            ]
        );
        assert!(codex_limits(&json!({"primary": null})).is_empty());
    }

    #[test]
    fn a_new_report_replaces_only_the_windows_it_names() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        let window = |label: &str, used: f64| LimitWindow {
            label: label.into(),
            used_percent: used,
            resets_at: None,
        };
        record_in(
            &path,
            "claude",
            vec![window("Weekly", 80.0), window("5-hour", 10.0)],
            1,
        )
        .unwrap();
        record_in(&path, "claude", vec![window("Weekly", 84.0)], 2).unwrap();
        record_in(&path, "codex", vec![], 3).unwrap();
        let stored = read(&path);
        let claude = &stored["claude"];
        assert_eq!(claude.observed_at_ms, 2);
        assert_eq!(claude.windows.len(), 2);
        assert!(claude.windows.contains(&window("Weekly", 84.0)));
        assert!(claude.windows.contains(&window("5-hour", 10.0)));
        assert!(!stored.contains_key("codex"));
    }
}
