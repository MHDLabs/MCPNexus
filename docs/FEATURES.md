# Feature Catalogue

This document describes the approved product capabilities and their current status. Source implementation, CI verification and target-platform runtime verification are separate states; a successful build does not imply a feature has been exercised in a real desktop session.

## Current status snapshot

| Area | Source implementation | Automated validation | Real-session validation |
| --- | --- | --- | --- |
| Rust Core, daemon, IPC and CLI | Implemented | Ubuntu tests/Clippy and Arch workspace tests/build | Pending on target machine |
| Filesystem, process, terminal and system tools | Implemented | Rust tests and lint | Permission/behavior checks on target machine pending |
| Sway / Wayland desktop | Implemented with capability detection | Rust tests and Arch build | SwayFX/Wayland interaction pending |
| AT-SPI2 | Tree, info, actions, focus and text operations implemented | Rust compile/tests | Real accessible application session pending |
| Firefox | Extension, Native Messaging host and correlated browser tools implemented | Bridge tests and JS syntax checks | Real Firefox profile test pending |
| Cloudflare relay and MCP | Worker, Durable Object, outbound daemon bridge and dispatcher implemented | Worker tests/typecheck and Rust tests | Deployed Worker plus external MCP client test pending |
| Tauri dashboard and tray | Implemented | Arch workspace build | Real graphical session/tray test pending |
| Security | Restricted-by-default mode and local trusted-mode switch implemented | Config, registry and Rust tests | Threat review and per-client authorization still pending |

The **restricted** policy blocks mutating actions, but read-only tools can still expose user-readable files, browser page contents and UI text. Treat the relay credential as sensitive.


## 1. Feature status vocabulary

- **Planned:** approved or proposed but not implemented.
- **In progress:** implementation work exists.
- **Implemented:** code exists and relevant tests have passed.
- **Platform-dependent:** availability depends on compositor, browser, desktop session, permissions or operating-system support.
- **Deferred:** intentionally postponed beyond the MVP.

The current source implementation and verified CI coverage are summarized in the project README, MCP tool catalogue and implementation plan. The AT-SPI2 engine implements bounded tree inspection, element details, named actions, focus requests, text reading and editable-text updates. Actual behavior still depends on the active accessibility bus and the interfaces exposed by each application; target-session validation remains pending.

## 2. Desktop and screen

| Proposed tool | Intended behavior | Notes |
| --- | --- | --- |
| screenshot | Capture the current desktop or selected screen | PipeWire/ScreenCast portal and session access |
| move_mouse | Move the pointer to a position | Supported virtual pointer/input path |
| click | Perform a pointer click | Coordinate and button semantics |
| double_click | Perform a double click | Pointer input |
| scroll | Scroll at a position or over a target | Direction, amount and target semantics |

On-demand screenshots, pointer/keyboard helpers, window inspection/control and capability-gated scrolling have source implementations. Real SwayFX session verification remains pending. Continuous/live viewing is deferred.

## 3. Keyboard

| Proposed tool | Intended behavior | Notes |
| --- | --- | --- |
| type_text | Type text into the active target | Supported virtual keyboard path |
| press_key | Press or release a named key | Consistent key naming |
| hotkey | Send a key combination | Modifier ordering and layout behavior |

Keyboard behavior varies by layout and compositor. Unsupported input must return a clear error.

## 4. Windows and desktop state

| Proposed tool | Intended behavior |
| --- | --- |
| list_windows | List visible or managed windows |
| get_window_info | Return details for a selected window |
| focus_window | Focus a selected window |
| resize_window | Resize a selected window |

Use Sway IPC for window inspection and supported operations. Document exact fields and constraints with implementation.

## 5. Accessibility and semantic interaction

| Proposed tool | Intended behavior | Notes |
| --- | --- | --- |
| get_ui_tree | Return an accessibility/UI tree | AT-SPI2 and application support |
| find_element | Find an element by accessible properties | Defined search semantics |
| click_element | Activate a semantic element | Actionable accessibility nodes required |
| input_text | Enter text into a semantic element | Application/backend support |

Accessibility complements pointer and keyboard control; it does not replace them and is not universally available.

## 6. Firefox

| Proposed tool | Intended behavior |
| --- | --- |
| list_tabs | List tabs in the connected Firefox instance |
| switch_tab | Select a tab |
| navigate | Navigate a tab to a URL |
| read_page | Extract page content and metadata |
| click_element | Activate a page element |
| fill_form | Fill supported form fields |
| browser_state | Report extension/native-host connection and browser state |

Implemented in `firefox-extension/` and `mhd-mcp native-host`, with a private Unix-socket bridge and correlated requests. Tools cover tab listing/activation/navigation/closing, page reading, element clicking and form filling. A real Firefox profile test remains pending. AT-SPI2 semantic interaction is implemented in source; validation against the actual target desktop and application toolkits remains pending.

## 7. Filesystem

| Proposed tool | Intended behavior |
| --- | --- |
| list_files | List directory contents |
| read_file | Read a file |
| write_file | Create or replace file content |
| search_files | Search paths or file contents within a defined scope |
| delete_file | Delete a selected file |

Schemas must define paths, encoding, output limits and error conditions.

## 8. Terminal

| Proposed tool | Intended behavior |
| --- | --- |
| execute_command | Execute a command and return its result |
| start_terminal | Start a managed interactive terminal session |
| read_terminal | Read available output from a session |
| send_terminal_input | Send input to a running session |

Distinguish one-shot execution from persistent sessions. Define output limits, timeouts, exit status and session lifecycle.

## 9. Processes

| Proposed tool | Intended behavior |
| --- | --- |
| list_processes | List running processes |
| get_process_info | Inspect a selected process |
| kill_process | Request process termination |

Normalize process identifiers and return a clear result when a process has already exited.

## 10. System and services

| Proposed tool | Intended behavior |
| --- | --- |
| system_info | Report OS, kernel, architecture and host information |
| resource_usage | Report CPU, memory and supported resource metrics |
| list_services | List services visible to the current user/session |
| service_action | Perform a supported service lifecycle action |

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

Every exposed tool must define a stable unique name, description, required and optional inputs, validation, output shape and limits, timeout/cancellation behavior, platform requirements and stable error conditions.

The Tool Registry is the source of truth for MCP discovery, invocation and dashboard inspection. Do not duplicate schemas across interfaces.

## 13. Implementation snapshot

The current Registry includes Linux handlers for system information/resource usage, systemd service listing/actions, filesystem list/read/write/name search/delete, process list/inspection/SIGTERM, one-shot command execution and managed interactive terminal sessions. Text file operations and terminal session output are capped at 1 MiB. Initial Sway integration adds window listing/inspection/focus/resize, PNG screenshot capture, pointer movement, clicks, text entry and hotkeys through detected helpers (grim, ydotool, wtype). Scrolling is capability-gated on the installed ydotool wheel interface. AT-SPI2 source tools are implemented for bounded tree inspection, element details, actions, focus and text operations; live application behavior remains platform-dependent and unverified. The Cloudflare Worker, Durable Object request relay, outbound Rust WebSocket bridge and MCP JSON-RPC dispatcher are implemented and covered by compile/type checks; deployed end-to-end interoperability remains pending. Arch Linux CI now runs workspace tests, Clippy and a release build, but actual SwayFX runtime/helper permissions remain unverified. Firefox profile behavior and Tauri tray integration remain unverified.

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