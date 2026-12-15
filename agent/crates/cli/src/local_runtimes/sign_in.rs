//! Whether an installed agent CLI is signed in, asked the way its own
//! commands report it. Nothing here reads a credential.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::catalog::RuntimeSpec;
use super::discovery::child_path_env;

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// A sign-in is remembered longer than its absence, so signing in shows soon.
const SIGNED_IN_TTL: Duration = Duration::from_secs(600);
const SIGNED_OUT_TTL: Duration = Duration::from_secs(30);

type Cache = HashMap<&'static str, (Instant, Option<bool>)>;

/// `Some(true)` signed in, `Some(false)` signed out, `None` when the CLI has
/// no way to tell. Runs the CLI's status command, so call it off async threads.
pub(crate) fn signed_in(spec: &RuntimeSpec, executable: &Path) -> Option<bool> {
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    if let Ok(cache) = CACHE.lock()
        && let Some((at, state)) = cache.as_ref().and_then(|cache| cache.get(spec.id))
    {
        let ttl = if *state == Some(false) {
            SIGNED_OUT_TTL
        } else {
            SIGNED_IN_TTL
        };
        if at.elapsed() < ttl {
            return *state;
        }
    }
    let state = probe(spec, executable);
    if let Ok(mut cache) = CACHE.lock() {
        cache
            .get_or_insert_with(HashMap::new)
            .insert(spec.id, (Instant::now(), state));
    }
    state
}

fn probe(spec: &RuntimeSpec, executable: &Path) -> Option<bool> {
    match spec.id {
        "claude" => {
            let output = run(executable, &["auth", "status", "--json"])?;
            let status = serde_json::from_slice::<serde_json::Value>(&output.stdout).ok()?;
            status.get("loggedIn").and_then(serde_json::Value::as_bool)
        }
        "codex" => {
            // It reports on stderr, and exits non-zero when signed out.
            let output = run(executable, &["login", "status"])?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
            .to_ascii_lowercase();
            Some(output.status.success() && !text.contains("not logged in"))
        }
        "gemini" => Some(gemini_signed_in()),
        _ => None,
    }
}

/// Gemini CLI keeps a Google sign-in or a chosen auth type under `~/.gemini`,
/// or reads an API key from the environment.
fn gemini_signed_in() -> bool {
    let key = [
        "GEMINI_API_KEY",
        "GOOGLE_API_KEY",
        "GOOGLE_GENAI_USE_VERTEXAI",
    ]
    .iter()
    .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()));
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return key;
    };
    let folder = home.join(".gemini");
    let chosen_auth = std::fs::read_to_string(folder.join("settings.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|settings| {
            settings.pointer("/security/auth/selectedType").is_some()
                || settings.get("selectedAuthType").is_some()
        });
    key || chosen_auth || folder.join("oauth_creds.json").is_file()
}

fn run(executable: &Path, args: &[&str]) -> Option<std::process::Output> {
    let mut command = std::process::Command::new(executable);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(path) = child_path_env(executable) {
        command.env("PATH", path);
    }
    let mut child = command.spawn().ok()?;
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().ok(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}
