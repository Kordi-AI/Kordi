//! Finds installed agent CLIs: first on the PATH, including the login shell's
//! PATH that an app opened from the Dock never inherits, then in the folders
//! version managers and installers use.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use super::catalog::{RUNTIMES, RuntimeProtocol, RuntimeSpec};

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredRuntime {
    pub id: String,
    pub label: String,
    pub protocol: RuntimeProtocol,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    /// `None` when the CLI has no way to tell.
    pub signed_in: Option<bool>,
    /// The command comes from `agent_runtime_commands`.
    pub custom_command: bool,
}

/// Every runtime in the catalog, with the executable found for it, if any.
/// Versions are probed concurrently and bounded so a hung CLI cannot stall the list.
pub async fn discover() -> Vec<DiscoveredRuntime> {
    // The first lookup runs the login shell, so it stays off the async threads.
    let Ok(search) = tokio::task::spawn_blocking(SearchPath::current).await else {
        return Vec::new();
    };
    let commands = kordi_core::settings::Settings::load_global().agent_runtime_commands;
    let home = home_dir();
    let probes = RUNTIMES.iter().map(|spec| {
        let custom = commands.get(spec.id).map(String::as_str);
        let path = locate(spec, &search, custom, home.as_deref());
        let custom_command = custom.is_some_and(|command| !command.trim().is_empty());
        async move {
            let (version, signed_in) = match path.clone() {
                Some(path) => {
                    let version = probe_version(&path).await;
                    let signed_in =
                        tokio::task::spawn_blocking(move || super::sign_in::signed_in(spec, &path))
                            .await
                            .ok()
                            .flatten();
                    (version, signed_in)
                }
                None => (None, None),
            };
            DiscoveredRuntime {
                id: spec.id.to_string(),
                label: spec.label.to_string(),
                protocol: spec.protocol,
                path,
                version,
                signed_in,
                custom_command,
            }
        }
    });
    futures::future::join_all(probes).await
}

/// The executable for `spec`: the command set for it in
/// `agent_runtime_commands`, else the first match on the search path. `None`
/// when it is not installed.
pub fn find_runtime(spec: &RuntimeSpec) -> Option<PathBuf> {
    let commands = kordi_core::settings::Settings::load_global().agent_runtime_commands;
    locate(
        spec,
        &SearchPath::current(),
        commands.get(spec.id).map(String::as_str),
        home_dir().as_deref(),
    )
}

/// A set command is used as given: an absolute or `~/` path must be an
/// executable, a bare name is searched like the default command, and a
/// relative path is refused because it would depend on the chat's folder.
pub(crate) fn locate(
    spec: &RuntimeSpec,
    search: &SearchPath,
    custom: Option<&str>,
    home: Option<&Path>,
) -> Option<PathBuf> {
    let Some(custom) = custom.map(str::trim).filter(|command| !command.is_empty()) else {
        return search.find(spec.command);
    };
    let expanded = match (custom.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(custom),
    };
    if expanded.is_absolute() {
        return is_executable(&expanded).then_some(expanded);
    }
    if custom.contains(['/', '\\']) {
        return None;
    }
    search.find(custom)
}

/// The PATH a launched runtime gets: its own folder first, so an
/// `#!/usr/bin/env node` script finds the Node it was installed with.
pub fn child_path_env(executable: &Path) -> Option<std::ffi::OsString> {
    let search = SearchPath::current();
    let mut dirs = Vec::new();
    if let Some(parent) = executable.parent() {
        dirs.push(parent.to_path_buf());
    }
    for dir in search.path_dirs.iter().chain(&search.install_dirs) {
        if !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    std::env::join_paths(dirs).ok()
}

async fn probe_version(path: &Path) -> Option<String> {
    let mut command = tokio::process::Command::new(path);
    command
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    if let Some(path_env) = child_path_env(path) {
        command.env("PATH", path_env);
    }
    let output = tokio::time::timeout(Duration::from_secs(5), command.output())
        .await
        .ok()?
        .ok()?;
    version_number(&String::from_utf8_lossy(&output.stdout))
}

/// The first version number in a `--version` line, such as `0.177.4` in
/// `codex-cli 0.177.4`.
fn version_number(output: &str) -> Option<String> {
    output
        .split(|c: char| c.is_whitespace() || c == '/' || c == '(' || c == ')' || c == ',')
        .map(|token| token.trim_start_matches('v'))
        .find(|token| {
            token.starts_with(|c: char| c.is_ascii_digit())
                && token.contains('.')
                && token
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        })
        .map(|token| token.chars().take(40).collect())
}

pub(crate) struct SearchPath {
    pub(crate) path_dirs: Vec<PathBuf>,
    pub(crate) install_dirs: Vec<PathBuf>,
}

impl SearchPath {
    fn current() -> Self {
        let home = home_dir();
        let mut path_dirs = std::env::var_os("PATH")
            .map(|value| std::env::split_paths(&value).collect::<Vec<_>>())
            .unwrap_or_default();
        for dir in login_shell_path() {
            if !path_dirs.contains(dir) {
                path_dirs.push(dir.clone());
            }
        }
        Self {
            path_dirs,
            install_dirs: home
                .map(|home| install_dirs(&home, std::env::consts::OS))
                .unwrap_or_default(),
        }
    }

    pub(crate) fn find(&self, command: &str) -> Option<PathBuf> {
        let names = executable_names(command, std::env::consts::OS);
        self.path_dirs
            .iter()
            .chain(&self.install_dirs)
            .filter(|dir| dir.is_absolute())
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .find(|candidate| is_executable(candidate))
    }
}

fn executable_names(command: &str, os: &str) -> Vec<String> {
    if os == "windows" {
        ["exe", "cmd", "bat"]
            .iter()
            .map(|extension| format!("{command}.{extension}"))
            .collect()
    } else {
        vec![command.to_string()]
    }
}

/// Folders agent CLIs install into that a GUI launch's PATH often lacks.
/// Version-manager folders come before system ones.
pub(crate) fn install_dirs(home: &Path, os: &str) -> Vec<PathBuf> {
    let mut dirs = nvm_bin_dirs(home);
    dirs.extend([
        home.join(".volta/bin"),
        home.join(".asdf/shims"),
        home.join(".local/share/mise/shims"),
        home.join(".local/bin"),
    ]);
    match os {
        "macos" => dirs.push(home.join("Library/pnpm")),
        "windows" => dirs.extend([
            home.join("AppData/Roaming/npm"),
            home.join("AppData/Local/pnpm"),
            home.join("AppData/Local/Programs/OpenAI/Codex/bin"),
        ]),
        _ => dirs.push(home.join(".local/share/pnpm")),
    }
    dirs.extend([home.join(".yarn/bin"), home.join(".bun/bin")]);
    if os != "windows" {
        if os == "macos" {
            dirs.push(PathBuf::from("/opt/homebrew/bin"));
        }
        dirs.push(PathBuf::from("/usr/local/bin"));
        if os == "linux" {
            dirs.extend([
                PathBuf::from("/snap/bin"),
                PathBuf::from("/home/linuxbrew/.linuxbrew/bin"),
            ]);
        }
        dirs.extend([
            PathBuf::from("/nix/var/nix/profiles/default/bin"),
            home.join(".nix-profile/bin"),
            home.join(".opencode/bin"),
        ]);
    }
    dirs
}

/// nvm's installed Node versions, newest first.
fn nvm_bin_dirs(home: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(home.join(".nvm/versions/node")) else {
        return Vec::new();
    };
    let mut versions = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    versions.sort_by_key(|path| std::cmp::Reverse(node_version_key(path)));
    versions.into_iter().map(|path| path.join("bin")).collect()
}

fn node_version_key(path: &Path) -> Vec<u64> {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .trim_start_matches('v')
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

/// The login shell's PATH, read once. A Dock-launched app starts with the
/// bare system PATH, so CLIs installed through the shell profile are missing.
fn login_shell_path() -> &'static [PathBuf] {
    static PATH: OnceLock<Vec<PathBuf>> = OnceLock::new();
    PATH.get_or_init(read_login_shell_path)
}

#[cfg(unix)]
fn read_login_shell_path() -> Vec<PathBuf> {
    if std::env::var_os("KORDI_SKIP_LOGIN_SHELL_PATH").is_some() {
        return Vec::new();
    }
    let Some(shell) = std::env::var_os("SHELL").filter(|shell| !shell.is_empty()) else {
        return Vec::new();
    };
    const MARKER: &str = "__KORDI_PATH__";
    let mut child = match std::process::Command::new(shell)
        .args(["-ilc", &format!("printf '{MARKER}%s{MARKER}' \"$PATH\"")])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return Vec::new(),
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
        }
    }
    let mut stdout = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        use std::io::Read;
        let _ = pipe.read_to_string(&mut stdout);
    }
    parse_marked_path(&stdout, MARKER)
}

#[cfg(not(unix))]
fn read_login_shell_path() -> Vec<PathBuf> {
    Vec::new()
}

fn parse_marked_path(output: &str, marker: &str) -> Vec<PathBuf> {
    let Some((_, rest)) = output.split_once(marker) else {
        return Vec::new();
    };
    let Some((value, _)) = rest.split_once(marker) else {
        return Vec::new();
    };
    std::env::split_paths(value)
        .filter(|path| path.is_absolute())
        .collect()
}

#[cfg(test)]
mod tests;
