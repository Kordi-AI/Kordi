//! Kordi's own tools as an MCP server for one local runtime turn.
//!
//! The server listens on loopback only, answers only requests that carry the
//! turn's random bearer token, and lives exactly as long as the turn. It is
//! polled inside the turn's own task, so tool calls run with the turn's
//! borrowed state through the same path, policy and hooks as OMP calls.

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;

use anyhow::{Context, Result};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::{Method, Request, Response, StatusCode, header};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::events::KORDI_MCP_SERVER;

const MAX_REQUEST_BYTES: usize = 32 * 1024 * 1024;
const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

#[derive(Debug, PartialEq)]
pub(crate) struct ToolOutput {
    /// MCP content blocks.
    pub content: Vec<Value>,
    pub is_error: bool,
}

#[async_trait::async_trait]
pub(crate) trait ToolHost: Sync {
    /// MCP tool descriptors: `name`, `description` and `inputSchema`.
    fn tools(&self) -> Vec<Value>;
    async fn call(&self, name: &str, arguments: Value) -> ToolOutput;
}

pub(crate) struct McpEndpoint {
    listener: TcpListener,
    pub(crate) url: String,
    pub(crate) token: String,
}

impl McpEndpoint {
    pub(crate) async fn bind() -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .context("Could not open Kordi's tool server")?;
        let port = listener.local_addr()?.port();
        Ok(Self {
            listener,
            url: format!("http://127.0.0.1:{port}/mcp"),
            token: random_token(),
        })
    }

    /// Serves until dropped. Poll it next to the turn.
    pub(crate) async fn serve<H: ToolHost>(&self, host: &H) {
        type Connection<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
        let mut connections: FuturesUnordered<Connection<'_>> = FuturesUnordered::new();
        loop {
            tokio::select! {
                accepted = self.listener.accept() => {
                    let Ok((stream, _)) = accepted else {
                        // Such as too many open files: wait before accepting again.
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        continue;
                    };
                    let service = hyper::service::service_fn(move |request| async move {
                        Ok::<_, Infallible>(self.respond(host, request).await)
                    });
                    connections.push(Box::pin(async move {
                        let _ = hyper::server::conn::http1::Builder::new()
                            .serve_connection(TokioIo::new(stream), service)
                            .await;
                    }));
                }
                Some(()) = connections.next(), if !connections.is_empty() => {}
            }
        }
    }

    async fn respond<H: ToolHost>(
        &self,
        host: &H,
        request: Request<Incoming>,
    ) -> Response<Full<Bytes>> {
        if !self.authorized(&request) {
            return status(StatusCode::UNAUTHORIZED);
        }
        if request.uri().path() != "/mcp" {
            return status(StatusCode::NOT_FOUND);
        }
        if request.method() != Method::POST {
            let mut response = status(StatusCode::METHOD_NOT_ALLOWED);
            response
                .headers_mut()
                .insert(header::ALLOW, header::HeaderValue::from_static("POST"));
            return response;
        }
        let body = match Limited::new(request.into_body(), MAX_REQUEST_BYTES)
            .collect()
            .await
        {
            Ok(body) => body.to_bytes(),
            Err(_) => return status(StatusCode::PAYLOAD_TOO_LARGE),
        };
        let Ok(message) = serde_json::from_slice::<Value>(&body) else {
            return json_response(rpc_error(Value::Null, -32700, "Parse error"));
        };
        match handle_message(host, message).await {
            Some(reply) => json_response(reply),
            None => status(StatusCode::ACCEPTED),
        }
    }

    fn authorized(&self, request: &Request<Incoming>) -> bool {
        let bearer = request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        let loopback_host = request
            .headers()
            .get(header::HOST)
            .and_then(|value| value.to_str().ok())
            .is_none_or(|host| {
                let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
                matches!(name, "127.0.0.1" | "localhost" | "[::1]")
            });
        loopback_host && bearer.is_some_and(|token| constant_time_eq(token, &self.token))
    }
}

/// One JSON-RPC message in, its reply out; `None` for a notification.
pub(crate) async fn handle_message<H: ToolHost>(host: &H, message: Value) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let id = id?;
    let result = match method {
        "initialize" => {
            let requested = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let version = PROTOCOL_VERSIONS
                .iter()
                .find(|version| **version == requested)
                .unwrap_or(&PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": {
                    "name": KORDI_MCP_SERVER,
                    "title": "Kordi",
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "instructions": "Kordi's own tools for this chat. Use them as Kordi's instructions describe.",
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": host.tools() }),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(rpc_error(id, -32602, "Missing tool name"));
            };
            if !host
                .tools()
                .iter()
                .any(|tool| tool.get("name").and_then(Value::as_str) == Some(name))
            {
                return Some(rpc_error(id, -32602, &format!("Unknown tool: {name}")));
            }
            let arguments = params
                .get("arguments")
                .cloned()
                .filter(|value| !value.is_null())
                .unwrap_or_else(|| json!({}));
            let output = host.call(name, arguments).await;
            json!({ "content": output.content, "isError": output.is_error })
        }
        _ => return Some(rpc_error(id, -32601, "Method not found")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// Kordi content blocks as MCP content blocks.
pub(crate) fn mcp_content(blocks: &[Value]) -> Vec<Value> {
    blocks
        .iter()
        .filter_map(|block| match block.get("type").and_then(Value::as_str)? {
            "text" => Some(json!({ "type": "text", "text": block.get("text")? })),
            "image" => Some(json!({
                "type": "image",
                "data": block.get("data")?,
                "mimeType": block.get("mime_type").or_else(|| block.get("mimeType"))?,
            })),
            _ => None,
        })
        .collect()
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn json_response(value: Value) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::from(value.to_string())));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    response
}

fn status(code: StatusCode) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::new()));
    *response.status_mut() = code;
    response
}

fn random_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Echo {
        calls: Mutex<Vec<(String, Value)>>,
    }

    #[async_trait::async_trait]
    impl ToolHost for Echo {
        fn tools(&self) -> Vec<Value> {
            vec![json!({
                "name": "reflection",
                "description": "Save a memory",
                "inputSchema": { "type": "object" },
            })]
        }

        async fn call(&self, name: &str, arguments: Value) -> ToolOutput {
            self.calls
                .lock()
                .unwrap()
                .push((name.to_string(), arguments.clone()));
            ToolOutput {
                content: vec![json!({ "type": "text", "text": format!("saved {arguments}") })],
                is_error: false,
            }
        }
    }

    async fn post(
        endpoint: &McpEndpoint,
        token: Option<&str>,
        body: Value,
    ) -> (u16, Option<Value>) {
        let client = reqwest::Client::new();
        let mut request = client.post(&endpoint.url).json(&body);
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.unwrap();
        let code = response.status().as_u16();
        let text = response.text().await.unwrap();
        (code, serde_json::from_str(&text).ok())
    }

    #[tokio::test]
    async fn serves_kordi_tools_only_to_the_turns_token() {
        let endpoint = McpEndpoint::bind().await.unwrap();
        let host = Echo {
            calls: Mutex::new(Vec::new()),
        };
        let token = endpoint.token.clone();
        let exchange = async {
            let (code, _) = post(
                &endpoint,
                None,
                json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
            )
            .await;
            assert_eq!(code, 401);
            let (code, _) = post(
                &endpoint,
                Some("wrong"),
                json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
            )
            .await;
            assert_eq!(code, 401);

            let (code, reply) = post(
                &endpoint,
                Some(&token),
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
            )
            .await;
            assert_eq!(code, 200);
            let reply = reply.unwrap();
            assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
            assert_eq!(reply["result"]["serverInfo"]["name"], "kordi");

            let (code, reply) = post(
                &endpoint,
                Some(&token),
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            )
            .await;
            assert_eq!((code, reply), (202, None));

            let (_, reply) = post(
                &endpoint,
                Some(&token),
                json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            )
            .await;
            assert_eq!(reply.unwrap()["result"]["tools"][0]["name"], "reflection");

            let (_, reply) = post(
                &endpoint,
                Some(&token),
                json!({"jsonrpc":"2.0","id":"c","method":"tools/call","params":{"name":"reflection","arguments":{"note":"x"}}}),
            )
            .await;
            let reply = reply.unwrap();
            assert_eq!(reply["id"], "c");
            assert_eq!(reply["result"]["isError"], false);
            assert_eq!(
                reply["result"]["content"][0]["text"],
                r#"saved {"note":"x"}"#
            );

            let (_, reply) = post(
                &endpoint,
                Some(&token),
                json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"bash","arguments":{}}}),
            )
            .await;
            assert_eq!(reply.unwrap()["error"]["code"], -32602);
        };
        tokio::select! {
            _ = endpoint.serve(&host) => unreachable!("the server runs until dropped"),
            _ = exchange => {}
        }
        assert_eq!(
            host.calls.lock().unwrap().as_slice(),
            &[("reflection".to_string(), json!({"note": "x"}))]
        );
    }

    #[test]
    fn kordi_image_blocks_use_mcp_field_names() {
        assert_eq!(
            mcp_content(&[
                json!({"type": "text", "text": "a"}),
                json!({"type": "image", "data": "AA==", "mime_type": "image/png"}),
                json!({"type": "other"}),
            ]),
            vec![
                json!({"type": "text", "text": "a"}),
                json!({"type": "image", "data": "AA==", "mimeType": "image/png"}),
            ]
        );
    }
}
