use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolState {
    Available,
    Disabled,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub engine: String,
    pub input_schema: Value,
    pub state: ToolState,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ToolRegistry {
    tools: BTreeMap<String, ToolDefinition>,
}

impl ToolRegistry {
    pub fn new(disabled: &[String]) -> Self {
        let candidates = [
            (
                "system_info",
                "Read operating system and host information.",
                "system",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "system_resource_usage",
                "Read CPU, memory and load metrics.",
                "system",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "system_list_services",
                "List visible user and system services.",
                "system",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "system_service_action",
                "Start, stop or restart a systemd service.",
                "system",
                json!({"type":"object","properties":{"service":{"type":"string"},"action":{"type":"string","enum":["start","stop","restart"]},"scope":{"type":"string","enum":["user","system"]}},"required":["service","action"],"additionalProperties":false}),
            ),
            (
                "files_list",
                "List entries in a local directory.",
                "filesystem",
                json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false}),
            ),
            (
                "files_read",
                "Read a UTF-8 text file up to 1 MiB.",
                "filesystem",
                json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false}),
            ),
            (
                "files_write",
                "Create or replace a UTF-8 text file up to 1 MiB.",
                "filesystem",
                json!({"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}},"required":["path","content"],"additionalProperties":false}),
            ),
            (
                "files_search",
                "Search file and directory names under a root path.",
                "filesystem",
                json!({"type":"object","properties":{"path":{"type":"string"},"query":{"type":"string"}},"required":["path","query"],"additionalProperties":false}),
            ),
            (
                "files_delete",
                "Delete a file or symbolic link, not a directory.",
                "filesystem",
                json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false}),
            ),
            (
                "process_list",
                "List visible Linux processes.",
                "process",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "process_get_info",
                "Inspect a process by PID.",
                "process",
                json!({"type":"object","properties":{"pid":{"type":"integer","minimum":1}},"required":["pid"],"additionalProperties":false}),
            ),
            (
                "process_kill",
                "Request graceful SIGTERM for a process.",
                "process",
                json!({"type":"object","properties":{"pid":{"type":"integer","minimum":2}},"required":["pid"],"additionalProperties":false}),
            ),
            (
                "terminal_execute_command",
                "Execute one command without a shell and return bounded output.",
                "terminal",
                json!({"type":"object","properties":{"command":{"type":"string"},"args":{"type":"array","items":{"type":"string"}},"cwd":{"type":"string"},"timeout_ms":{"type":"integer","minimum":100,"maximum":120000}},"required":["command"],"additionalProperties":false}),
            ),
            (
                "terminal_start",
                "Start an interactive local command session.",
                "terminal",
                json!({"type":"object","properties":{"command":{"type":"string"},"args":{"type":"array","items":{"type":"string"}},"cwd":{"type":"string"}},"required":["command"],"additionalProperties":false}),
            ),
            (
                "terminal_read",
                "Read and drain buffered output from a terminal session.",
                "terminal",
                json!({"type":"object","properties":{"session_id":{"type":"string"}},"required":["session_id"],"additionalProperties":false}),
            ),
            (
                "terminal_send_input",
                "Send text to a running terminal session.",
                "terminal",
                json!({"type":"object","properties":{"session_id":{"type":"string"},"input":{"type":"string"}},"required":["session_id","input"],"additionalProperties":false}),
            ),
            (
                "terminal_stop",
                "Request graceful termination of a terminal session.",
                "terminal",
                json!({"type":"object","properties":{"session_id":{"type":"string"}},"required":["session_id"],"additionalProperties":false}),
            ),
            (
                "terminal_list",
                "List managed terminal sessions.",
                "terminal",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "terminal_close",
                "Close and remove a managed terminal session.",
                "terminal",
                json!({"type":"object","properties":{"session_id":{"type":"string"}},"required":["session_id"],"additionalProperties":false}),
            ),
        ];

        let tools = candidates
            .into_iter()
            .map(|(name, description, engine, input_schema)| {
                let is_disabled = disabled.iter().any(|item| item == name);
                let definition = ToolDefinition {
                    name: name.into(),
                    description: description.into(),
                    engine: engine.into(),
                    input_schema,
                    state: if is_disabled {
                        ToolState::Disabled
                    } else {
                        ToolState::Available
                    },
                    reason: None,
                };
                (name.into(), definition)
            })
            .collect();

        Self { tools }
    }

    pub fn list(&self) -> Vec<ToolDefinition> {
        self.tools.values().cloned().collect()
    }

    pub fn get(&self, name: &str) -> Option<ToolDefinition> {
        self.tools.get(name).cloned()
    }

    pub fn set_enabled(&mut self, name: &str, enabled: bool) -> Result<(), String> {
        let tool = self
            .tools
            .get_mut(name)
            .ok_or_else(|| format!("unknown tool: {name}"))?;
        tool.state = if enabled {
            ToolState::Available
        } else {
            ToolState::Disabled
        };
        tool.reason = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_tools_are_not_available() {
        let registry = ToolRegistry::new(&["system_info".into()]);
        assert_eq!(
            registry.get("system_info").unwrap().state,
            ToolState::Disabled
        );
        assert_eq!(
            registry.get("files_list").unwrap().state,
            ToolState::Available
        );
    }

    #[test]
    fn unknown_tool_cannot_be_enabled() {
        let mut registry = ToolRegistry::new(&[]);
        assert!(registry.set_enabled("missing", true).is_err());
    }
}
