# MCPNexus — MCP Tool Catalogue

## Source of truth

The Rust Tool Registry in `crates/mcpnexus-core/src/registry.rs` is authoritative. The CLI, dashboard and MCP discovery all read the same registry. This document describes the tools currently registered in the code, not a future wishlist.

Tools may be in one of three states:

- **Available:** executable and included in `tools/list`.
- **Disabled:** explicitly disabled in local configuration.
- **Unavailable:** registered, but a required platform capability or helper is missing.

Disabled and unavailable tools are omitted from MCP discovery. Mutating tools are unavailable by default in restricted mode; a local user must explicitly enable trusted mode with `mhd-mcp security trust`. The daemon detects Sway IPC, Wayland, grim, wtype, ydotool, AT-SPI2 and the ydotool daemon socket at startup. Scroll is separately gated on the installed ydotool exposing `mousemove --wheel`. Restart the daemon after changing desktop-session environment variables or helper availability.

## MCP protocol compatibility

The HTTP relay supports both the stateless `2026-07-28` protocol and the legacy `2025-11-25` initialization flow. Modern requests must carry `io.modelcontextprotocol/protocolVersion` and object-valued `io.modelcontextprotocol/clientCapabilities` in `params._meta`; the Worker validates `MCP-Protocol-Version`, `Mcp-Method` and, for tool calls, `Mcp-Name`. Modern discovery returns `supportedVersions`, cache metadata and server identity in `_meta`; modern `tools/list`, `tools/call` and `ping` responses include `resultType`. Legacy initialization validates `protocolVersion`, `capabilities` and `clientInfo.name/version`.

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
| `terminal_start` | Start a managed Linux PTY session with configurable rows/columns. |
| `terminal_read` | Read and drain buffered PTY output. |
| `terminal_send_input` | Send terminal bytes, including newline/control characters. |
| `terminal_resize` | Resize the PTY and notify the foreground process group. |
| `terminal_stop` | Request graceful termination of the session process group. |
| `terminal_list` | List managed terminal sessions. |
| `terminal_close` | Close and remove a managed session. |

Terminal commands run as the local user and are not sandboxed. Interactive sessions use real Linux PTYs with controlling-terminal semantics. Output is bounded to 1 MiB per session, no more than eight sessions may be open at once, and PTY rows/columns are range-limited. Closing the daemon terminates managed session process groups.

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

Coordinates and scroll deltas are range-checked. 

## Firefox / Native Messaging

| Tool | Purpose | Availability |
| --- | --- | --- |
| `firefox_status` | Report native-host and extension readiness, pending requests and last error. | Always available. |
| `firefox_tabs_list` | List tabs in the connected Firefox profile. | Extension ready. |
| `firefox_tab_activate` | Activate a tab by ID and focus its window. | Extension ready. |
| `firefox_tab_navigate` | Navigate a tab to an HTTP or HTTPS URL. | Extension ready. |
| `firefox_tab_close` | Close a tab by ID. | Extension ready. |
| `firefox_page_read` | Read title, URL and visible page text (maximum 50,000 characters). | Extension ready and content script allowed. |
| `firefox_element_click` | Click by CSS selector or exact visible text. | Extension ready and content script allowed. |
| `firefox_form_fill` | Fill input, textarea or select controls. | Extension ready and content script allowed. |

Browser action tools are hidden from MCP discovery until the extension sends its ready event. The daemon correlates request IDs across the private Unix socket and Native Messaging host. See [Firefox Integration](FIREFOX.md) for installation, limitations and trust implications.

## AT-SPI2 accessibility

| Tool | Purpose | Availability |
| --- | --- | --- |
| `accessibility_status` | Report AT-SPI2 session bus availability. | Always available. |
| `accessibility_tree` | Read a bounded accessibility tree snapshot (up to 500 nodes and depth 8; defaults to 200 nodes and depth 6). | AT-SPI2 bus available. |
| `accessibility_element_info` | Inspect an element by its `bus|object-path` ID, including available actions. | AT-SPI2 bus available. |
| `accessibility_action` | Invoke a named action exposed by the element. | AT-SPI Action interface. |
| `accessibility_focus` | Request focus through the Component interface. | AT-SPI Component interface. |
| `accessibility_read_text` | Read up to 50,000 characters from a Text interface. | AT-SPI Text interface. |
| `accessibility_set_text` | Replace text through EditableText, capped at 50,000 bytes. | AT-SPI EditableText interface. |

The daemon detects AT-SPI2 bus availability at startup. If unavailable, semantic tools are omitted from MCP discovery until the daemon is restarted after accessibility is enabled. Tree traversal is bounded by a 30-second deadline; element operations can still fail when an application does not expose the requested interface or when an element ID becomes stale.

## Not implemented yet

- Named persistent MCP client sessions. The current Streamable HTTP endpoint is stateless and reports relay health/in-flight requests only.

Do not infer that a page or capability exists because it appears in the product roadmap or dashboard navigation.


## PTY-backed terminal sessions

The terminal engine uses a Linux pseudo-terminal (PTY), not independent stdin/stdout pipes.

- \`terminal_start\` creates a controlling terminal and accepts optional \`rows\` and \`cols\` values (defaults: 24 × 100).
- \`terminal_send_input\` writes to the PTY master.
- \`terminal_read\` drains bounded terminal output.
- \`terminal_resize\` applies a new window size and notifies the foreground process group.
- \`terminal_stop\` and \`terminal_close\` signal the session process group.
- Daemon shutdown requests termination of all managed terminal sessions.

Rows are limited to 5–200 and columns to 10–500. Sessions run with the local user's permissions; they are not a privilege boundary.
