//! A JSON-RPC peer over the Codex app server's stdio.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

use super::super::launch::RuntimeProcess;

const LABEL: &str = "Codex";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value>>>>>;

/// A message from the app server that is not a reply to Kordi.
pub(super) enum Inbound {
    Notification(String, Value),
    Request(Value, String, Value),
}

/// A JSON-RPC peer over the app server's stdio.
pub(super) struct Rpc {
    pub(super) outgoing: mpsc::UnboundedSender<Value>,
    pending: Pending,
    next_id: u64,
}

impl Rpc {
    pub(super) fn start(
        process: &mut RuntimeProcess,
    ) -> Result<(Self, mpsc::UnboundedReceiver<Inbound>)> {
        let mut stdin = process
            .child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("no stdin"))?;
        let stdout = process
            .child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("no stdout"))?;
        let (outgoing, mut outgoing_rx) = mpsc::unbounded_channel::<Value>();
        tokio::spawn(async move {
            while let Some(message) = outgoing_rx.recv().await {
                let mut line = message.to_string();
                line.push('\n');
                if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                    break;
                }
            }
        });
        let pending = Pending::default();
        let (inbound_tx, inbound) = mpsc::unbounded_channel();
        let routes = pending.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(message) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let method = message
                    .get("method")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let params = message.get("params").cloned().unwrap_or(Value::Null);
                match (method, message.get("id").cloned()) {
                    (Some(method), Some(id)) => {
                        let _ = inbound_tx.send(Inbound::Request(id, method, params));
                    }
                    (Some(method), None) => {
                        let _ = inbound_tx.send(Inbound::Notification(method, params));
                    }
                    (None, Some(id)) => {
                        let Some(reply) =
                            id.as_u64().and_then(|id| routes.lock().ok()?.remove(&id))
                        else {
                            continue;
                        };
                        let result = match message.get("error") {
                            Some(error) => Err(anyhow!(
                                "{}",
                                error
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("request failed")
                            )),
                            None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
                        };
                        let _ = reply.send(result);
                    }
                    (None, None) => {}
                }
            }
            // Fail every waiting request once the server's output ends.
            if let Ok(mut routes) = routes.lock() {
                routes.clear();
            }
        });
        Ok((
            Self {
                outgoing,
                pending,
                next_id: 1,
            },
            inbound,
        ))
    }

    pub(super) fn send_request(
        &mut self,
        method: &str,
        params: Value,
    ) -> oneshot::Receiver<Result<Value>> {
        let id = self.next_id;
        self.next_id += 1;
        let (reply, answer) = oneshot::channel();
        if let Ok(mut pending) = self.pending.lock() {
            pending.insert(id, reply);
        }
        let _ = self
            .outgoing
            .send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        answer
    }

    pub(super) async fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let answer = self.send_request(method, params);
        match tokio::time::timeout(REQUEST_TIMEOUT, answer).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => bail!("{LABEL} stopped while answering {method}"),
            Err(_) => bail!("{LABEL} did not answer {method}"),
        }
    }

    pub(super) fn notify(&self, method: &str, params: Value) {
        let _ = self
            .outgoing
            .send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    pub(super) fn respond(&self, id: Value, result: Value) {
        let _ = self
            .outgoing
            .send(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }

    pub(super) fn refuse(&self, id: Value, message: &str) {
        let _ = self.outgoing.send(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": message },
        }));
    }
}
