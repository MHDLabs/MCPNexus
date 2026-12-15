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
                "Read current CPU and memory usage.",
                "system",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "files_list",
                "List entries in a local directory.",
                "filesystem",
                json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false}),
            ),
            (
                "files_read",
                "Read a UTF-8 text file.",
                "filesystem",
                json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false}),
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
                        ToolState::Unavailable
                    },
                    reason: if is_disabled {
                        None
                    } else {
                        Some("The owning engine is not implemented in this milestone.".into())
                    },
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
        if enabled {
            tool.state = ToolState::Unavailable;
            tool.reason = Some("The owning engine is not implemented in this milestone.".into());
        } else {
            tool.state = ToolState::Disabled;
            tool.reason = None;
        }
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
            ToolState::Unavailable
        );
    }
    #[test]
    fn unknown_tool_cannot_be_enabled() {
        let mut registry = ToolRegistry::new(&[]);
        assert!(registry.set_enabled("missing", true).is_err());
    }
}
