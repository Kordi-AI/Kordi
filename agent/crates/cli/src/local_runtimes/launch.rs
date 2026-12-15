//! What every driver is given, and how a runtime's process is started.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tokio::io::AsyncReadExt;
use tokio::process::{Child, ChildStderr, Command};
use tokio_util::sync::CancellationToken;

use super::catalog::RuntimeSpec;
use super::discovery::child_path_env;
use super::history::replay_block;

/// The environment variable a runtime reads Kordi's MCP token from, where
/// its configuration can name one, so the token never appears in arguments.
pub(crate) const MCP_TOKEN_ENV: &str = "KORDI_MCP_TOKEN";
const STDERR_TAIL_BYTES: usize = 4 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    /// The owner's full access (Kordi's YOLO mode): requests are approved.
    Full,
    /// Writes stay in the project; anything more asks the owner.
    Project,
    /// Someone else's request, or a read-only agent: the runtime's own tools
    /// are off and only Kordi's tools, with their own checks, are offered.
    KordiToolsOnly,
}

pub(crate) struct LaunchRequest {
    pub spec: &'static RuntimeSpec,
    pub executable: PathBuf,
    pub cwd: PathBuf,
    pub model: Option<String>,
    /// Kordi's system prompt for this turn.
    pub instructions: String,
    /// A resumed session last got other instructions.
    pub instructions_changed: bool,
    pub prompt: String,
    pub images: Vec<(String, String)>,
    pub resume: Option<String>,
    /// Messages a resumed session has not seen.
    pub unseen: Option<String>,
    /// The earlier conversation, for a fresh session.
    pub full: Option<String>,
    pub mcp_url: String,
    pub mcp_token: String,
    pub access: Access,
    pub cancel: CancellationToken,
}

impl LaunchRequest {
    /// A request for a short process that only asks the runtime about
    /// itself, such as its models. It starts no turn.
    #[allow(dead_code, reason = "the desktop app lists a runtime's models")]
    pub(crate) fn probe(spec: &'static RuntimeSpec, executable: PathBuf) -> Self {
        Self {
            spec,
            executable,
            cwd: std::env::temp_dir(),
            model: None,
            instructions: String::new(),
            instructions_changed: false,
            prompt: String::new(),
            images: Vec::new(),
            resume: None,
            unseen: None,
            full: None,
            mcp_url: String::new(),
            mcp_token: String::new(),
            access: Access::Project,
            cancel: CancellationToken::new(),
        }
    }

    /// The prompt text for a resumed or a fresh session. `inline_instructions`
    /// is for a runtime that has no other place for a system prompt.
    pub(crate) fn prompt_text(&self, resumed: bool, inline_instructions: bool) -> String {
        let mut parts = Vec::new();
        if inline_instructions
            && (!resumed || self.instructions_changed)
            && !self.instructions.trim().is_empty()
        {
            parts.push(format!(
                "<kordi-instructions>\n{}\n</kordi-instructions>",
                self.instructions.trim()
            ));
        }
        let replay = if resumed { &self.unseen } else { &self.full };
        if let Some(replay) = replay {
            parts.push(replay_block(replay));
        }
        parts.push(self.prompt.clone());
        parts.join("\n\n")
    }
}

/// The runtime's process, killed when dropped. On Unix it leads its own
/// process group, and the whole group is killed with it, so commands a turn
/// started cannot outlive the turn.
pub(crate) struct RuntimeProcess {
    pub child: Child,
    stderr_tail: Arc<Mutex<Vec<u8>>>,
    group: Option<u32>,
}

impl RuntimeProcess {
    pub(crate) fn spawn(
        request: &LaunchRequest,
        extra_args: &[String],
        extra_env: &[(&str, &str)],
    ) -> anyhow::Result<Self> {
        let mut command = Command::new(&request.executable);
        command
            .args(request.spec.args)
            .args(extra_args)
            .current_dir(&request.cwd)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        for (key, value) in request.spec.env.iter().chain(extra_env) {
            command.env(key, value);
        }
        if let Some(path) = child_path_env(&request.executable) {
            command.env("PATH", path);
        }
        // Nested agent CLIs would otherwise read the parent's session markers.
        command.env_remove("CLAUDECODE");
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command
            .spawn()
            .map_err(|error| anyhow::anyhow!("Could not start {}: {error}", request.spec.label))?;
        let stderr_tail = Arc::new(Mutex::new(Vec::new()));
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(keep_tail(stderr, stderr_tail.clone()));
        }
        let group = child.id().filter(|_| cfg!(unix));
        Ok(Self {
            child,
            stderr_tail,
            group,
        })
    }

    /// The last lines the runtime wrote to stderr, for an error message.
    pub(crate) fn stderr_tail(&self) -> String {
        let bytes = self
            .stderr_tail
            .lock()
            .map(|tail| tail.clone())
            .unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        text.lines()
            .rev()
            .filter(|line| !line.trim().is_empty())
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The process's failure as one message, with what it last printed.
    pub(crate) fn failure(&self, label: &str, reason: &str) -> String {
        let tail = self.stderr_tail();
        if tail.is_empty() {
            format!("{label} {reason}")
        } else {
            format!("{label} {reason}: {tail}")
        }
    }

    pub(crate) async fn stop(mut self) {
        self.kill_group();
        let _ = self.child.start_kill();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(3), self.child.wait()).await;
    }

    /// After a finished turn: its input is closed, so it may exit on its own
    /// and save its session before it is stopped.
    pub(crate) async fn finish(mut self) {
        let exited =
            tokio::time::timeout(std::time::Duration::from_secs(3), self.child.wait()).await;
        if exited.is_err() {
            self.stop().await;
        }
    }

    fn kill_group(&self) {
        #[cfg(unix)]
        if let Some(group) = self.group.and_then(|group| i32::try_from(group).ok()) {
            // SAFETY: killpg only sends a signal; the group is the one this process leads.
            unsafe {
                libc::killpg(group, libc::SIGKILL);
            }
        }
    }
}

impl Drop for RuntimeProcess {
    fn drop(&mut self) {
        self.kill_group();
    }
}

async fn keep_tail(mut stderr: ChildStderr, tail: Arc<Mutex<Vec<u8>>>) {
    let mut buffer = [0u8; 2048];
    while let Ok(read) = stderr.read(&mut buffer).await {
        if read == 0 {
            break;
        }
        if let Ok(mut tail) = tail.lock() {
            tail.extend_from_slice(&buffer[..read]);
            let excess = tail.len().saturating_sub(STDERR_TAIL_BYTES);
            tail.drain(..excess);
        }
    }
}

/// A private folder for one turn's files, removed when dropped.
pub(crate) struct PrivateDir(pub PathBuf);

impl PrivateDir {
    pub(crate) fn create() -> anyhow::Result<Self> {
        let path = std::env::temp_dir().join(format!("kordi-runtime-{}", uuid::Uuid::new_v4()));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path)?;
        Ok(Self(path))
    }

    pub(crate) fn write_private(&self, name: &str, contents: &str) -> anyhow::Result<PathBuf> {
        let path = self.0.join(name);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        options.open(&path)?.write_all(contents.as_bytes())?;
        Ok(path)
    }
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_runtimes::catalog::spec;

    fn request() -> LaunchRequest {
        LaunchRequest {
            spec: spec("omp").unwrap(),
            executable: PathBuf::from("/bin/omp"),
            cwd: PathBuf::from("/work"),
            model: None,
            instructions: "Be Kordi.".into(),
            instructions_changed: false,
            prompt: "Fix the bug".into(),
            images: Vec::new(),
            resume: Some("s1".into()),
            unseen: Some("Assistant: other reply".into()),
            full: Some("User: first".into()),
            mcp_url: String::new(),
            mcp_token: String::new(),
            access: Access::Full,
            cancel: CancellationToken::new(),
        }
    }

    #[test]
    fn a_fresh_session_gets_instructions_and_the_whole_conversation_a_resumed_one_only_what_is_new()
    {
        let request = request();
        let fresh = request.prompt_text(false, true);
        assert!(fresh.starts_with("<kordi-instructions>\nBe Kordi.\n</kordi-instructions>"));
        assert!(fresh.contains("User: first"));
        assert!(fresh.ends_with("Fix the bug"));

        let resumed = request.prompt_text(true, true);
        assert!(!resumed.contains("kordi-instructions"));
        assert!(resumed.contains("Assistant: other reply"));
        assert!(!resumed.contains("User: first"));

        assert!(
            !request
                .prompt_text(false, false)
                .contains("kordi-instructions")
        );

        // A resumed session that last got other instructions gets them again.
        let mut changed = request;
        changed.instructions_changed = true;
        assert!(
            changed
                .prompt_text(true, true)
                .starts_with("<kordi-instructions>\nBe Kordi.")
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stopping_a_runtime_also_ends_the_commands_it_started() {
        use tokio::io::AsyncBufReadExt;
        let mut request = request();
        request.spec = spec("claude").unwrap();
        request.executable = PathBuf::from("/bin/sh");
        request.cwd = std::env::temp_dir();
        let script = ["-c".to_string(), "sleep 30 & echo $!; wait".to_string()];
        let mut process = RuntimeProcess::spawn(&request, &script, &[]).unwrap();
        let stdout = process.child.stdout.take().unwrap();
        let mut lines = tokio::io::BufReader::new(stdout).lines();
        let started: i32 = lines
            .next_line()
            .await
            .unwrap()
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let running = |pid: i32| unsafe { libc::kill(pid, 0) } == 0;
        assert!(running(started));
        process.stop().await;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while running(started) && std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(
            !running(started),
            "the background command outlived the stop"
        );
    }
}
