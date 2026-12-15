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
    let Some(method) = method.filter(|method| !method.is_empty()) else {
        return id.map(|id| rpc_error(id, -32600, "invalid JSON-RPC request"));
    };

    let Some(id) = id else {
        // Notifications do not receive JSON-RPC responses.
        return None;
    };

    if !id.is_string() && id.as_i64().is_none() && id.as_u64().is_none() {
        return Some(rpc_error(
            Value::Null,
            -32600,
            "JSON-RPC id must be a string or integer",
        ));
    }

    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    if !params.is_object() {
        return Some(rpc_error(id, -32602, "MCP params must be an object"));
    }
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
    if modern
        && !params
            .pointer("/_meta/io.modelcontextprotocol~1clientCapabilities")
            .is_some_and(Value::is_object)
    {
        return Some(rpc_error(
            id,
            -32602,
            "modern MCP requests require object clientCapabilities metadata",
        ));
    }
    if modern
        && let Some(client_info) = params.pointer("/_meta/io.modelcontextprotocol~1clientInfo")
        && (!client_info["name"].is_string() || !client_info["version"].is_string())
    {
        return Some(rpc_error(
            id,
            -32602,
            "modern clientInfo requires string name and version",
        ));
    }
    let result = match method {
        "ping" => Ok(finalize_modern_result(json!({}), modern)),
        "server/discover" if modern => discover(),
        "server/discover" => Err((
            -32602,
            "server/discover requires modern protocol metadata".into(),
        )),
        "initialize" if modern => Err((
            -32601,
            "initialize is not part of the stateless 2026-07-28 protocol".into(),
        )),
        "initialize" => initialize(&params),
        "tools/list" => Ok(tools_list(registry, modern)),
        "tools/call" => call_tool(&params, registry, terminals, firefox, modern).await,
        _ => return Some(rpc_error(id, -32601, format!("method not found: {method}"))),
    };

    Some(match result {
        Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Err((code, message)) => rpc_error(id, code, message),
    })
}

fn server_info_meta() -> Value {
    json!({
        "io.modelcontextprotocol/serverInfo":{
            "name":"MCPNexus",
            "version":crate::VERSION
        }
    })
}

fn finalize_modern_result(mut result: Value, modern: bool) -> Value {
    if modern {
        result["resultType"] = json!("complete");
        result["_meta"] = server_info_meta();
    }
    result
}

fn discover() -> Result<Value, (i64, String)> {
    Ok(json!({
        "resultType":"complete",
        "supportedVersions":[MODERN_PROTOCOL_VERSION, LEGACY_PROTOCOL_VERSION],
        "capabilities":{"tools":{"listChanged":false}},
        "ttlMs":5_000,
        "cacheScope":"private",
        "_meta":server_info_meta(),
    }))
}

fn initialize(params: &Value) -> Result<Value, (i64, String)> {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "initialize requires protocolVersion".to_owned()))?;
    if !params.get("capabilities").is_some_and(Value::is_object) {
        return Err((
            -32602,
            "initialize requires object client capabilities".into(),
        ));
    }
    let client_info = params
        .get("clientInfo")
        .and_then(Value::as_object)
        .ok_or_else(|| (-32602, "initialize requires clientInfo".to_owned()))?;
    if !client_info.get("name").is_some_and(Value::is_string)
        || !client_info.get("version").is_some_and(Value::is_string)
    {
        return Err((
            -32602,
            "initialize clientInfo requires string name and version".into(),
        ));
    }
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
        finalize_modern_result(
            json!({"tools":tools,"ttlMs":5_000,"cacheScope":"private"}),
            true,
        )
    } else {
        json!({"tools":tools})
    }
}

async fn call_tool(
    params: &Value,
    registry: &ToolRegistry,
    terminals: &TerminalManager,
    firefox: &crate::firefox::FirefoxManager,
    modern: bool,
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
        return Err((-32002, format!("tool is not available: {name}")));
    }
    validate_tool_arguments(&definition.input_schema, &arguments)
        .map_err(|error| (-32602, error))?;

    match engines::execute(name, arguments, terminals, firefox).await {
        Ok(result) => {
            if let Some(data) = result.get("data_base64").and_then(Value::as_str) {
                let mime = result
                    .get("mime_type")
                    .and_then(Value::as_str)
                    .unwrap_or("image/png");
                Ok(finalize_modern_result(
                    json!({
                        "content":[{"type":"image","data":data,"mimeType":mime}],
                        "structuredContent":{"mime_type":mime,"size_bytes":result["size_bytes"]},
                        "isError":false
                    }),
                    modern,
                ))
            } else {
                let text = serde_json::to_string(&result).unwrap_or_else(|_| "{}".into());
                Ok(finalize_modern_result(
                    json!({
                        "content":[{"type":"text","text":text}],
                        "structuredContent":result,
                        "isError":false
                    }),
                    modern,
                ))
            }
        }
        Err(error) => Ok(finalize_modern_result(tool_error(error), modern)),
    }
}

fn validate_tool_arguments(schema: &Value, arguments: &Value) -> Result<(), String> {
    validate_schema_value(schema, arguments, "$")
}

fn validate_schema_value(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    let expected = schema.get("type").and_then(Value::as_str).unwrap_or("any");
    let type_matches = match expected {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "any" => true,
        other => return Err(format!("unsupported schema type {other} at {path}")),
    };
    if !type_matches {
        return Err(format!("invalid arguments at {path}: expected {expected}"));
    }

    if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
        && !allowed.iter().any(|candidate| candidate == value)
    {
        return Err(format!(
            "invalid arguments at {path}: value is not one of the allowed options"
        ));
    }

    if let Some(object) = value.as_object() {
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for field in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(field) {
                    return Err(format!(
                        "invalid arguments at {path}: missing required property {field}"
                    ));
                }
            }
        }
        let properties = schema.get("properties").and_then(Value::as_object);
        if schema.get("additionalProperties") == Some(&Value::Bool(false))
            && let Some(key) = object.keys().find(|key| {
                !properties.is_some_and(|properties| properties.contains_key(key.as_str()))
            })
        {
            return Err(format!(
                "invalid arguments at {path}: unknown property {key}"
            ));
        }
        if let Some(properties) = properties {
            for (key, child_schema) in properties {
                if let Some(child) = object.get(key) {
                    validate_schema_value(child_schema, child, &format!("{path}.{key}"))?;
                }
            }
        }
    }

    if let Some(array) = value.as_array()
        && let Some(item_schema) = schema.get("items")
    {
        for (index, item) in array.iter().enumerate() {
            validate_schema_value(item_schema, item, &format!("{path}[{index}]"))?;
        }
    }

    if let Some(text) = value.as_str() {
        if let Some(maximum) = schema.get("maxLength").and_then(Value::as_u64)
            && text.chars().count() as u64 > maximum
        {
            return Err(format!(
                "invalid arguments at {path}: string exceeds {maximum} characters"
            ));
        }
        if schema.get("format").and_then(Value::as_str) == Some("uri")
            && !(text.starts_with("https://") || text.starts_with("http://"))
        {
            return Err(format!(
                "invalid arguments at {path}: expected an HTTP or HTTPS URI"
            ));
        }
    }

    if let Some(number) = value.as_f64() {
        if let Some(minimum) = schema.get("minimum").and_then(Value::as_f64)
            && number < minimum
        {
            return Err(format!(
                "invalid arguments at {path}: number is below {minimum}"
            ));
        }
        if let Some(maximum) = schema.get("maximum").and_then(Value::as_f64)
            && number > maximum
        {
            return Err(format!(
                "invalid arguments at {path}: number exceeds {maximum}"
            ));
        }
    }
    Ok(())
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

    #[test]
    fn schema_validation_rejects_missing_wrong_and_unknown_arguments() {
        let schema = json!({
            "type":"object",
            "properties":{
                "tab_id":{"type":"integer","minimum":1},
                "url":{"type":"string","format":"uri"}
            },
            "required":["tab_id","url"],
            "additionalProperties":false
        });
        let valid = json!({"tab_id":1,"url":"https://example.com"});
        assert!(validate_tool_arguments(&schema, &valid).is_ok());

        let missing = json!({"url":"https://example.com"});
        assert!(
            validate_tool_arguments(&schema, &missing)
                .unwrap_err()
                .contains("missing required")
        );

        let too_small = json!({"tab_id":0,"url":"https://example.com"});
        assert!(
            validate_tool_arguments(&schema, &too_small)
                .unwrap_err()
                .contains("below")
        );

        let invalid_uri = json!({"tab_id":1,"url":"file:///etc/passwd"});
        assert!(
            validate_tool_arguments(&schema, &invalid_uri)
                .unwrap_err()
                .contains("HTTP or HTTPS")
        );

        let unknown = json!({"tab_id":1,"url":"https://example.com","extra":true});
        assert!(
            validate_tool_arguments(&schema, &unknown)
                .unwrap_err()
                .contains("unknown property")
        );
    }

    #[test]
    fn schema_validation_checks_nested_array_items_and_enums() {
        let schema = json!({
            "type":"object",
            "properties":{"modifiers":{"type":"array","items":{"type":"string","enum":["ctrl","alt","shift","logo"]}}},
            "additionalProperties":false
        });
        assert!(validate_tool_arguments(&schema, &json!({"modifiers":["ctrl","shift"]})).is_ok());
        assert!(validate_tool_arguments(&schema, &json!({"modifiers":["super"]})).is_err());
    }

    #[tokio::test]
    async fn modern_discovery_advertises_supported_revisions() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(
            json!({
                "jsonrpc":"2.0","id":1,"method":"server/discover",
                "params":{"_meta":{
                    "io.modelcontextprotocol/protocolVersion":MODERN_PROTOCOL_VERSION,
                    "io.modelcontextprotocol/clientCapabilities":{}
                }}
            }),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(
            response["result"]["supportedVersions"][0],
            MODERN_PROTOCOL_VERSION
        );
        assert_eq!(response["result"]["resultType"], "complete");
        assert_eq!(response["result"]["cacheScope"], "private");
        assert!(
            response["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"].is_string()
        );
    }

    #[tokio::test]
    async fn modern_tool_results_include_required_protocol_metadata() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let meta = json!({
            "io.modelcontextprotocol/protocolVersion":MODERN_PROTOCOL_VERSION,
            "io.modelcontextprotocol/clientCapabilities":{}
        });
        let list = handle(
            json!({
                "jsonrpc":"2.0","id":2,"method":"tools/list",
                "params":{"_meta":meta.clone()}
            }),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(list["result"]["resultType"], "complete");
        assert_eq!(list["result"]["cacheScope"], "private");
        assert!(list["result"]["tools"].is_array());

        let call = handle(
            json!({
                "jsonrpc":"2.0","id":3,"method":"tools/call",
                "params":{
                    "name":"system_info",
                    "arguments":{},
                    "_meta":meta
                }
            }),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(call["result"]["resultType"], "complete");
        assert_eq!(call["result"]["isError"], false);
    }

    #[tokio::test]
    async fn modern_requests_require_client_capabilities_metadata() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(
            json!({
                "jsonrpc":"2.0","id":4,"method":"tools/list",
                "params":{"_meta":{
                    "io.modelcontextprotocol/protocolVersion":MODERN_PROTOCOL_VERSION
                }}
            }),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(response["error"]["code"], -32602);
    }

    #[tokio::test]
    async fn legacy_initialize_returns_handshake_capabilities() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let response = handle(
            json!({
                "jsonrpc":"2.0","id":"init","method":"initialize",
                "params":{
                    "protocolVersion":LEGACY_PROTOCOL_VERSION,
                    "capabilities":{},
                    "clientInfo":{"name":"MCPNexus test client","version":"1.0.0"}
                }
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
    async fn legacy_initialize_rejects_missing_client_metadata() {
        let response = initialize(&json!({"protocolVersion":LEGACY_PROTOCOL_VERSION}));
        assert!(response.unwrap_err().1.contains("client capabilities"));
    }

    #[tokio::test]
    async fn rejects_invalid_request_ids_and_non_object_params() {
        let registry = ToolRegistry::new(&[]);
        let terminals = TerminalManager::default();
        let firefox = crate::firefox::FirefoxManager::default();
        let invalid_id = handle(
            json!({"jsonrpc":"2.0","id":null,"method":"tools/list"}),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(invalid_id["error"]["code"], -32600);
        let fractional_id = handle(
            json!({"jsonrpc":"2.0","id":1.5,"method":"tools/list"}),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(fractional_id["error"]["code"], -32600);

        let invalid_params = handle(
            json!({"jsonrpc":"2.0","id":5,"method":"tools/list","params":[]}),
            &registry,
            &terminals,
            &firefox,
        )
        .await
        .unwrap();
        assert_eq!(invalid_params["error"]["code"], -32602);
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
