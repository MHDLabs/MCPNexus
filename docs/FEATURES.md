# Feature Catalogue

This document describes the intended tool and application capabilities. Every item is a planned feature until it is implemented and verified on the target platform.

## 1. Feature status vocabulary

- **Planned:** included in the product direction but not implemented.
- **In progress:** active implementation work exists.
- **Implemented:** code exists and the capability has passed its relevant tests.
- **Platform-dependent:** availability depends on compositor, browser, desktop session, permissions, or operating-system support.
- **Deferred:** intentionally postponed beyond the initial MVP.

The repository begins with these capabilities in the **Planned** state.

## 2. Desktop and screen

| Proposed tool | Intended behavior | Notes |
| --- | --- | --- |
| screenshot | Capture the current desktop or selected screen | Depends on PipeWire/ScreenCast portal and session access |
| move_mouse | Move the pointer to a position | Requires supported virtual pointer/input path |
| click | Perform a pointer click | Coordinates and button semantics must be defined |
| double_click | Perform a double click | Depends on pointer input |
| scroll | Scroll at a position or over a target | Direction, amount, and target semantics need a stable schema |

Screen capture should avoid unnecessary polling. The caller requests a capture when needed; continuous/live viewing can be considered after a reliable single-capture flow exists.

## 3. Keyboard

| Proposed tool | Intended behavior | Notes |
| --- | --- | --- |
| type_text | Type text into the active target | Requires a supported virtual keyboard path |
| press_key | Press or release a named key | Key naming must be consistent |
| hotkey | Send a key combination | Must define modifier ordering and layout behavior |

Keyboard behavior can vary by keyboard layout and compositor. The implementation should report unsupported input rather than silently pretending the action succeeded.

## 4. Windows and desktop state

| Proposed tool | Intended behavior |
| --- | --- |
| list_windows | List visible or managed windows |
| get_window_info | Return details for a selected window |
| focus_window | Focus a selected window |
| resize_window | Resize a selected window |

The first implementation should use Sway IPC for window inspection and supported window operations. Exact fields and constraints should be documented with the implementation.

## 5. Accessibility and semantic interaction

| Proposed tool | Intended behavior | Notes |
| --- | --- | --- |
| get_ui_tree | Return an accessibility/UI tree for an available application | Depends on AT-SPI2 and application accessibility support |
| find_element | Find an element by accessible properties | Search semantics need a stable schema |
| click_element | Activate a semantic element | Not every application exposes actionable accessibility nodes |
| input_text | Enter text into a semantic element | Depends on the accessible application and backend |

Accessibility is an additional interaction layer. It does not replace mouse/keyboard control and must not be presented as universally available.

## 6. Firefox

| Proposed tool | Intended behavior |
| --- | --- |
| list_tabs | List tabs in the connected Firefox instance |
| switch_tab | Select a tab |
| navigate | Navigate a tab to a URL |
| read_page | Extract useful page content and metadata |
| click_element | Activate a page element |
| fill_form | Fill supported form fields |
| browser_state | Report extension/native-host connection and browser state |

Firefox integration should use a dedicated WebExtension and Native Messaging host connected to the existing Firefox installation. Browser operations should act on the real user's browser context rather than silently switching to an unrelated automation profile.

A tool named click_element may exist in more than one category. The implementation should use unambiguous tool names or namespaces to avoid collisions between desktop accessibility and Firefox DOM actions.

## 7. Filesystem

| Proposed tool | Intended behavior |
| --- | --- |
| list_files | List directory contents |
| read_file | Read a file |
| write_file | Create or replace file content |
| search_files | Search paths or file contents within a defined scope |
| delete_file | Delete a selected file |

The exact input schemas must define paths, encoding, output limits, and error conditions. File operations run on the local machine.

## 8. Terminal

| Proposed tool | Intended behavior |
| --- | --- |
| execute_command | Execute a command and return its result |
| start_terminal | Start a managed interactive terminal session |
| read_terminal | Read available output from a session |
| send_terminal_input | Send input to a running session |

The implementation should distinguish one-shot command execution from a persistent interactive session. Output size, timeout, exit status, and session lifecycle must be explicit in the schemas.

## 9. Processes

| Proposed tool | Intended behavior |
| --- | --- |
| list_processes | List running processes |
| get_process_info | Inspect a selected process |
| kill_process | Request termination of a process |

Process identifiers and platform-specific fields must be normalized where practical. The implementation should return a clear result when a process has already exited.

## 10. System and services

| Proposed tool | Intended behavior |
| --- | --- |
| system_info | Report OS, kernel, architecture, and relevant host information |
| resource_usage | Report CPU, memory, and other supported resource metrics |
| list_services | List services visible to the current user/session |
| service_action | Perform a supported service lifecycle action |

Service management may differ between user and system services. The target behavior and required privileges must be documented before this tool is marked implemented.

## 11. Relay and MCP management tools

Relay administration belongs primarily in the local dashboard and CLI. It should not automatically be exposed as a tool callable by the cloud AI.

Planned local management capabilities include:

- Provision/deploy/redeploy the user's Worker.
- Inspect the configured MCP endpoint.
- Inspect relay and local bridge status.
- View connected sessions when available.
- Inspect tool registration and tool availability.
- Read local logs and recent activity.

Whether any operational diagnostics should also be exposed as MCP tools is an explicit design decision, not an assumption.

## 12. Tool schema requirements

Every exposed tool must define:

- A stable, unique name.
- A concise description of what it changes or returns.
- Required and optional input fields.
- Input validation and bounds.
- Output shape and size expectations.
- Timeout and cancellation behavior.
- Platform capability requirements.
- Stable error conditions.

The Tool Registry is the source of truth for MCP discovery and dashboard tool inspection. Do not maintain a separate hand-written list in each interface.

## 13. MVP prioritization

The first useful release should prioritize an end-to-end path rather than implementing every listed tool at once.

Suggested order:

1. Runtime status and system information.
2. Basic filesystem inspection and bounded read operations.
3. A small set of desktop/window tools verified on SwayFX.
4. Firefox connection and basic tab/page operations.
5. Terminal and process operations.
6. Additional desktop, accessibility, and service-management capabilities.

The final order may change based on integration findings, but the complete relay-to-local-tool path is the primary milestone.
