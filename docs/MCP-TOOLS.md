# MCPNexus — MCP Tool Catalogue

## Purpose

This document defines the initial candidate tool surface that MCPNexus intends to expose to remote MCP clients. These names are a planning baseline, not implemented tools. Exact input JSON Schemas, result schemas, error codes and compatibility behavior must be finalized during implementation and then kept stable.

The Rust Tool Registry is the source of truth. The dashboard and CLI must inspect the same registry rather than maintain their own tool lists.

## Naming conventions

- Use clear, stable, lowercase tool names with category prefixes.
- Keep desktop-coordinate actions separate from Firefox DOM actions.
- Keep local administration commands out of the remote MCP tool surface.
- Return a structured unavailable error when a tool's required engine or platform capability is missing.
- Do not advertise a tool as available solely because it has been registered.

## 1. Desktop and screen

| Candidate tool | Purpose | Planned result |
|---|---|---|
| desktop_screenshot | Capture the active desktop or selected output | Image content plus capture metadata |
| desktop_click, desktop_scroll | Click at a screen coordinate | Operation status and target coordinates |
| desktop_double_click | Double-click at a screen coordinate | Operation status |
| desktop_move_mouse | Move the pointer to a coordinate | Operation status |
| desktop_scroll | Scroll at a coordinate or current pointer position | Operation status |

Desktop input and screen capture are separate capabilities. The screenshot tool depends on the active screen-capture path; pointer actions depend on a supported input backend.

## 2. Keyboard

| Candidate tool | Purpose | Planned result |
|---|---|---|
| keyboard_type_text | Type text into the currently focused application | Operation status |
| keyboard_press_key | Press a named key | Operation status |
| keyboard_hotkey | Press a key combination | Operation status |

Key naming and supported combinations must be documented and tested on the initial Wayland target.

## 3. Windows

| Candidate tool | Purpose | Planned result |
|---|---|---|
| window_list | List available windows/containers | Structured window list |
| window_get_info | Read metadata for a selected window | Window metadata |
| window_focus | Focus a selected window | Operation status |
| window_resize | Resize a selected window where supported | Updated geometry or capability error |

Window identifiers should be treated as runtime identifiers, not permanent IDs across restarts.

## 4. Accessibility

| Candidate tool | Purpose | Planned result |
|---|---|---|
| accessibility_get_tree | Read the available UI accessibility tree | Structured tree |
| accessibility_find_element | Find elements by supported accessible properties | Matching elements |
| accessibility_click_element | Invoke a supported accessible action | Operation status |
| accessibility_input_text | Set or type text into a supported accessible control | Operation status |

Accessibility support is application-dependent. A missing or incomplete AT-SPI tree must not be silently represented as a complete view of the desktop.

## 5. Firefox

| Candidate tool | Purpose | Planned result |
|---|---|---|
| firefox_list_tabs | List open Firefox tabs | Structured tab list |
| firefox_switch_tab | Activate a tab | Active tab metadata |
| firefox_navigate | Navigate a selected tab to a URL | Navigation status |
| firefox_read_page | Read page title, URL and available content | Structured page information/text |
| firefox_click_element | Locate and click a page element | Operation status and element details |
| firefox_fill_form | Fill supported form controls | Per-field result |

These tools operate through the MCPNexus Firefox WebExtension and Native Messaging host. They target the user's real Firefox session, not a separate bundled browser.

Browser screenshot, download management and upload-related operations are candidates for a later expansion.

## 6. Filesystem

| Candidate tool | Purpose | Planned result |
|---|---|---|
| files_list | List entries in a directory | Structured file list |
| files_read | Read a supported text file | File content and metadata |
| files_write | Create or replace text file content | Write status and metadata |
| files_search | Search filenames and optionally content | Matching paths and excerpts |
| files_delete | Delete a selected file | Deletion status |

Exact path handling, encoding behavior, file-size limits and binary-file support must be defined in the implementation. The initial text-file operations should have predictable and documented limits.

## 7. Terminal

| Candidate tool | Purpose | Planned result |
|---|---|---|
| terminal_execute_command | Execute a command and wait for completion | Exit code, stdout, stderr and duration |
| terminal_start | Start a managed long-running terminal process | Session identifier and process state |
| terminal_read | Read buffered output from a managed session | Output chunk and session state |
| terminal_send_input | Send input to a managed session | Write status and session state |

The managed terminal session identifier is valid only for the lifetime defined by the daemon. Output buffering and command timeouts must be bounded and documented.

## 8. Processes

| Candidate tool | Purpose | Planned result |
|---|---|---|
| process_list | List processes | Structured process summary |
| process_get_info | Inspect a selected process | Process metadata |
| process_kill | Request termination of a selected process | Operation status and final state where available |

Process identifiers can be reused by the operating system. The implementation should avoid treating a PID by itself as a durable identity.

## 9. System and services

| Candidate tool | Purpose | Planned result |
|---|---|---|
| system_info | Return OS, kernel, host and hardware summary | Structured system information |
| system_resource_usage | Return current CPU, memory, storage and uptime data | Structured metrics with sample time |
| system_list_services | List visible systemd services | Structured service list |
| system_service_action | Start, stop or restart a supported service | Operation status and resulting service state |

Service visibility and available operations can differ between user and system services. Unsupported actions should return a capability/permission error.

## 10. Tool groups and availability

The dashboard should group tools by their owning engine:

- Desktop
- Keyboard
- Windows
- Accessibility
- Firefox
- Files
- Terminal
- Processes
- System

Each tool should expose a state such as:

- Available
- Disabled
- Unavailable
- Error

An unavailable state should include a short reason when possible, for example: no Wayland session, unsupported compositor protocol, Firefox extension disconnected, or system service interface unavailable.

## 11. Result and error expectations

Depending on the tool, results may contain:

- Text content.
- Structured JSON data.
- Image content, especially screenshots.
- Operation status and metadata.
- A stable tool-level error with a useful message.

The implementation must distinguish invalid input, unknown tool, disabled tool, unavailable engine, timeout, disconnection and operation failure.

## 12. Remote management boundary

Cloudflare account provisioning, token management, Worker deployment, local configuration edits, daemon lifecycle, and local log management are local administration features exposed through the CLI and dashboard. They are not part of the initial remote MCP tool catalogue.

This keeps the remote tool surface focused on computer capabilities instead of allowing an MCP client to manage the user's relay deployment.

## 13. Implementation priority

The first end-to-end milestone should not attempt to implement every candidate tool simultaneously. The suggested sequence is:

1. System information and resource status.
2. Basic filesystem operations.
3. Screenshot and a small set of desktop/window tools.
4. Firefox tab and page operations.
5. Terminal and process operations.
6. Remaining accessibility, service and extended desktop tools.

The final MVP selection should be updated in FEATURES.md and ROADMAP.md once the first implementation spike validates the target platform.
