# Architecture Decision Log

This document records the current product and architecture decisions. It is intentionally concise; implementation-level decisions may be added as separate records when the codebase exists.

## ADR-001 — Cloud AI, local execution

**Status: Accepted**

AI reasoning runs in a cloud provider or compatible MCP client. MCPNexus does not run a local AI model or autonomous agent.

**Reason:** The product is a local execution bridge, not another agent framework. This keeps model/provider concerns outside the local runtime.

**Consequence:** The Core focuses on tool execution, transport, state, and platform integration.

## ADR-002 — User-owned Cloudflare relay

**Status: Accepted**

Each user provisions the Worker and Durable Object resources in their own Cloudflare account.

**Reason:** The project should not require a shared MHDLabs cloud account, central VPS, or centrally operated relay.

**Consequence:** Local provisioning and deployment management are part of the product. Cloudflare is an intermediary and MCP traffic passes through its infrastructure.

## ADR-003 — Outbound local connection

**Status: Accepted**

The local computer initiates and maintains an outbound WebSocket connection to its relay.

**Reason:** This supports computers behind NAT or CGNAT without requiring inbound port forwarding or a public local listener.

**Consequence:** Reconnection, stale-session cleanup, and offline behavior are core relay requirements.

## ADR-004 — Rust shared Core

**Status: Accepted**

Core lifecycle, tool registration, configuration, dispatch, and local engine coordination belong in a shared Rust Core.

**Reason:** The CLI and Tauri dashboard need the same behavior and state without duplicate implementations.

**Consequence:** Tauri is a presentation and management client. Headless execution must not depend on the GUI stack.

## ADR-005 — Tauri dashboard and CLI

**Status: Accepted**

The product will provide a local Tauri desktop dashboard with tray integration and a CLI that can work without a graphical environment.

**Reason:** GUI management is convenient, but server/headless operation and terminal workflows must remain possible.

**Consequence:** Both clients connect to the same daemon/Core API. The exact local IPC mechanism remains open.

## ADR-006 — Arch Linux and SwayFX first

**Status: Accepted**

The first implementation target is Arch Linux with SwayFX on Wayland.

**Reason:** A focused platform target allows real desktop integration to be validated without promising broad compatibility prematurely.

**Consequence:** Wayland protocol availability and portal behavior must be detected and documented. Other compositors and operating systems are deferred.

## ADR-007 — Firefox through WebExtension and Native Messaging

**Status: Accepted**

The browser integration will use a Firefox WebExtension and a local Native Messaging host.

**Reason:** The intended behavior is to interact with the user's actual Firefox installation and session.

**Consequence:** Extension packaging, registration, permissions, and connection lifecycle need dedicated implementation work.

## ADR-008 — MVP capability delivery before advanced hardening

**Status: Accepted**

The project prioritizes implementing its core product workflows before advanced security hardening, complex policy systems, or elaborate access controls.

**Reason:** The repository is at the initial product stage; extensive hardening work before the core exists would delay validation of the actual product.

**Consequence:** Basic functional boundaries remain part of the design, but advanced hardening is planned after the MVP's main flows work. This does not justify misleading security claims or ignoring an immediate issue that would directly break the product or cause data loss.

## ADR-009 — MIT License

**Status: Accepted**

MCPNexus is distributed under the MIT License. The repository-level `LICENSE` file contains the full license text and identifies MHDLabs as the copyright holder for 2026.

**Reason:** The project is intended to be easy for developers to use, modify, share, and build upon.

**Consequence:** Contributions and distributions must preserve the copyright and permission notice as required by the MIT License.

## Open decisions

The following items are not yet finalized:

- Final executable name; mhd-mcp is only a provisional CLI name.
- Exact local IPC protocol and daemon supervision strategy.
- Final Rust crate/workspace layout.
- Exact Worker/DO resource names and deployment packaging.
- WebSocket message framing and reconnect policy.
- Request timeout and concurrency limits.
- Exact JSON Schemas for each MCP tool.
- Final Tauri frontend stack and visual component library.
- SwayFX support matrix for virtual pointer and keyboard protocols.
- ScreenCast portal session lifecycle.
- Release packaging format.

Resolve open decisions when the corresponding roadmap phase begins. Avoid prematurely freezing details that require a small implementation spike.
