use crate::config::SecurityMode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const RESTRICTED_REMOTE_TOOLS: &[&str] = &[
    "system_service_action",
    "files_write",
    "files_delete",
    "process_kill",
    "terminal_execute_command",
    "terminal_start",
    "terminal_send_input",
    "terminal_resize",
    "terminal_stop",
    "terminal_close",
    "desktop_window_focus",
    "desktop_window_resize",
    "desktop_pointer_move",
    "desktop_click",
    "desktop_scroll",
    "desktop_type_text",
    "desktop_hotkey",
    "firefox_tab_activate",
    "firefox_tab_navigate",
    "firefox_tab_close",
    "firefox_element_click",
    "firefox_form_fill",
    "accessibility_action",
    "accessibility_focus",
    "accessibility_set_text",
];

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
    security_mode: SecurityMode,
}

pub fn restricted_remote_tool_names() -> &'static [&'static str] {
    RESTRICTED_REMOTE_TOOLS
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
                "Start a PTY-backed interactive local command session.",
                "terminal",
                json!({"type":"object","properties":{"command":{"type":"string"},"args":{"type":"array","items":{"type":"string"}},"cwd":{"type":"string"},"rows":{"type":"integer","minimum":5,"maximum":200},"cols":{"type":"integer","minimum":10,"maximum":500}},"required":["command"],"additionalProperties":false}),
            ),
            (
                "terminal_resize",
                "Resize a PTY-backed terminal session.",
                "terminal",
                json!({"type":"object","properties":{"session_id":{"type":"string"},"rows":{"type":"integer","minimum":5,"maximum":200},"cols":{"type":"integer","minimum":10,"maximum":500}},"required":["session_id","rows","cols"],"additionalProperties":false}),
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
                json!({"type":"object","properties":{"session_id":{"type":"string"},"input":{"type":"string","maxLength":65536}},"required":["session_id","input"],"additionalProperties":false}),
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
            (
                "desktop_capabilities",
                "Detect the active Sway session and available Wayland helpers.",
                "desktop",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "desktop_screenshot",
                "Capture the current desktop as a PNG image.",
                "desktop",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "desktop_windows_list",
                "List windows exposed by the Sway IPC tree.",
                "desktop",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "desktop_window_info",
                "Inspect a Sway window/container by ID.",
                "desktop",
                json!({"type":"object","properties":{"id":{"type":"integer","minimum":1}},"required":["id"],"additionalProperties":false}),
            ),
            (
                "desktop_window_focus",
                "Focus a Sway window by container ID.",
                "desktop",
                json!({"type":"object","properties":{"id":{"type":"integer","minimum":1}},"required":["id"],"additionalProperties":false}),
            ),
            (
                "desktop_window_resize",
                "Resize a Sway window by container ID.",
                "desktop",
                json!({"type":"object","properties":{"id":{"type":"integer","minimum":1},"width":{"type":"integer","minimum":1,"maximum":16384},"height":{"type":"integer","minimum":1,"maximum":16384}},"required":["id","width","height"],"additionalProperties":false}),
            ),
            (
                "desktop_pointer_move",
                "Move the pointer using the installed ydotool helper.",
                "desktop",
                json!({"type":"object","properties":{"x":{"type":"integer"},"y":{"type":"integer"}},"required":["x","y"],"additionalProperties":false}),
            ),
            (
                "desktop_click",
                "Click the left, right or middle mouse button.",
                "desktop",
                json!({"type":"object","properties":{"button":{"type":"string","enum":["left","right","middle"]},"count":{"type":"integer","minimum":1,"maximum":2}},"additionalProperties":false}),
            ),
            (
                "desktop_scroll",
                "Scroll vertically or horizontally using the detected ydotool wheel support.",
                "desktop",
                json!({"type":"object","properties":{"horizontal":{"type":"integer","minimum":-1000,"maximum":1000},"vertical":{"type":"integer","minimum":-1000,"maximum":1000}},"required":["vertical"],"additionalProperties":false}),
            ),
            (
                "desktop_type_text",
                "Type text through the installed wtype helper.",
                "desktop",
                json!({"type":"object","properties":{"text":{"type":"string","maxLength":16384}},"required":["text"],"additionalProperties":false}),
            ),
            (
                "desktop_hotkey",
                "Send a key with optional ctrl, alt, shift or logo modifiers.",
                "desktop",
                json!({"type":"object","properties":{"key":{"type":"string"},"modifiers":{"type":"array","items":{"type":"string","enum":["ctrl","alt","shift","logo"]}}},"required":["key"],"additionalProperties":false}),
            ),
            (
                "accessibility_status",
                "Report AT-SPI2 session bus availability.",
                "accessibility",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "accessibility_tree",
                "Read a bounded snapshot of the AT-SPI2 accessibility tree.",
                "accessibility",
                json!({"type":"object","properties":{"max_depth":{"type":"integer","minimum":1,"maximum":8},"max_nodes":{"type":"integer","minimum":1,"maximum":500}},"additionalProperties":false}),
            ),
            (
                "accessibility_element_info",
                "Inspect an accessible element by its bus and object-path ID.",
                "accessibility",
                json!({"type":"object","properties":{"element_id":{"type":"string"}},"required":["element_id"],"additionalProperties":false}),
            ),
            (
                "accessibility_action",
                "Invoke a named AT-SPI Action on an accessible element.",
                "accessibility",
                json!({"type":"object","properties":{"element_id":{"type":"string"},"action":{"type":"string"}},"required":["element_id","action"],"additionalProperties":false}),
            ),
            (
                "accessibility_focus",
                "Request keyboard focus for an accessible element.",
                "accessibility",
                json!({"type":"object","properties":{"element_id":{"type":"string"}},"required":["element_id"],"additionalProperties":false}),
            ),
            (
                "accessibility_read_text",
                "Read text from an element exposing the AT-SPI Text interface.",
                "accessibility",
                json!({"type":"object","properties":{"element_id":{"type":"string"}},"required":["element_id"],"additionalProperties":false}),
            ),
            (
                "accessibility_set_text",
                "Replace text in an element exposing AT-SPI EditableText.",
                "accessibility",
                json!({"type":"object","properties":{"element_id":{"type":"string"},"text":{"type":"string","maxLength":50000}},"required":["element_id","text"],"additionalProperties":false}),
            ),
            (
                "firefox_status",
                "Report Firefox Native Messaging host and extension status.",
                "firefox",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "firefox_tabs_list",
                "List tabs in the connected Firefox profile.",
                "firefox",
                json!({"type":"object","properties":{},"additionalProperties":false}),
            ),
            (
                "firefox_tab_activate",
                "Activate a Firefox tab by tab ID.",
                "firefox",
                json!({"type":"object","properties":{"tab_id":{"type":"integer","minimum":1}},"required":["tab_id"],"additionalProperties":false}),
            ),
            (
                "firefox_tab_navigate",
                "Navigate a Firefox tab to an HTTP or HTTPS URL.",
                "firefox",
                json!({"type":"object","properties":{"tab_id":{"type":"integer","minimum":1},"url":{"type":"string","format":"uri"}},"required":["tab_id","url"],"additionalProperties":false}),
            ),
            (
                "firefox_tab_close",
                "Close a Firefox tab by tab ID.",
                "firefox",
                json!({"type":"object","properties":{"tab_id":{"type":"integer","minimum":1}},"required":["tab_id"],"additionalProperties":false}),
            ),
            (
                "firefox_page_read",
                "Read the visible text and metadata of a Firefox tab.",
                "firefox",
                json!({"type":"object","properties":{"tab_id":{"type":"integer","minimum":1}},"required":["tab_id"],"additionalProperties":false}),
            ),
            (
                "firefox_element_click",
                "Click a page element by CSS selector or exact visible text.",
                "firefox",
                json!({"type":"object","properties":{"tab_id":{"type":"integer","minimum":1},"selector":{"type":"string"},"text":{"type":"string"}},"required":["tab_id"],"additionalProperties":false}),
            ),
            (
                "firefox_form_fill",
                "Fill a page input or textarea selected by CSS selector.",
                "firefox",
                json!({"type":"object","properties":{"tab_id":{"type":"integer","minimum":1},"selector":{"type":"string"},"value":{"type":"string"}},"required":["tab_id","selector","value"],"additionalProperties":false}),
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

        let mut registry = Self {
            tools,
            security_mode: SecurityMode::Restricted,
        };
        for name in RESTRICTED_REMOTE_TOOLS {
            registry.mark_unavailable(
                name,
                "remote control is restricted; explicitly run mhd-mcp security trust to allow this action",
            );
        }
        registry
    }

    pub async fn detect(disabled: &[String], security_mode: SecurityMode) -> Self {
        let mut registry = Self::new(&[]);
        registry.security_mode = security_mode;
        if security_mode == SecurityMode::Trusted {
            for name in RESTRICTED_REMOTE_TOOLS {
                registry.mark_available(name);
            }
        }
        let capabilities = crate::sway::capabilities().await.unwrap_or(Value::Null);

        if !capabilities["window_management"].as_bool().unwrap_or(false) {
            for name in [
                "desktop_windows_list",
                "desktop_window_info",
                "desktop_window_focus",
                "desktop_window_resize",
            ] {
                registry.mark_unavailable(name, "Sway IPC is not available in this session");
            }
        }
        if !capabilities["screenshot"].as_bool().unwrap_or(false) {
            registry.mark_unavailable(
                "desktop_screenshot",
                "grim and an active Wayland display are required",
            );
        }
        if !capabilities["pointer_input"].as_bool().unwrap_or(false) {
            for name in ["desktop_pointer_move", "desktop_click"] {
                registry.mark_unavailable(
                    name,
                    "ydotool and its daemon socket are required for pointer input",
                );
            }
        }
        if !capabilities["scroll_input"].as_bool().unwrap_or(false) {
            registry.mark_unavailable(
                "desktop_scroll",
                "the installed ydotool must support mousemove --wheel and its daemon socket must be available",
            );
        }
        if !capabilities["keyboard_input"].as_bool().unwrap_or(false) {
            for name in ["desktop_type_text", "desktop_hotkey"] {
                registry.mark_unavailable(
                    name,
                    "wtype and an active Wayland display are required for keyboard input",
                );
            }
        }
        if !crate::accessibility::status().await["available"]
            .as_bool()
            .unwrap_or(false)
        {
            for name in [
                "accessibility_tree",
                "accessibility_element_info",
                "accessibility_action",
                "accessibility_focus",
                "accessibility_read_text",
                "accessibility_set_text",
            ] {
                registry.mark_unavailable(
                    name,
                    "AT-SPI2 session bus is not available or accessibility is disabled",
                );
            }
        }
        for name in [
            "firefox_tabs_list",
            "firefox_tab_activate",
            "firefox_tab_navigate",
            "firefox_tab_close",
            "firefox_page_read",
            "firefox_element_click",
            "firefox_form_fill",
        ] {
            registry.mark_unavailable(name, "Firefox Native Messaging extension is not connected");
        }
        if security_mode == SecurityMode::Restricted {
            for name in RESTRICTED_REMOTE_TOOLS {
                registry.mark_unavailable(
                    name,
                    "remote control is restricted; explicitly run mhd-mcp security trust to allow this action",
                );
            }
        }
        for name in disabled {
            if let Some(tool) = registry.tools.get_mut(name) {
                tool.state = ToolState::Disabled;
            }
        }
        registry
    }

    pub fn mark_unavailable(&mut self, name: &str, reason: impl Into<String>) {
        if let Some(tool) = self.tools.get_mut(name) {
            tool.reason = Some(reason.into());
            if tool.state != ToolState::Disabled {
                tool.state = ToolState::Unavailable;
            }
        }
    }

    pub fn mark_available(&mut self, name: &str) {
        if self.security_mode == SecurityMode::Restricted && RESTRICTED_REMOTE_TOOLS.contains(&name)
        {
            self.mark_unavailable(
                name,
                "remote control is restricted; explicitly run mhd-mcp security trust to allow this action",
            );
            return;
        }
        if let Some(tool) = self.tools.get_mut(name) {
            tool.reason = None;
            if tool.state != ToolState::Disabled {
                tool.state = ToolState::Available;
            }
        }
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
        if enabled && tool.reason.is_some() {
            return Err(tool
                .reason
                .clone()
                .unwrap_or_else(|| format!("tool is unavailable: {name}")));
        }
        if enabled {
            tool.state = ToolState::Available;
            tool.reason = None;
        } else if tool.state != ToolState::Unavailable {
            tool.state = ToolState::Disabled;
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
            ToolState::Available
        );
    }

    #[test]
    fn registry_defaults_to_restricted_mutation_policy() {
        let registry = ToolRegistry::new(&[]);
        assert_eq!(
            registry.get("files_write").unwrap().state,
            ToolState::Unavailable
        );
        assert_eq!(
            registry.get("files_read").unwrap().state,
            ToolState::Available
        );
    }

    #[test]
    fn restricted_mode_blocks_mutating_tools() {
        let mut registry = ToolRegistry::new(&[]);
        registry.security_mode = SecurityMode::Restricted;
        registry.mark_unavailable("desktop_click", "remote control is restricted");
        registry.mark_available("desktop_click");
        assert_eq!(
            registry.get("desktop_click").unwrap().state,
            ToolState::Unavailable
        );
        assert!(registry.set_enabled("desktop_click", true).is_err());
    }

    #[test]
    fn one_shot_command_execution_stays_restricted() {
        let mut registry = ToolRegistry::new(&[]);
        registry.security_mode = SecurityMode::Restricted;
        registry.mark_unavailable("terminal_execute_command", "remote control is restricted");
        registry.mark_available("terminal_execute_command");
        assert_eq!(
            registry.get("terminal_execute_command").unwrap().state,
            ToolState::Unavailable
        );
        assert!(
            registry
                .set_enabled("terminal_execute_command", true)
                .is_err()
        );
    }

    #[test]
    fn unavailable_tools_cannot_be_reenabled() {
        let mut registry = ToolRegistry::new(&[]);
        registry.mark_unavailable("desktop_click", "ydotool socket is missing");
        assert_eq!(
            registry.get("desktop_click").unwrap().state,
            ToolState::Unavailable
        );
        assert!(registry.set_enabled("desktop_click", true).is_err());
        registry.set_enabled("desktop_click", false).unwrap();
        assert_eq!(
            registry.get("desktop_click").unwrap().state,
            ToolState::Unavailable
        );
    }

    #[test]
    fn unknown_tool_cannot_be_enabled() {
        let mut registry = ToolRegistry::new(&[]);
        assert!(registry.set_enabled("missing", true).is_err());
    }
}
