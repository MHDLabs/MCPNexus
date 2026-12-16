use crate::{AppConfig, ToolRegistry, engines::TerminalManager, mcp};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, RwLock, Semaphore, mpsc};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{
        Message, client::IntoClientRequest, http::HeaderValue, http::header::AUTHORIZATION,
    },
};
use tracing::{info, warn};

pub async fn run_relay_loop(
    config: AppConfig,
    registry: Arc<Mutex<ToolRegistry>>,
    terminals: TerminalManager,
    firefox: crate::firefox::FirefoxManager,
    state: Arc<RwLock<String>>,
    paused: Arc<AtomicBool>,
) {
    let Some(token) = config
        .cloudflare
        .relay_token
        .clone()
        .filter(|value| !value.is_empty())
    else {
        *state.write().await = "not_configured".into();
        return;
    };
    let Some(endpoint) = config
        .cloudflare
        .endpoint
        .clone()
        .filter(|value| !value.is_empty())
    else {
        *state.write().await = "not_configured".into();
        return;
    };
    let url = match websocket_url(&endpoint) {
        Ok(url) => url,
        Err(error) => {
            *state.write().await = "invalid_endpoint".into();
            warn!(event = "relay_invalid_endpoint", error = %error);
            return;
        }
    };
    let context = RelayContext {
        registry,
        terminals,
        firefox,
        state: state.clone(),
        paused,
        request_timeout: Duration::from_secs(config.request_timeout_seconds.clamp(1, 55)),
    };
    let mut backoff = 1u64;

    loop {
        *state.write().await = "connecting".into();
        match connect_and_serve(&url, &token, context.clone()).await {
            Ok(()) => warn!(event = "relay_disconnected"),
            Err(error) => warn!(event = "relay_connection_error", error = %error),
        }
        *state.write().await = "offline".into();
        tokio::time::sleep(Duration::from_secs(backoff)).await;
        backoff = (backoff * 2).min(30);
    }
}

fn is_mcp_tool_call(payload: &Value) -> bool {
    payload.get("method").and_then(Value::as_str) == Some("tools/call")
}

fn paused_error_response(id: &Value) -> Value {
    if id.is_null() {
        Value::Null
    } else {
        json!({
            "jsonrpc":"2.0",
            "id":id,
            "error":{"code":-32004,"message":"Local MCPNexus service is paused"}
        })
    }
}

fn websocket_url(endpoint: &str) -> Result<String, String> {
    let base = endpoint.trim_end_matches('/');
    let rest = base
        .strip_prefix("https://")
        .ok_or_else(|| "Cloudflare relay endpoint must use HTTPS".to_owned())?;
    if rest.is_empty()
        || rest.starts_with('/')
        || rest.contains('?')
        || rest.contains('#')
        || rest.contains(' ')
    {
        return Err("Cloudflare relay endpoint is not a valid HTTPS base URL".into());
    }
    let converted = format!("wss://{rest}");
    Ok(if converted.ends_with("/connect") {
        converted
    } else {
        format!("{converted}/connect")
    })
}

#[derive(Clone)]
struct RelayContext {
    registry: Arc<Mutex<ToolRegistry>>,
    terminals: TerminalManager,
    firefox: crate::firefox::FirefoxManager,
    state: Arc<RwLock<String>>,
    paused: Arc<AtomicBool>,
    request_timeout: Duration,
}

async fn connect_and_serve(url: &str, token: &str, context: RelayContext) -> Result<(), String> {
    let mut request = url
        .into_client_request()
        .map_err(|error| error.to_string())?;
    let authorization =
        HeaderValue::from_str(&format!("Bearer {token}")).map_err(|error| error.to_string())?;
    request.headers_mut().insert(AUTHORIZATION, authorization);
    let (socket, _) = tokio::time::timeout(Duration::from_secs(15), connect_async(request))
        .await
        .map_err(|_| "relay WebSocket connection timed out after 15 seconds".to_owned())?
        .map_err(|error| error.to_string())?;
    *context.state.write().await = "online".into();
    info!(event = "relay_connected", endpoint = %url);

    let (mut sink, mut stream) = socket.split();
    let (sender, mut receiver) = mpsc::channel::<Message>(128);
    let concurrency = Arc::new(Semaphore::new(32));
    let (writer_done_tx, mut writer_done_rx) = tokio::sync::oneshot::channel();
    let writer = tokio::spawn(async move {
        while let Some(message) = receiver.recv().await {
            if sink.send(message).await.is_err() {
                break;
            }
        }
        let _ = writer_done_tx.send(());
    });
    let hello = json!({"type":"hello","version":crate::VERSION});
    sender
        .send(Message::Text(hello.to_string().into()))
        .await
        .map_err(|error| error.to_string())?;

    let mut disconnect_reason = "relay WebSocket stream ended".to_owned();
    loop {
        tokio::select! {
            _ = &mut writer_done_rx => {
                disconnect_reason = "relay WebSocket writer stopped".into();
                break;
            }
            message = stream.next() => {
                let Some(message) = message else { break; };
                match message {
                    Ok(Message::Text(text)) => {
                        let frame: Value = match serde_json::from_str(text.as_str()) {
                            Ok(value) => value,
                            Err(error) => {
                                warn!(event = "relay_invalid_frame", error = %error);
                                continue;
                            }
                        };
                        if frame["type"] != "request" {
                            continue;
                        }
                        let Some(request_id) = frame["request_id"].as_str().map(str::to_owned) else {
                            continue;
                        };
                        let payload = frame.get("payload").cloned().unwrap_or(Value::Null);
                        let registry = context.registry.clone();
                        let terminals = context.terminals.clone();
                        let firefox = context.firefox.clone();
                        let sender = sender.clone();
                        let paused = context.paused.clone();
                        let request_timeout = context.request_timeout;
                        let permit = concurrency.clone().try_acquire_owned();
                        let Ok(permit) = permit else {
                            let id = payload.get("id").cloned().unwrap_or(Value::Null);
                            let response = if id.is_null() {
                                Value::Null
                            } else {
                                json!({
                                    "jsonrpc":"2.0",
                                    "id":id,
                                    "error":{"code":-32003,"message":"Local MCPNexus is at its concurrent request limit"}
                                })
                            };
                            let frame =
                        json!({"type":"response","request_id":request_id,"payload":response});
                            let _ = sender.send(Message::Text(frame.to_string().into())).await;
                            continue;
                        };
                        tokio::spawn(async move {
                            let _permit = permit;
                            let snapshot = registry.lock().await.clone();
                            let rpc_id = payload.get("id").cloned().unwrap_or(Value::Null);
                            let response = if paused.load(Ordering::Relaxed) && is_mcp_tool_call(&payload) {
                                paused_error_response(&rpc_id)
                            } else {
                                match tokio::time::timeout(
                                    request_timeout,
                                    mcp::handle(payload, &snapshot, &terminals, &firefox),
                                )
                                .await
                                {
                                    Ok(response) => response.unwrap_or(Value::Null),
                                    Err(_) if rpc_id.is_null() => Value::Null,
                                    Err(_) => json!({
                                        "jsonrpc":"2.0",
                                        "id":rpc_id,
                                        "error":{"code":-32002,"message":"Local tool request timed out"}
                                    }),
                                }
                            };
                            let response_frame = json!({
                                "type":"response",
                                "request_id":request_id,
                                "payload":response,
                            });
                            if let Err(error) = sender
                                .send(Message::Text(response_frame.to_string().into()))
                                .await
                            {
                                warn!(event = "relay_response_send_failed", error = %error);
                            }
                        });
                    }
                    Ok(Message::Ping(payload)) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            disconnect_reason = "relay WebSocket writer channel closed".into();
                            break;
                        }
                    }
                    Ok(Message::Close(_)) => break,
                    Ok(_) => {}
                    Err(error) => {
                        disconnect_reason = error.to_string();
                        break;
                    }
                }
            }
        }
    }

    drop(sender);
    let _ = writer.await;
    Err(disconnect_reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_insecure_or_malformed_worker_urls() {
        assert!(websocket_url("http://example.workers.dev").is_err());
        assert!(websocket_url("https://").is_err());
        assert!(websocket_url("https://example.workers.dev?token=x").is_err());
    }

    #[test]
    fn pause_only_blocks_remote_tool_invocations() {
        assert!(is_mcp_tool_call(&json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{}
        })));
        assert!(!is_mcp_tool_call(&json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/list",
            "params":{}
        })));
        assert!(!is_mcp_tool_call(&json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"initialize",
            "params":{}
        })));
    }

    #[test]
    fn paused_service_rejects_requests_with_a_correlated_error() {
        let response = paused_error_response(&json!("request-7"));
        assert_eq!(response["id"], "request-7");
        assert_eq!(response["error"]["code"], -32004);
    }

    #[test]
    fn paused_service_does_not_reply_to_notifications() {
        assert!(paused_error_response(&Value::Null).is_null());
    }

    #[test]
    fn converts_worker_http_url_to_websocket_connect_url() {
        assert_eq!(
            websocket_url("https://example.workers.dev").unwrap(),
            "wss://example.workers.dev/connect"
        );
        assert_eq!(
            websocket_url("https://example.workers.dev/connect").unwrap(),
            "wss://example.workers.dev/connect"
        );
    }
}
