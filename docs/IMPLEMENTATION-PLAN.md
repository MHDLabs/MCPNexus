# MCPNexus — Approved Implementation Plan

## Approval record

- Scope: Full product scope approved.
- Initial platform: Arch Linux + SwayFX + Wayland + Firefox.
- Dashboard: Included in the MVP.
- CLI/headless: First-class requirement.
- Implementation status: In progress; the Core, CLI, local engines, Firefox bridge, Cloudflare relay, MCP dispatcher and Tauri dashboard are implemented in source. PTY-backed terminal sessions and real target/deployed integration validation remain open.
- License: MIT.

This plan records the approved scope and execution contract. Implementation status is tracked below and in the CI workflow; source presence is not treated as proof of runtime compatibility.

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
- Terminal: one-shot command execution and managed Linux PTY sessions with TTY semantics, input, output, resize and process-group lifecycle controls.
- Processes: list, inspect and terminate.
- System: host information, resource metrics, service inspection and supported service actions.

### Cloudflare relay

Each user provisions a Worker and Durable Object in their own Cloudflare account. The Worker exposes MCP Streamable HTTP. The Durable Object coordinates the relay and local WebSocket connection. The local daemon initiates the outbound WebSocket connection. No central MHDLabs account or VPS is required.

### MCP

Expose the shared Tool Registry through a standards-compatible MCP endpoint. Pin the protocol revision during implementation and verify actual client compatibility. Support initialization, discovery, tool calls, correlation, concurrent requests, structured results and useful errors.

### CLI and headless operation

The current executable name is mhd-mcp. Implement lifecycle, status, logs, configuration, Cloudflare, tools, MCP and dashboard-launch commands. Ratatui remains optional. No GUI dependency may leak into the headless daemon.

### Tauri dashboard

Local desktop application with Overview, Cloudflare, Desktop, Firefox, Terminal, MCP Tools, Connections, Logs/Activity and Settings. Tray menu provides Open Dashboard, Pause Service, Resume Service, Restart Service, View Logs and Quit Dashboard. Pause/resume are daemon-backed controls shared with the CLI and reject local and remote tool invocations while paused. Hiding or closing the window must not unexpectedly stop the daemon.

## Current implementation progress

Core/daemon/IPC, CLI, initial Linux engines, Sway IPC, screenshot and input helpers, Cloudflare Worker/DO relay, outbound Rust WebSocket bridge, MCP JSON-RPC dispatcher, Tauri 2 dashboard and Firefox Native Messaging integration are implemented in source on `main`. The Tool Registry detects platform capabilities and browser connection readiness; unavailable tools are excluded from MCP discovery. The daemon supports a shared paused state exposed through CLI and dashboard IPC; paused mode rejects local tool calls and remote MCP tool invocations while keeping management/status available. Firefox tools cover tab listing/activation/navigation/closing, page text, element clicking and form filling. Desktop scrolling is capability-gated on the installed ydotool wheel interface. GitHub Actions checks Rust formatting, tests and Clippy on Ubuntu (excluding native GUI dependencies), runs full workspace tests/Clippy and release builds in an Arch Linux container, tests/types the Worker and syntax-checks dashboard/Firefox JavaScript. The Arch workflow runs full workspace tests/Clippy, builds release binaries and uploads an artifact only after all release-gate steps pass. The Node toolchain is pinned to Node.js 24.x and GitHub Actions use Node-24-compatible action releases. The exact latest-main CI outcome must be checked before release. Real runtime verification on an actual Arch/SwayFX session and Firefox profile, plus deployed end-to-end Cloudflare/MCP client interoperability, remain pending. The Worker now uses independent MCP-client and daemon-relay credentials. Per-client identity/revocation, per-tool authorization, approvals and filesystem/command restrictions remain outstanding. AT-SPI2 tools are implemented in source; their behavior against a real SwayFX session and target applications remains unverified.

## Execution sequence

1. Rust workspace, shared Core, daemon, configuration, IPC, logging and Tool Registry.
2. CLI and headless lifecycle management.
3. Filesystem, terminal, process and system engines.
4. SwayFX desktop and capability-aware Wayland input (source implemented; target-session validation pending).
5. Firefox extension and Native Messaging (source implemented; real Firefox validation pending).
6. Cloudflare provisioning and outbound relay bridge (source implemented; deployed account validation pending).
7. MCP Streamable HTTP endpoint and remote tool invocation (dispatcher implemented; external client validation pending).
8. Tauri dashboard and system tray (source implemented; target-session validation pending).
9. Real-session validation of SwayFX, Firefox and AT-SPI2; production authorization controls; integration/performance checks; Arch packaging and MVP release.

All build, test, lint and package validation must run in GitHub Actions. The user's Home/Arch machine must not be accessed without separate explicit permission. The sequence may be adjusted when implementation evidence requires it, but the complete approved scope must remain represented.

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
- Run every build, test, lint and package validation in GitHub Actions. Never access or use the user's Home/Arch machine, its files, shell, SSH or remote desktop unless the user gives separate explicit permission.
- Do not ask the user to run routine tests or install dependencies. Treat target-session tests that cannot run in GitHub Actions as pending and document them honestly.
- Do not claim support for compositor or portal features that have not been verified.
- Keep documentation synchronized with code and actual test status.
- Prioritize core functionality before advanced security hardening, policy systems or elaborate access controls. Address only immediate issues that directly break functionality or risk data loss during MVP development.

## Deferred beyond MVP

Broad cross-platform support, additional browsers, multi-computer/multi-user hosting, advanced approval and audit systems, long-running job orchestration, and comprehensive security hardening are post-MVP work unless a concrete dependency requires a small prerequisite.

## Current release work

Continue from the implementation already present on main. Keep CI read-only and deterministic. Resolve all test, lint and release-build failures before declaring a build usable. Complete the MCP protocol review, validate the Worker and local relay with automated tests, publish an Arch release artifact, and keep actual SwayFX/Firefox/AT-SPI and deployed Worker interoperability status explicit. Do not claim production readiness while the documented authorization and target-session release gates remain open.
