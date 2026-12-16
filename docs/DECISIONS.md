# Architecture Decision Log

This document records accepted product and architecture decisions. Implementation-level decisions should be added when they become concrete.

## ADR-001 — Cloud AI, local execution

**Status: Accepted**

AI reasoning runs in a cloud provider or compatible MCP client. MCPNexus does not run a local language model or autonomous agent.

**Reason:** MCPNexus is a local execution bridge, not another agent framework.

**Consequence:** The Core focuses on tool execution, transport, state and platform integration.

## ADR-002 — User-owned Cloudflare relay

**Status: Accepted**

Each user provisions Worker and Durable Object resources in their own Cloudflare account.

**Reason:** No shared MHDLabs cloud account, central VPS or centrally operated relay should be required.

**Consequence:** Local provisioning and deployment management are product features. Cloudflare is an intermediary and MCP traffic passes through its infrastructure.

## ADR-003 — Outbound local connection

**Status: Accepted**

The local computer initiates and maintains an outbound WebSocket connection to its relay.

**Reason:** This supports computers behind NAT or CGNAT without inbound port forwarding or a public local listener.

**Consequence:** Reconnection, stale-session cleanup and offline behavior are relay requirements.

## ADR-004 — Shared Rust Core

**Status: Accepted**

Lifecycle, configuration, tool registration, dispatch and local engine coordination belong in one shared Rust Core.

**Reason:** CLI, optional TUI and Tauri dashboard must share behavior and state.

**Consequence:** GUI and CLI are clients of the same Core API. Headless execution must not depend on the GUI stack.

## ADR-005 — Tauri dashboard and CLI

**Status: Accepted**

The product includes a local Tauri desktop dashboard with system tray integration and a first-class CLI that works without a graphical environment.

**Reason:** Both graphical management and terminal/headless workflows are part of the approved product.

**Consequence:** Both clients manage the same daemon. Tauri is not a second runtime.

## ADR-006 — Arch Linux and SwayFX first

**Status: Accepted**

The initial implementation target is Arch Linux with SwayFX on Wayland and Firefox.

**Reason:** A focused platform target allows real desktop integration to be validated without premature cross-platform promises.

**Consequence:** Wayland protocol, portal, accessibility and tray availability must be detected and documented. Other platforms are post-MVP.

## ADR-007 — Firefox WebExtension and Native Messaging

**Status: Accepted**

Firefox integration uses a dedicated WebExtension and a local Native Messaging host.

**Reason:** MCPNexus must interact with the user's real Firefox installation and session.

**Consequence:** Extension packaging, registration and connection lifecycle are dedicated implementation work.

## ADR-008 — MVP delivery before advanced hardening

**Status: Accepted**

Core product workflows take priority over advanced security hardening, complex policy systems and elaborate access controls.

**Reason:** Extensive hardening before the core exists would delay validation and delivery of the actual product.

**Consequence:** Preserve basic functional boundaries, but schedule advanced hardening after the MVP's primary flows. Do not let it block ordinary implementation. Immediate issues that directly threaten functionality or data must still be addressed.

## ADR-009 — MIT License

**Status: Accepted**

MCPNexus is distributed under the MIT License. The repository-level LICENSE file contains the license text and identifies MHDLabs as the copyright holder for 2026.

**Reason:** The project should be easy for developers to use, modify, share and build upon.

**Consequence:** Distributions must preserve the copyright and permission notice required by the license.

## ADR-010 — Full MVP scope approved

**Status: Accepted**

The approved MVP includes the shared Rust Core, all documented local engines, CLI/headless operation, Firefox integration, user-owned Cloudflare relay, MCP endpoint, and local Tauri dashboard with system tray. The initial target is Arch Linux + SwayFX + Wayland + Firefox.

**Reason:** The product should be delivered as a complete local computer-control system rather than stopping at a narrow connectivity prototype.

**Consequence:** All listed components remain in the MVP roadmap. Delivery is phased to preserve a working foundation and avoid duplicate implementations. Approval of scope does not mean the features are already implemented.

## ADR-011 — Initial Core IPC and workspace baseline

**Status: Accepted for the initial Linux implementation**

The first implementation uses a two-crate Cargo workspace (`mcpnexus-core` and `mhd-mcp`) and newline-delimited JSON request/response messages over a per-user Unix domain socket. The daemon owns runtime state; CLI commands are IPC clients. Request IDs are echoed and checked by clients.

**Reason:** This keeps the headless runtime independent of Tauri and provides a small local management contract that can later be consumed by the dashboard.

**Consequence:** The IPC contract is an internal MVP interface and may evolve before external stability guarantees. The current implementation is Linux-specific by design and still requires build/runtime verification.

## ADR-012 — MCP protocol compatibility baseline

**Status: Accepted**

The MCP endpoint will implement the modern stateless protocol revision `2026-07-28` as its primary wire format, including `server/discover`, per-request protocol metadata, Streamable HTTP routing headers, `tools/list` and `tools/call`. It will also retain the `2025-11-25` handshake-era `initialize` flow for compatible clients that have not migrated.

**Reason:** The current MCP specification removes the initialization handshake in the modern revision, but the approved product requirements explicitly include initialization and cloud-client compatibility. Supporting both eras avoids treating an older client as the normative baseline.

**Compatibility references:** [MCP 2026-07-28 specification](https://modelcontextprotocol.io/specification/2026-07-28) and [protocol version/era guidance](https://ts.sdk.modelcontextprotocol.io/v2/protocol-versions).

**Consequence:** The modern HTTP path is stateless and must validate the `MCP-Protocol-Version`, `Mcp-Method` and relevant `Mcp-Name` headers against the JSON-RPC envelope. Legacy initialization is isolated as a compatibility path. The endpoint must be tested with real MCP clients from both eras before being called compatible.

## Open implementation decisions

Resolve these when the corresponding phase begins; do not freeze details prematurely:

- Final executable name; mhd-mcp remains provisional.
- Exact Rust workspace/crate layout.
- Local IPC protocol and daemon supervision.
- Worker and Durable Object resource layout.
- WebSocket framing, reconnect strategy and concurrency limits.
- Exact MCP protocol revision and client compatibility matrix.
- JSON Schemas for each tool.
- Tauri frontend stack and component choices.
- SwayFX support matrix for input protocols and screen capture.
- Firefox extension packaging and installation approach.
- Arch package format and release workflow.


## ADR-013 — Shared daemon pause/resume

**Status: Accepted**

The daemon exposes pause and resume through the same local IPC used by the CLI and Tauri dashboard. While paused, local ToolCall requests and remote MCP tools/call requests are rejected; management, status and relay health remain available.

**Reason:** Users need a reversible service-control action that stops computer operations without disconnecting the management plane or requiring a daemon restart.

**Consequence:** Pause is daemon state, not a UI-only switch. The CLI, dashboard and relay must all reflect the same state and return an explicit paused error for tool calls.
