# Implementation Roadmap

## Current project status

**Scope:** approved full MVP.  
**Primary branch:** main.  
**Target:** Arch Linux + SwayFX + Wayland + Firefox.  
**Node.js:** 24.x for all repository Node tooling.  
**Release state:** not production-ready; target-session and deployed interoperability checks remain open.

MCPNexus is no longer documentation-only. The main branch contains a shared Rust workspace, local daemon and IPC, CLI, Linux capability engines, Firefox Native Messaging bridge, Cloudflare Worker and Durable Object relay, MCP dispatcher, and Tauri dashboard. The implementation is being completed in vertical slices. A source implementation is not considered runtime-verified merely because it compiles.

All builds, tests, lint and package checks are performed in GitHub Actions. The maintainer's Arch HOME, files, shell, SSH and remote desktop are outside the authorized development environment and must not be accessed. SwayFX, real Firefox profile, tray-host and deployed Cloudflare/MCP client tests are intentionally left for the maintainer's later target-machine validation.

## Milestone 0 — Product and architecture baseline

**Status: Complete**

- Product scope, boundaries and non-goals recorded.
- Cloud AI / local execution split approved.
- User-owned Cloudflare relay architecture documented.
- Shared Rust Core, CLI, Tauri dashboard and local engines defined.
- Initial Arch + SwayFX + Wayland + Firefox target approved.
- Full MVP scope and acceptance criteria approved.

## Milestone 1 — Rust workspace, Core and daemon

**Status: Source implementation complete; latest CI validation required after current changes.**

Implemented:
- Three-crate Cargo workspace: Core, CLI and Tauri dashboard.
- Shared configuration and private user paths.
- Structured JSON logging.
- Daemon lifecycle, Unix socket IPC and request correlation.
- Single-instance detection and graceful signal shutdown.
- Shared Tool Registry, JSON Schemas and runtime capability states.
- Pause/resume state shared by CLI, dashboard and daemon.
- Paused mode rejects local tool invocations and remote tools/call requests with a correlated service-paused error. MCP initialization, tool discovery and relay health remain available.

Acceptance checks:
- Formatting, tests and Clippy pass in CI.
- Headless Core builds without the Tauri/WebKit frontend being required to run it.
- Lifecycle and pause/resume state transitions behave consistently.

Remaining:
- Latest-main CI must be green.
- The maintainer will later validate lifecycle behavior on the target Arch installation.

## Milestone 2 — CLI and headless management

**Status: Source implementation complete; automated verification in progress.**

Implemented command groups include:
- start, daemon, stop, restart, pause, resume and status.
- logs and logs --follow.
- Cloudflare setup, status, deploy and client-token.
- tools list, info, enable, disable and call.
- MCP status and clients.
- config show and edit.
- dashboard launch.
- Firefox Native Messaging host entry point.
- security status, trust and restrict.

Ratatui remains optional and is not required for normal headless operation.

Remaining:
- Complete current CI validation.
- Exercise the commands on the maintainer's real Arch installation after delivery.

## Milestone 3 — Filesystem, terminal, process and system engines

**Status: PTY-backed implementation in source; CI verification pending.**

Implemented:
- Filesystem list/read/write/name search/delete with bounded text operations.
- Linux process listing, inspection and graceful SIGTERM.
- Host/system information, CPU and memory metrics, load averages, systemd service listing and supported service actions.
- One-shot process execution without shell interpolation, with timeout and output limits.
- Managed Linux PTY sessions with real controlling terminals, TTY detection, terminal line discipline, bounded output, session listing, input, process-group termination and window-size changes.
- Session cleanup on daemon shutdown and relay task cancellation before the daemon removes its sockets.

Remaining:
- Pass Rust tests and Clippy on the current main commit.
- Add stress tests for output limits, process-group shutdown and session cleanup.
- Validate interactive shell behavior and resize notifications on the target Arch installation.

## Milestone 4 — SwayFX desktop and accessibility

**Status: Source implementation present; real-session validation pending.**

Implemented:
- Sway IPC window/container tree, inspection, focus and resize.
- Screenshot capture through grim.
- Pointer movement and clicks through ydotool.
- Scroll through the detected ydotool wheel interface.
- Text entry and hotkeys through wtype.
- Runtime capability checks for the current Sway/Wayland environment and helper availability.
- AT-SPI2 availability, bounded tree traversal, element inspection, named actions, focus and text operations.

Important limitations:
- Screenshot capture currently uses grim; it is not a persistent PipeWire/ScreenCast portal session.
- Detecting a helper binary or socket does not prove compositor permission or successful input injection.
- AT-SPI2 availability and useful element interfaces depend on the session bus and applications.

Remaining:
- Run real desktop interaction tests on SwayFX.
- Verify pointer, keyboard, scrolling, screenshot and window controls.
- Verify AT-SPI2 against supported application toolkits and document unavailable interfaces.

## Milestone 5 — Firefox integration

**Status: Source implementation present; real Firefox verification pending.**

Implemented:
- WebExtension source and manifest.
- Native Messaging launcher and host manifest.
- Private Unix-socket bridge to the daemon.
- Correlated request/response lifecycle and connection state.
- Tab list/activate/navigate/close, page text, element click and form filling.

Remaining:
- Verify against the maintainer's real Firefox profile and browser session.
- Produce or document the supported persistent installation/signing process; this repository does not currently ship a Mozilla-signed XPI.
- Verify tab/page behavior across navigation, restricted pages, browser restarts and extension reconnects.

## Milestone 6 — User-owned Cloudflare provisioning and relay

**Status: Source implementation present; deployed account verification pending.**

Implemented:
- Worker and Durable Object relay source.
- MCP HTTP endpoint, public operational health endpoint and authenticated local WebSocket connection.
- Separate MCP-client and daemon-relay credentials.
- Outbound WebSocket bridge from the local daemon.
- Request correlation, concurrent dispatch limits, timeouts, offline handling and reconnect backoff.
- CLI-assisted setup and Wrangler-based deployment in the user's own Cloudflare account.
- Pause handling: remote tool invocation is rejected while the local service is paused.

Remaining:
- Deploy to a real user-owned Cloudflare account.
- Validate reconnect and concurrent request behavior under network interruption.
- Confirm secrets, route configuration and Durable Object migration on a real deployment.

## Milestone 7 — MCP endpoint and remote tool execution

**Status: Dispatcher and Worker path implemented; external client interoperability pending.**

Implemented:
- Modern stateless MCP revision 2026-07-28.
- Legacy initialize compatibility for 2025-11-25 clients.
- Discovery, tools/list, tools/call, request metadata and JSON-RPC validation.
- Schema validation against the shared Tool Registry.
- Text, structured and PNG image result mapping.
- Correlated response and protocol/transport errors.

Remaining:
- Test a real compatible cloud MCP client against a deployed Worker.
- Document client configuration and a verified compatibility matrix.
- Verify end-to-end remote tool calls, offline state, timeout and concurrent calls.

## Milestone 8 — Tauri dashboard and system tray

**Status: Dashboard and tray source implementation present; target WebKit/tray verification pending.**

Implemented:
- Local Tauri 2 dashboard using the same daemon IPC and CLI.
- English-only navigation and content.
- Overview, Desktop Control, Firefox, Terminal, Cloudflare Relay, Connections, MCP Tools, Activity, Logs and Settings.
- Shared Registry search, schema inspection, enable/disable and invocation.
- Cloudflare setup/deploy/status and masked credential boundaries.
- Managed process-session controls and desktop/browser inspection.
- Dark layered liquid-glass visual system: translucent materials, specular highlights, backdrop blur/saturation, SVG displacement/refraction treatment, low-amplitude motion, responsive layout and reduced-motion support.
- Tray actions for Open Dashboard, Pause Service, Resume Service, Restart Service, View Logs and Quit Dashboard.
- Closing the window hides it; quitting the dashboard does not stop the daemon.

Remaining:
- Verify visual rendering, WebKit compatibility, DPI/layout and accessibility in the real target session.
- Verify StatusNotifier/AppIndicator tray interactions on the target SwayFX setup.
- Confirm pause/resume UI state after daemon transitions.

The SVG displacement and backdrop-filter effects degrade to layered translucent surfaces where a WebKit build does not support a particular filter. The exact visual result cannot be certified by syntax or compilation checks alone.

## Milestone 9 — Integration, packaging and production release

**Status: In progress; not complete.**

Implemented:
- Arch PKGBUILD and user service unit.
- Desktop entry, application icon and Firefox Native Messaging installation files.
- GitHub Actions format, Rust test/Clippy, Worker typecheck/tests, JavaScript syntax checks, Arch workspace build and makepkg packaging.
- Immutable PKGBUILD source pinning to the exact workflow commit.
- Arch CI package install, installed-file/CLI verification and package removal smoke-test steps (pending the next workflow result).
- Release artifact and checksum generation after all required CI gates pass.
- Node.js 24.x pinning for the Cloudflare toolchain and Node-24-compatible GitHub Actions.

Remaining release gates:
1. Green full CI for the exact release commit, including Arch package build.
2. Green CI for PTY-backed terminal session tests, including input/output, controlling-TTY detection, resize and cleanup.
3. Automated relay pause/concurrency/disconnect coverage and a deployed end-to-end MCP client test.
4. Real Firefox extension/session validation.
5. Real SwayFX, Wayland input, grim screenshot and AT-SPI2 validation.
6. Tauri WebKit rendering and system tray validation.
7. Review the current single shared MCP client credential and remaining authorization limitations.
8. Verify the automated pacman install/file/CLI/removal smoke test, then validate upgrade and user-service lifecycle flows on the target Arch session.
9. Record hardware/resource observations and publish a versioned Arch release only after the release commit is green.

## Post-MVP

- Additional distributions, compositors, browsers and operating systems.
- Multi-computer and multi-user hosting.
- Long-running jobs and progress streaming.
- Per-client identity, scoped credentials, approvals and audit features beyond the MVP baseline.
- Comprehensive security assessment and additional policy controls.

## Delivery rules

- Work directly on main; do not create or delete branches unless explicitly requested.
- Keep the approved scope intact.
- Keep CLI, dashboard, MCP and local engines on the shared Core and Tool Registry.
- Keep Node tooling at Node.js 24.x.
- Keep all repository documentation in English.
- Do not use the maintainer's HOME, local files, shell, SSH or remote desktop.
- Run automated build, test, lint and packaging validation through GitHub Actions.
- Do not call a feature production-ready until its actual acceptance checks pass.
- Keep target-machine-only checks marked as pending until the maintainer performs them.
