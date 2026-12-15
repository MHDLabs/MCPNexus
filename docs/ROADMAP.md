# Implementation Roadmap

## Approved scope and current status

**Product scope: Approved. Target platform: Arch Linux + SwayFX + Wayland + Firefox. Implementation status: Not started.**

The full product scope is approved, including the Rust Core, all local engines, CLI/headless operation, Firefox integration, user-owned Cloudflare relay, MCP endpoint, and Tauri dashboard with system tray. Milestone statuses below describe implementation progress, not approval status.

The goal is to deliver the complete product in coherent vertical slices. The dashboard is part of the MVP; it follows the Core management API so that the GUI and CLI share one runtime rather than implementing behavior twice.

## Milestone 0 — Product and architecture baseline

**Status: Completed (documentation and approval)**

- Define product purpose, boundaries and non-goals.
- Record the cloud AI / local execution split.
- Define user-owned Cloudflare relay architecture.
- Define shared Rust Core, CLI, Tauri dashboard and local engine responsibilities.
- Catalogue capabilities and MCP tool groups.
- Confirm the initial target platform and full MVP scope.

Exit criteria: product scope, architecture, decisions and implementation sequence are documented.

## Milestone 1 — Rust workspace, Core and daemon foundation

**Status: In progress — initial source committed; build/test verification pending.**

Implemented in source: workspace and crate boundaries, shared configuration, JSON structured logging, daemon/socket lifecycle foundation, JSON-lines local IPC, initial Tool Registry and capability states. The connected Arch development device is currently offline. GitHub Actions has passed formatting, workspace tests and Clippy on Ubuntu; target-specific Arch/SwayFX runtime verification remains pending.

- Establish a lightweight Rust workspace and crate/module boundaries.
- Define shared configuration, state, errors and structured logging.
- Implement daemon lifecycle, graceful shutdown and single-instance behavior.
- Implement local IPC for CLI and dashboard clients.
- Implement the shared Tool Registry and tool schema model.
- Add capability discovery and component health reporting.
- Keep the headless Core independent from Tauri and WebKit.

Exit criteria:
- Daemon starts, reports state and shuts down predictably.
- A second client attaches to the existing Core instead of starting a duplicate.
- Tool metadata and availability come from one registry.
- Core builds and runs without a graphical session.

## Milestone 2 — CLI, headless management and optional TUI

**Status: In progress — lifecycle, config, logs and initial tool management/call commands are implemented. Cloudflare, MCP and dashboard commands remain placeholders.**

- Implement lifecycle, status, logs, configuration and tool commands.
- Add Cloudflare and MCP management command groups as their backends become available.
- Support foreground daemon operation for service managers and headless hosts.
- Add optional Ratatui TUI only if it remains lightweight and useful.
- Ensure GUI-specific dependencies are not pulled into the headless build.

Exit criteria: the product can be installed and managed meaningfully from a terminal without Tauri.

## Milestone 3 — Local system and filesystem engines

**Status: In progress — initial Linux system, filesystem, process and terminal engines are implemented; target-host verification pending.**

Implemented: host/system resource information, systemd service listing/actions, filesystem list/read/write/name search/delete, Linux process list/inspection/SIGTERM, one-shot commands and managed interactive terminal sessions. File text and terminal session output are capped at 1 MiB. GitHub Actions format/tests/Clippy pass on Ubuntu; the Arch/SwayFX runtime remains unverified.

- Implement host information and resource usage.
- Implement filesystem listing, reading, writing, searching and deletion.
- Implement process inspection and lifecycle operations.
- Implement service inspection and supported actions.
- Implement one-shot command execution and managed terminal sessions.
- Define bounded outputs, timeouts, exit status and session lifecycle.

Exit criteria: the Core can invoke and return real system, filesystem, process and terminal results with stable errors.

## Milestone 4 — SwayFX desktop and accessibility engines

**Status: In progress — initial Sway IPC and helper-backed desktop subset implemented; target session verification pending.**

Implemented in source: Sway IPC framing, tree/window listing and inspection, focus/resize commands, grim PNG capture, ydotool pointer movement/clicks, and wtype text/hotkey helpers. Capability reporting checks the current Sway socket and helper presence. Scroll support and AT-SPI2 integration are not implemented yet; helper presence does not guarantee runtime permissions.

- Integrate Sway IPC for window listing, inspection, focus and supported management.
- Implement single screenshot capture using the available PipeWire/ScreenCast portal path.
- Implement pointer and keyboard input using protocols actually supported by the target compositor/session.
- Integrate AT-SPI2 for accessibility tree inspection and semantic actions where applications expose them.
- Detect unavailable protocols and dependencies at runtime.
- Keep screenshot and input operations independent so a missing capability does not disable unrelated tools.

Exit criteria: supported desktop operations work on the target SwayFX session and unsupported operations return clear capability errors.

## Milestone 5 — Firefox integration

**Status: Planned**

- Build the Firefox WebExtension and Rust Native Messaging host.
- Define and test the extension/native-host message contract.
- Connect to the user's actual Firefox profile/session.
- Implement browser status, tab listing, tab switching and navigation.
- Implement page inspection, element interaction and form filling incrementally.
- Document installation, registration and troubleshooting.

Exit criteria: MCPNexus can detect the real Firefox connection and operate the user's active browser session.

## Milestone 6 — Cloudflare provisioning and relay bridge

**Status: Planned**

- Implement local Cloudflare account configuration and resource provisioning.
- Create/update the user's Worker and Durable Object.
- Deploy the Worker endpoint and report its URL.
- Implement the local outbound WebSocket bridge.
- Implement request IDs, correlation, concurrent pending calls and timeouts.
- Handle disconnects, reconnects, stale requests and offline state.
- Expose deployment and relay state through Core and CLI.

Exit criteria: the user's local daemon connects to resources in their own Cloudflare account without inbound port forwarding or a central VPS.

## Milestone 7 — MCP endpoint and complete remote tool path

**Status: Planned**

- Implement the Worker MCP Streamable HTTP endpoint against a pinned protocol revision.
- Implement initialization, tool discovery, tool calls and protocol errors.
- Route calls through the Durable Object to the local bridge.
- Dispatch through the same local Tool Registry used by CLI and dashboard.
- Return text, structured data and image results where appropriate.
- Verify with at least one real compatible MCP client and a documented compatibility matrix.

Exit criteria: a cloud MCP client can discover and invoke real local tools through the user's relay and receive correct results and useful offline/error responses.

## Milestone 8 — Tauri dashboard and system tray

**Status: Planned**

- Build a lightweight Tauri 2 local desktop application.
- Connect it to the existing Core management IPC/API.
- Implement Overview, Cloudflare, Desktop, Firefox, Terminal, MCP Tools, Connections, Logs/Activity and Settings.
- Implement tray menu actions: Open Dashboard, Pause/Resume, Restart, View Logs and Quit.
- Keep the daemon alive when the window is hidden or closed to tray.
- Add optional user-session startup.
- Verify tray behavior with a compatible StatusNotifier host on SwayFX.

Exit criteria: GUI and CLI show consistent state and manage the same daemon; hiding the window does not stop the service.

## Milestone 9 — Integration, packaging and MVP release

**Status: Planned**

- Complete integration between every approved component.
- Verify install, first-run setup, update, restart and uninstall flows.
- Verify reconnect and recovery behavior.
- Test the full cloud-client → relay → local engine → response path.
- Measure resource usage on modest hardware.
- Prepare Arch-focused packaging and release documentation.
- Record remaining limitations and post-MVP work.

Exit criteria: the complete approved MVP is usable on the target platform, documented, packaged and tested against its acceptance criteria.

## Post-MVP

- Additional distributions, compositors, browsers and operating systems.
- Multi-computer and multi-user scenarios.
- Long-running jobs, progress streaming and advanced session recovery.
- Advanced policy, approval, audit and security-hardening features.
- Expanded diagnostics and usage analytics.

## Cross-phase rules

- Keep main as the primary integration branch unless explicitly changed.
- Prefer complete vertical slices over disconnected scaffolding.
- Do not ask for confirmation between ordinary implementation steps once the implementation task is authorized.
- Do not mark a feature implemented until code and relevant tests exist.
- Run builds and tests in the development environment; do not delegate routine local testing to the user.
- Keep the application lightweight for the initial target hardware.
- Update documentation alongside implementation.
- Advanced hardening must not become a blocker for delivering the approved MVP; address immediate issues that would directly break functionality or cause data loss.
