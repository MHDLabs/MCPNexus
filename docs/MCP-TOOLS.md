# MCPNexus — MCP Tool Catalogue

## Source of truth

The Rust Tool Registry in `crates/mcpnexus-core/src/registry.rs` is authoritative. The CLI, dashboard and MCP discovery all read the same registry. This document describes the tools currently registered in the code, not a future wishlist.

Tools may be in one of three states:

- **Available:** executable and included in `tools/list`.
- **Disabled:** explicitly disabled in local configuration.
- **Unavailable:** registered, but a required platform capability or helper is missing.

Disabled and unavailable tools are omitted from MCP discovery. The daemon detects Sway IPC, Wayland, grim, wtype, ydotool and the ydotool daemon socket at startup. Scroll is separately gated on the installed ydotool exposing `mousemove --wheel`. Restart the daemon after changing desktop-session environment variables or helper availability.

## System

| Tool | Purpose |
| --- | --- |
| `system_info` | Read OS and host information. |
| `system_resource_usage` | Read CPU, memory and load metrics. |
| `system_list_services` | List visible user and system services. |
| `system_service_action` | Start, stop or restart a systemd service in user or system scope. |

System-scope service actions may fail when the current user lacks permission. Invalid scope values are rejected.

## Filesystem

| Tool | Purpose |
| --- | --- |
| `files_list` | List entries in a local directory. |
| `files_read` | Read a UTF-8 text file, capped at 1 MiB. |
| `files_write` | Create or replace a UTF-8 text file, capped at 1 MiB. |
| `files_search` | Search file and directory names under a root path. |
| `files_delete` | Delete a file or symbolic link; directories are not removed. |

These tools run with the logged-in user's permissions and are not restricted to a dedicated workspace root. Review [Security](SECURITY.md) before exposing them to a remote client.

## Processes

| Tool | Purpose |
| --- | --- |
| `process_list` | List visible Linux processes. |
| `process_get_info` | Inspect a process by PID. |
| `process_kill` | Request graceful SIGTERM for a process. |

The kill operation rejects PID 1, the MCPNexus process and values outside the Linux `pid_t` range.

## Terminal

| Tool | Purpose |
| --- | --- |
| `terminal_execute_command` | Execute one program without invoking a shell and return bounded output. |
| `terminal_start` | Start a managed interactive local command session. |
| `terminal_read` | Read and drain buffered session output. |
| `terminal_send_input` | Send text to a running session. |
| `terminal_stop` | Request graceful termination of a session. |
| `terminal_list` | List managed terminal sessions. |
| `terminal_close` | Close and remove a managed session. |

Terminal commands run as the local user. They are not sandboxed. Session output is bounded.

## Desktop / Sway / Wayland

| Tool | Purpose | Capability requirement |
| --- | --- | --- |
| `desktop_capabilities` | Report detected compositor and helper capabilities. | Always registered; reports missing dependencies. |
| `desktop_screenshot` | Capture the current desktop as PNG. | Wayland display and `grim`. |
| `desktop_windows_list` | List windows from the Sway IPC tree. | Active Sway IPC socket. |
| `desktop_window_info` | Inspect a Sway container by ID. | Active Sway IPC socket. |
| `desktop_window_focus` | Focus a Sway container. | Active Sway IPC socket. |
| `desktop_window_resize` | Resize a Sway container. | Active Sway IPC socket. |
| `desktop_pointer_move` | Move the pointer to a coordinate. | Wayland, `ydotool` and its daemon socket. |
| `desktop_click` | Click left, right or middle at the current pointer position. | Wayland, `ydotool` and its daemon socket. |
| `desktop_scroll` | Scroll vertically and optionally horizontally at the current pointer position. | ydotool wheel support and its daemon socket. |
| `desktop_type_text` | Type text into the focused application. | Wayland and `wtype`. |
| `desktop_hotkey` | Send a key with ctrl, alt, shift or logo modifiers. | Wayland and `wtype`. |

Coordinates and scroll deltas are range-checked. The current implementation does not yet expose AT-SPI semantic element discovery or element-level interaction.

## Not implemented yet

The following planned engines are not registered as available tools yet:

- Firefox WebExtension and Native Messaging: tabs, navigation, page text, DOM actions and forms.
- AT-SPI2 accessibility tree and semantic interaction.
- Named persistent MCP client sessions. The current Streamable HTTP endpoint is stateless and reports relay health/in-flight requests only.

Do not infer that a page or capability exists because it appears in the product roadmap or dashboard navigation.
