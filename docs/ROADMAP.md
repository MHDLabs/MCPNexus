# Implementation Roadmap

## Status

This roadmap describes the intended implementation sequence. All milestones are **Planned** at the time this document was written. It is not a claim that implementation or testing has already happened.

The roadmap prioritizes a working local runtime and a complete MCP request path before polishing secondary interfaces or expanding platform support.

## Milestone 0 — Product and architecture baseline

**Status: Documentation completed**

Scope:

- Define product purpose and non-goals.
- Record the cloud/local execution split.
- Define the Cloudflare BYO-account relay direction.
- Define Rust Core, CLI, Tauri dashboard, and local engine boundaries.
- Catalogue planned tools.
- Define implementation phases and acceptance criteria.

Exit criteria:

- The product scope is documented.
- Architecture and major decisions are recorded.
- Planned features are clearly distinguished from implemented features.

## Milestone 1 — Rust Core and CLI foundation

**Status: Planned**

Scope:

- Establish the Rust Core crate/module boundaries.
- Define configuration and local state models.
- Define daemon lifecycle and single-instance behavior.
- Define the local IPC interface used by CLI and dashboard.
- Implement a shared Tool Registry model and tool schema representation.
- Establish structured logging and status reporting.
- Create the first CLI commands for start, stop, restart, status, and logs.
- Ensure the daemon and CLI work without Tauri.

Exit criteria:

- The daemon can start and stop predictably.
- The CLI can inspect and manage the daemon.
- A second GUI client can connect without creating a duplicate Core instance.
- Tool definitions can be listed and inspected from the same registry used by execution.
- Headless operation does not require WebKit, Tauri, or a graphical session.

## Milestone 2 — Initial local engines

**Status: Planned**

Scope:

- Implement system information and resource reporting.
- Implement the first filesystem operations.
- Integrate Sway IPC for window listing and focus where supported.
- Investigate and implement a reliable single screenshot flow through PipeWire/ScreenCast portal.
- Validate pointer and keyboard input support on the target SwayFX session.
- Add capability detection and clear unavailable states.
- Add local engine tests and integration checks.

Exit criteria:

- The Core can invoke real local tools and return structured results.
- At least one desktop capability works on the target SwayFX environment.
- Unsupported platform capabilities are reported honestly.
- Engine failures do not crash the daemon or corrupt request state.

## Milestone 3 — Firefox integration

**Status: Planned**

Scope:

- Define the WebExtension/native-host message contract.
- Package or install the Firefox extension.
- Register the Native Messaging host.
- Connect the extension to the local Core.
- Implement browser connection state and tab listing.
- Add tab navigation and basic page inspection.
- Add element interaction and form operations incrementally.

Exit criteria:

- MCPNexus can detect whether the extension and native host are connected.
- It can inspect and operate the user's real Firefox session.
- Browser failures are isolated from the rest of the Core.
- The extension and native host have documented installation and troubleshooting steps.

## Milestone 4 — Cloudflare provisioning and local bridge

**Status: Planned**

Scope:

- Define the Cloudflare resource layout.
- Implement local account/token configuration for provisioning.
- Create or update the Worker and Durable Object resources.
- Deploy the Worker endpoint.
- Implement the outbound WebSocket bridge.
- Track connection lifecycle and reconnect after recoverable failures.
- Expose deployment and relay status to the CLI.

Exit criteria:

- A user can provision the relay in their own Cloudflare account.
- The local daemon can connect outbound to the relay.
- The relay can distinguish connected and disconnected local runtimes.
- No inbound port forwarding or central MHDLabs VPS is required.

## Milestone 5 — MCP endpoint and end-to-end tool calls

**Status: Planned**

Scope:

- Implement the Worker-facing MCP Streamable HTTP endpoint.
- Implement MCP initialization and tool discovery.
- Connect MCP tool calls to the Durable Object relay.
- Correlate multiple in-flight requests and responses.
- Dispatch to the local Tool Registry.
- Return structured results and stable errors.
- Test with at least one real compatible MCP client.
- Document client configuration.

Exit criteria:

- A cloud MCP client can connect to the user's endpoint.
- It can discover the actual tools available on the local runtime.
- It can invoke a local tool and receive its real result.
- Disconnected, unavailable, invalid, and timed-out states return understandable errors.
- The complete cloud-to-local-to-cloud path is repeatably testable.

This is the central MVP proof point.

## Milestone 6 — Tauri dashboard and system tray

**Status: Planned**

Scope:

- Build a lightweight Tauri 2 local management app.
- Connect the frontend to the existing daemon API.
- Add overview, Cloudflare, desktop, Firefox, tool, connection, log, and settings views.
- Add a Sway-compatible system tray experience.
- Keep the daemon running when the dashboard window is hidden or closed to tray.
- Add explicit pause, resume, restart, and quit actions.
- Add optional startup integration.

Exit criteria:

- The dashboard displays the same state as the CLI.
- Closing the window does not unexpectedly stop the daemon.
- Tray actions operate on the existing daemon.
- The app remains usable on the target SwayFX setup with an appropriate StatusNotifier host.
- GUI code does not become a second implementation of Core logic.

## Milestone 7 — Product integration and release preparation

**Status: Planned**

Scope:

- Complete the documented MVP tool set selected for release.
- Verify setup, upgrade, restart, and uninstall flows.
- Verify relay recovery after network interruptions.
- Verify daemon behavior across login/session lifecycle.
- Measure resource usage on modest hardware.
- Improve error messages and troubleshooting docs.
- Prepare Arch-focused packaging and release documentation.
- Review remaining hardening work for the next version.

Exit criteria:

- Installation and first-run setup are documented and repeatable.
- Core workflows pass integration testing.
- Known limitations are documented.
- The release does not claim unsupported platforms or unimplemented tools.

## Post-MVP

Potential follow-up work:

- More Wayland compositors and desktop environments.
- Additional Linux distributions and operating systems.
- More browsers.
- Improved live screen interaction.
- Longer-running operations and progress updates.
- More complete session recovery and observability.
- Advanced policy, approval, and audit features.
- Security hardening and broader deployment options.

These items should be prioritized from real user needs after the MVP is complete.

## Cross-phase rules

- Keep the main branch as the primary integration branch unless the maintainers decide otherwise.
- Prefer complete vertical slices over large disconnected subsystems.
- Do not build a feature only in the dashboard; expose its state and behavior through the Core/CLI where appropriate.
- Every milestone must update the documentation to match what was actually implemented.
- Do not mark a feature implemented until its acceptance criteria have been tested.
