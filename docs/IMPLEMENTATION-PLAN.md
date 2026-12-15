# MCPNexus — Approved Implementation Plan

## Approval record

- Scope: Full product scope approved.
- Initial platform: Arch Linux + SwayFX + Wayland + Firefox.
- Dashboard: Included in the MVP.
- CLI/headless: First-class requirement.
- Implementation status at approval: Not started.
- License: MIT.

This plan records the approved scope and execution contract. It does not claim that any software component has already been implemented.

## Product definition

MCPNexus is a local computer-control runtime that exposes the user's real computer to cloud AI clients through MCP. AI reasoning remains in the cloud. All computer and system operations execute on the user's machine.

The product has three interfaces backed by one shared Rust Core:

1. MCP endpoint for compatible cloud clients.
2. CLI and optional Ratatui TUI for terminal/headless management.
3. Local Tauri 2 dashboard with system tray.

## Approved components

### Shared Rust Core

Owns configuration, daemon lifecycle, IPC, component state, Tool Registry, dispatch, logging and coordination. It must run without Tauri, WebKit or a graphical session.

### Local engines

- Desktop: Sway IPC, window operations, screenshot capture, pointer and keyboard input where supported.
- Accessibility: AT-SPI2 tree inspection and semantic interaction where supported.
- Firefox: WebExtension plus Rust Native Messaging host, operating on the real user session.
- Filesystem: list, read, write, search and delete.
- Terminal: one-shot command execution and managed interactive sessions.
- Processes: list, inspect and terminate.
- System: host information, resource metrics, service inspection and supported service actions.

### Cloudflare relay

Each user provisions a Worker and Durable Object in their own Cloudflare account. The Worker exposes MCP Streamable HTTP. The Durable Object coordinates the relay and local WebSocket connection. The local daemon initiates the outbound WebSocket connection. No central MHDLabs account or VPS is required.

### MCP

Expose the shared Tool Registry through a standards-compatible MCP endpoint. Pin the protocol revision during implementation and verify actual client compatibility. Support initialization, discovery, tool calls, correlation, concurrent requests, structured results and useful errors.

### CLI and headless operation

The provisional executable name is mhd-mcp. Implement lifecycle, status, logs, configuration, Cloudflare, tools, MCP and dashboard-launch commands. Ratatui remains optional. No GUI dependency may leak into the headless daemon.

### Tauri dashboard

Local desktop application with Overview, Cloudflare, Desktop, Firefox, Terminal, MCP Tools, Connections, Logs/Activity and Settings. Tray menu: Open Dashboard, Pause/Resume, Restart, View Logs and Quit. Hiding or closing the window must not unexpectedly stop the daemon.

## Current implementation progress

Milestones 1–7 are in progress on `main`. The Rust workspace, shared Core, daemon/IPC, structured logging, Tool Registry and Clap CLI are committed. Initial Linux engines cover system information/resources, systemd services, filesystem operations, process inspection/termination, one-shot commands and managed interactive terminal sessions. Initial Sway IPC covers window listing/inspection/focus/resize; grim screenshot capture and optional ydotool/wtype input helpers are wired. The Cloudflare Worker, Durable Object relay, outbound Rust WebSocket bridge and MCP JSON-RPC dispatcher are implemented. GitHub Actions checks Ubuntu and Arch Linux builds/tests and Worker TypeScript. Runtime verification on an actual Arch/SwayFX desktop and deployed end-to-end MCP client interoperability remain pending. Scroll, AT-SPI, Firefox and the Tauri dashboard remain outstanding.

## Execution sequence

1. Rust workspace, shared Core, daemon, configuration, IPC, logging and Tool Registry.
2. CLI and headless lifecycle management.
3. Filesystem, terminal, process and system engines.
4. SwayFX desktop and accessibility engines.
5. Firefox extension and Native Messaging.
6. Cloudflare provisioning and outbound relay bridge.
7. MCP Streamable HTTP endpoint and full remote tool invocation.
8. Tauri dashboard and system tray.
9. Integration, performance checks, Arch packaging and MVP release.

The sequence may be adjusted when implementation evidence requires it, but the complete approved scope must remain represented.

## Definition of done

The MVP is not complete merely because the UI opens or a Worker deploys. It must demonstrate:

- A stable local daemon and usable CLI without a GUI.
- Real local operations through the documented engines.
- Firefox integration with the actual user browser session.
- User-owned Cloudflare provisioning and resilient outbound bridge.
- A compatible cloud MCP client discovering and invoking local tools.
- Structured results and useful errors for unavailable/offline components.
- A Tauri dashboard and tray managing the same Core state as the CLI.
- Arch-focused installation and lifecycle documentation.
- Tests and build results that accurately reflect the target environment.

## Development rules

- Use main as the primary branch; do not create or delete branches unless explicitly requested.
- Keep the implementation lightweight and modular.
- Do not create a second runtime in the dashboard or CLI.
- Do not ask for approval between normal implementation steps after this scope approval.
- Investigate and fix ordinary build, test and integration failures autonomously.
- Perform testing in the development environment; do not ask the user to run routine tests or install dependencies.
- Do not claim support for compositor or portal features that have not been verified.
- Keep documentation synchronized with code and actual test status.
- Prioritize core functionality before advanced security hardening, policy systems or elaborate access controls. Address only immediate issues that directly break functionality or risk data loss during MVP development.

## Deferred beyond MVP

Broad cross-platform support, additional browsers, multi-computer/multi-user hosting, advanced approval and audit systems, long-running job orchestration, and comprehensive security hardening are post-MVP work unless a concrete dependency requires a small prerequisite.

## First implementation task

Begin Milestone 1 by inspecting the current repository and target build environment, then design the smallest practical Rust workspace. Implement the shared Core, daemon lifecycle, IPC, Tool Registry and initial CLI. Establish a clean build/test baseline before moving through the roadmap. Do not start with the Tauri UI or cloud relay before the Core contracts exist.
