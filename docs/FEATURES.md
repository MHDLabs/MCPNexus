# Feature Catalogue

This document describes the approved product capabilities and their current status. Source implementation, CI verification and target-platform runtime verification are separate states; a successful build does not imply a feature has been exercised in a real desktop session.

## Current status snapshot

| Area | Source implementation | Automated validation | Real-session validation |
| --- | --- | --- | --- |
| Rust Core, daemon, IPC and CLI | Implemented, including pause/resume | Prior CI passed; latest-main formatting/test/build gate pending | Pending on target machine |
| Filesystem, process, terminal and system tools | PTY-backed interactive sessions with resize and process-group termination implemented in source | Latest-main Rust tests/Clippy pending; PTY-specific CI test added | Target Arch TTY/resize behavior pending |
| Sway / Wayland desktop | Implemented with capability detection | Rust tests and Arch build | SwayFX/Wayland interaction pending |
| AT-SPI2 | Tree, info, actions, focus and text operations implemented | Rust compile/tests | Real accessible application session pending |
| Firefox | Extension, Native Messaging host and correlated browser tools implemented | Bridge tests and JS syntax checks | Real Firefox profile test pending |
| Cloudflare relay and MCP | Worker, Durable Object, outbound daemon bridge and dispatcher implemented | Worker tests/typecheck and Rust tests | Deployed Worker plus external MCP client test pending |
| Tauri dashboard and tray | Redesigned English liquid-glass UI; shared Core controls and pause/resume tray actions implemented in source | Dashboard/Firefox JavaScript syntax checks passed on the preceding UI commit; latest Rust/Arch gate pending | Real WebKit rendering, SwayFX and tray-host test pending |
| Security | Restricted-by-default mode and local trusted-mode switch implemented | Config, registry and Rust tests | Threat review and per-client authorization still pending |

The **restricted** policy blocks the mutating tools in the current Registry deny-list. Read-only tools can still expose user-readable files, browser page contents and UI text. Pause mode is separate: it rejects all local tool invocations and remote tools/call requests until resumed, while MCP initialization, tools/list and relay health remain available. Treat the relay and MCP client credentials as sensitive.


## 1. Feature status vocabulary

- **Planned:** approved or proposed but not implemented.
- **In progress:** implementation work exists.
- **Implemented:** code exists and relevant tests have passed.
- **Platform-dependent:** availability depends on compositor, browser, desktop session, permissions or operating-system support.
- **Deferred:** intentionally postponed beyond the MVP.

The current source implementation and verified CI coverage are summarized in the project README, MCP tool catalogue and implementation plan. The AT-SPI2 engine implements bounded tree inspection, element details, named actions, focus requests, text reading and editable-text updates. Actual behavior still depends on the active accessibility bus and the interfaces exposed by each application; target-session validation remains pending.

## 2. Desktop and screen

| Tool | Intended behavior | Notes |
| --- | --- | --- |
| `desktop_screenshot` | Capture the current Wayland desktop as PNG | Active Wayland session and `grim` |
| `desktop_pointer_move` | Move pointer to a coordinate | `ydotool` and its daemon socket |
| `desktop_click` | Click left, right or middle at the current pointer | `ydotool` and its daemon socket |
| `desktop_scroll` | Scroll vertically and horizontally | Detected ydotool wheel support |
| `desktop_capabilities` | Report detected desktop capabilities | Always available |

These tools are implemented using `grim`, `ydotool` and Sway IPC. The current screenshot path uses `grim`, not a persistent PipeWire portal session. Real SwayFX session verification remains pending. Continuous/live viewing is deferred.

## 3. Keyboard

| Tool | Intended behavior | Notes |
| --- | --- | --- |
| `desktop_type_text` | Type text into the focused application | Wayland and `wtype` |
| `desktop_hotkey` | Send a key with ctrl, alt, shift or logo modifiers | Wayland and `wtype` |

Keyboard behavior varies by layout and compositor. Unsupported input returns a clear error.

## 4. Windows and desktop state

| Tool | Intended behavior |
| --- | --- |
| `desktop_windows_list` | List windows from the Sway IPC tree |
| `desktop_window_info` | Inspect a Sway container by ID |
| `desktop_window_focus` | Focus a Sway container |
| `desktop_window_resize` | Resize a Sway container |

Use Sway IPC for window inspection and supported operations. Document exact fields and constraints with implementation.

## 5. Accessibility and semantic interaction

| Tool | Intended behavior | Notes |
| --- | --- | --- |
| `accessibility_status` | Report whether the AT-SPI2 session bus is available | Always registered |
| `accessibility_tree` | Read a bounded tree snapshot | Maximum 500 nodes and depth 8; default 200 nodes and depth 6 |
| `accessibility_element_info` | Inspect a node and its available actions | Current `bus|object-path` element ID |
| `accessibility_action` | Invoke a named accessible action | AT-SPI Action interface |
| `accessibility_focus` | Request keyboard focus | AT-SPI Component interface |
| `accessibility_read_text` | Read exposed text | AT-SPI Text interface; maximum 50,000 characters |
| `accessibility_set_text` | Replace editable text | AT-SPI EditableText interface; maximum 50,000 bytes |

Tree traversal has a 30-second deadline. IDs may become stale when an application rebuilds its UI. Accessibility complements pointer and keyboard control; it does not replace them and is not universally available.

## 6. Firefox

| Tool | Intended behavior |
| --- | --- |
| `firefox_status` | Report Native Messaging host and extension status |
| `firefox_tabs_list` | List tabs in the connected Firefox profile |
| `firefox_tab_activate` | Activate a tab by ID |
| `firefox_tab_navigate` | Navigate a tab to an HTTP/HTTPS URL |
| `firefox_tab_close` | Close a tab by ID |
| `firefox_page_read` | Read visible text and metadata |
| `firefox_element_click` | Click by CSS selector or exact visible text |
| `firefox_form_fill` | Fill an input or textarea by CSS selector |

Implemented in `firefox-extension/` and `mhd-mcp native-host`, with a private Unix-socket bridge and correlated requests. Tools cover tab listing/activation/navigation/closing, page reading, element clicking and form filling. A real Firefox profile test remains pending. AT-SPI2 semantic interaction is implemented in source; validation against the actual target desktop and application toolkits remains pending.

## 7. Filesystem

| Tool | Intended behavior |
| --- | --- |
| `files_list` | List directory entries |
| `files_read` | Read a UTF-8 text file (up to 1 MiB) |
| `files_write` | Create or replace a UTF-8 text file (up to 1 MiB) |
| `files_search` | Search file and directory names under a root |
| `files_delete` | Delete a file or symbolic link, not a directory |

Schemas must define paths, encoding, output limits and error conditions.

## 8. Terminal

| Tool | Intended behavior |
| --- | --- |
| `terminal_execute_command` | Execute one program without a shell |
| `terminal_start` | Start a managed Linux PTY session with configurable initial rows/columns |
| `terminal_read` | Read and drain buffered PTY output |
| `terminal_send_input` | Send terminal bytes, including newline and control characters |
| `terminal_resize` | Change PTY rows/columns and trigger terminal resize notification |
| `terminal_stop` | Request graceful termination of the session process group |
| `terminal_list` | List managed PTY sessions |
| `terminal_close` | Stop and remove a managed session |

One-shot execution has a configurable timeout bounded to 100–120,000 ms and output capped at 1 MiB per stream. Managed PTY sessions buffer at most 1 MiB, the daemon caps concurrent sessions at eight, and rows/columns are range-limited. Sessions run as the local user and are not sandboxed. The daemon closes sessions on shutdown.

## 9. Processes

| Tool | Intended behavior |
| --- | --- |
| `process_list` | List visible Linux processes |
| `process_get_info` | Inspect a process by PID |
| `process_kill` | Request graceful SIGTERM |

Normalize process identifiers and return a clear result when a process has already exited.

## 10. System and services

| Tool | Intended behavior |
| --- | --- |
| `system_info` | Report OS, kernel, architecture and host information |
| `system_resource_usage` | Report CPU, memory and load metrics |
| `system_list_services` | List visible user and system services |
| `system_service_action` | Start, stop or restart a systemd service |

Document user/system service differences and required privileges when implementing the tools.

## 11. Relay and MCP management

Relay administration belongs primarily in the local dashboard and CLI; it is not automatically exposed to the cloud AI as an MCP tool.

Planned local management capabilities:

- Provision, deploy and redeploy the user's Worker.
- Inspect the configured MCP endpoint.
- Inspect relay and local bridge status.
- View observable sessions and clients.
- Inspect tool registration and availability.
- Read local logs and recent activity.
- Display Cloudflare usage metrics only when they can be retrieved, with period and last-updated information.

## 12. Tool schema requirements

Every exposed tool has a stable name, description and JSON Schema in the shared Registry. MCP calls are validated against required properties, primitive/array types, enum values, numeric bounds, string limits and unknown-property policy before dispatch. Engine handlers still enforce operation-specific limits and platform requirements.

The Tool Registry is the source of truth for MCP discovery, invocation and dashboard inspection. Do not duplicate schemas across interfaces.

## 13. Implementation snapshot

The current Registry includes Linux handlers for system information/resource usage, systemd service listing/actions, filesystem list/read/write/name search/delete, process list/inspection/SIGTERM, one-shot command execution and managed process sessions. Managed sessions use a controlling PTY, expose terminal dimensions, and support resizing. Text file operations and session output are capped at 1 MiB. Initial Sway integration adds window listing/inspection/focus/resize, PNG screenshot capture, pointer movement, clicks, text entry and hotkeys through detected helpers (grim, ydotool, wtype). Scrolling is capability-gated on the installed ydotool wheel interface. AT-SPI2 source tools are implemented for bounded tree inspection, element details, actions, focus and text operations; live application behavior remains platform-dependent and unverified. The Cloudflare Worker, Durable Object request relay, outbound Rust WebSocket bridge and MCP JSON-RPC dispatcher are implemented. The Worker uses separate client and daemon credentials, validates modern MCP request headers and bounds body/concurrency/timeouts. Worker tests/typecheck and Rust tests cover local protocol behavior; deployed end-to-end interoperability remains pending. The local daemon can pause tool execution while keeping its management and relay status available. Arch Linux CI is configured to run workspace tests, Clippy, release builds and a real PKGBUILD package build; a fully green latest-main run is still required. Actual SwayFX runtime/helper permissions remain unverified. Firefox profile behavior and Tauri tray integration remain unverified.

## 14. Approved MVP delivery order

All capability groups above are included in the approved MVP. Implementation is phased to establish a working foundation and end-to-end path:

1. Rust Core, daemon, IPC and Tool Registry.
2. CLI and headless management.
3. Filesystem, terminal, process and system engines.
4. SwayFX desktop and accessibility engines.
5. Firefox integration.
6. Cloudflare provisioning and relay bridge.
7. MCP endpoint and remote tool invocation.
8. Tauri dashboard and system tray.
9. Full integration, tests and Arch packaging.

The sequence can be adjusted when implementation evidence requires it, but the approved feature scope must remain represented.