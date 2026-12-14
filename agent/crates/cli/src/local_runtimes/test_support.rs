//! A turn configuration for tests that run a local runtime turn.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use kordi_core::error::KordiResult;
use kordi_provider::{CompletionRequest, Provider, RequestOptions, StreamEvent};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::extensions::ExtensionCommandRegistry;
use crate::tool_registry::ToolRegistry;
use crate::turn_runner::TurnConfig;

/// Local runtimes never call Kordi's provider.
struct Unused;

#[async_trait]
impl Provider for Unused {
    fn name(&self) -> &str {
        "unused"
    }

    async fn complete(
        &self,
        _request: CompletionRequest,
        _options: RequestOptions,
    ) -> KordiResult<Vec<StreamEvent>> {
        unreachable!("a local runtime turn called Kordi's provider")
    }

    async fn stream(
        &self,
        _request: CompletionRequest,
        _options: RequestOptions,
        _tx: mpsc::UnboundedSender<StreamEvent>,
    ) -> KordiResult<()> {
        unreachable!("a local runtime turn called Kordi's provider")
    }
}

/// An owner turn with full access in `folder`.
pub(super) fn turn_config(
    conn: Arc<tokio::sync::Mutex<rusqlite::Connection>>,
    session_id: &str,
    folder: &Path,
    runtime: &str,
    cancel: CancellationToken,
) -> TurnConfig {
    TurnConfig {
        conn,
        session_id: session_id.to_string(),
        system_prompt: "You are Kordi's agent in a test.".into(),
        model: kordi_provider::registry::Model {
            id: "default".into(),
            name: "default".into(),
            provider: runtime.into(),
            api: kordi_provider::registry::ApiType::OpenaiCompletions,
            context_window: 200_000,
            max_tokens: 8_192,
            reasoning: false,
            input: vec![kordi_provider::registry::ModelInput::Text],
            base_url: None,
            cost: Default::default(),
        },
        provider: Arc::new(Unused),
        auth: None,
        api_key: String::new(),
        base_url: String::new(),
        headers: Default::default(),
        compaction_settings: Default::default(),
        tool_registry: ToolRegistry::default(),
        tool_ctx: kordi_tools::ToolContext {
            cwd: folder.to_path_buf(),
            artifacts_dir: folder.to_path_buf(),
            model: None,
            execution_policy: kordi_tools::ExecutionPolicy::Yolo,
            invocation_id: None,
            on_output: None,
            web_search: None,
            reach_out: None,
            plan_card: None,
            reflection: None,
            session_observation: None,
            task_operator: None,
            schedule_task: None,
            mac_local: None,
            execution_mode: kordi_tools::ToolExecutionMode::Interactive,
            connector_tools: None,
            request_approval: None,
        },
        thinking: None,
        retry_enabled: false,
        retry_max_retries: 0,
        retry_base_delay_ms: 1,
        retry_max_delay_ms: 1,
        cancel,
        extensions: ExtensionCommandRegistry::default(),
        request_metrics_tracker: Default::default(),
        request_metrics_log_path: None,
    }
}
