use crate::{
    ToolRegistry, ToolState,
    engines::{self, TerminalManager},
};
use serde_json::{Value, json};

pub const MODERN_PROTOCOL_VERSION: &str = "2026-07-28";
pub const LEGACY_PROTOCOL_VERSION: &str = "2025-11-25";

pub async fn handle(
    message: Value,
    registry: &ToolRegistry,
    terminals: &TerminalManager,
    firefox: &crate::firefox::FirefoxManager,
) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(Value::as_str);
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return id.map(|id| rpc_error(id, -32600, "jsonrpc must be 2.0"));
    }
    let Some(method) = method else {
        return id.map(|id| rpc_error(id, -32600, "invalid JSON-RPC request"));
    };

    let Some(id) = id else {
        // Notifications do not receive JSON-RPC responses.
        return None;
    };

    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    let modern_version = params
        .pointer("/_meta/io.modelcontextprotocol~1protocolVersion")
        .and_then(Value::as_str);
    if let Some(version) = modern_version
        && version != MODERN_PROTOCOL_VERSION
    {
        return Some(rpc_error(
            id,
            -32602,
            format!("unsupported modern protocol version: {version}"),
        ));
    }
    let modern = modern_version == Some(MODERN_PROTOCOL_VERSION);
    let result = match method {
        "ping" => Ok(json!({})),
        "server/discover" if modern => discover(),
        "server/discover" => Err((
            -32602,
            "server/discover requires modern protocol metadata".into(),
        )),
        "initialize" => initialize(&params),
        "tools/list" => Ok(tools_list(registry, modern)),
        "tools/call" => call_tool(&params, registry, terminals, firefox).await,
        _ => return Some(rpc_error(id, -32601, format!("method not found: {method}"))),
    };

    Some(match result {
        Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Err((code, message)) => rpc_error(id, code, message),
    })
}

fn discover() -> Result<Value, (i64, String)> {
    Ok(json!({
        "protocolVersions":[MODERN_PROTOCOL_VERSION, LEGACY_PROTOCOL_VERSION],
        "capabilities":{"tools":{"listChanged":false}},
        "serverInfo":{"name":"MCPNexus","version":crate::VERSION},
    }))
}

fn initialize(params: &Value) -> Result<Value, (i64, String)> {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "initialize requires protocolVersion".to_owned()))?;
    if requested != LEGACY_PROTOCOL_VERSION {
        return Err((
            -32602,
            format!("unsupported legacy protocol version: {requested}"),
        ));
    }
    let selected = LEGACY_PROTOCOL_VERSION;
    Ok(json!({
        "protocolVersion":selected,
        "capabilities":{"tools":{"listChanged":false}},
        "serverInfo":{"name":"MCPNexus","version":crate::VERSION},
        "instructions":"MCPNexus executes tools on the local computer. Tool availability reflects detected local capabilities."
    }))
}

fn tools_list(registry: &ToolRegistry, modern: bool) -> Value {
    let tools: Vec<Value> = registry
        .list()
        .into_iter()
        .filter(|tool| tool.state == ToolState::Available)
        .map(|tool| {
            json!({
                "name":tool.name,
                "description":tool.description,
                "inputSchema":tool.input_schema,
            })
        })
        .collect();
    if modern {
        json!({"tools":tools,"ttlMs":5_000,"cacheScope":"private"})
    } else {
        json!({"tools":tools})
    }
}

async fn call_tool(
    params: &Value,
    registry: &ToolRegistry,
    terminals: &TerminalManager,
    firefox: &crate::firefox::FirefoxManager,
) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "tools/call requires params.name".to_owned()))?;
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let definition = registry
        .get(name)
        .ok_or_else(|| (-32602, format!("unknown tool: {name}")))?;
    if definition.state != ToolState::Available {
        return Ok(tool_error(format!("tool is not available: {name}")));
    }

    match engines::execute(name, arguments, terminals, firefox).await {
        Ok(result) => {
            if let Some(data) = result.get("data_base64").and_then(Value::as_str) {
                let mime = result
                    .get("mime_type")
                    .and_then(Value::as_str)
                    .unwrap_or("image/png");
                Ok(json!({
                    "content":[{"type":"image","data":data,"mimeType":mime}],
                    "structuredContent":{"mime_type":mime,"size_bytes":result["size_bytes"]},
                    "isError":false
                }))
            } else {
                let text = serde_json::to_string(&result).unwrap_or_else(|_| "{}".into());
                Ok(json!({
                    "content":[{"type":"text","text":text}],
                    "structuredContent":result,
                    "isError":false
                }))
            }
        }
        Err(error) => Ok(tool_error(error)),
    }
}

fn tool_error(message: String) -> Value {
    json!({"content":[{"type":"text","text":message}],"isError":true})
}

fn rpc_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc":"2.0",
        "id":id,
        "error":{"code":code,"message":message.into()}
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn modern_discovery_advertises_supported_revisions() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(json!({
            "jsonrpc":"2.0","id":1,"method":"server/discover",
            "params":{"_meta":{"io.modelcontextprotocol/protocolVersion":MODERN_PROTOCOL_VERSION}}
        }), &registry, &terminals, &firefox).await.unwrap();
        assert_eq!(
            response["result"]["protocolVersions"][0],
            MODERN_PROTOCOL_VERSION
        );
    }

    #[tokio::test]
    async fn legacy_initialize_returns_handshake_capabilities() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(
            json!({
                "jsonrpc":"2.0","id":"init","method":"initialize",
                "params":{"protocolVersion":LEGACY_PROTOCOL_VERSION}
            }),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(
            response["result"]["protocolVersion"],
            LEGACY_PROTOCOL_VERSION
        );
        assert!(response["result"]["capabilities"]["tools"].is_object());
    }

    #[tokio::test]
    async fn notifications_do_not_receive_responses() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            &registry,
            &terminals,
            &firefox,
        )
        .await;
        assert!(response.is_none());
    }

    #[tokio::test]
    async fn tools_list_hides_unavailable_capabilities() {
        let mut registry = ToolRegistry::new(&[]);
        registry.mark_unavailable("desktop_click", "ydotool socket is missing");
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(
            json!({"jsonrpc":"2.0","id":9,"method":"tools/list"}),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        let tools = response["result"]["tools"].as_array().unwrap();
        assert!(!tools.iter().any(|tool| tool["name"] == "desktop_click"));
    }

    #[tokio::test]
    async fn tools_call_executes_through_the_shared_registry() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(
            json!({
                "jsonrpc":"2.0",
                "id":7,
                "method":"tools/call",
                "params":{"name":"system_info","arguments":{}}
            }),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(response["id"], 7);
        assert_eq!(response["result"]["isError"], false);
        assert!(response["result"]["structuredContent"]["os"].is_string());
    }
}
