# Project Overview

## 1. Purpose

MCPNexus is a local computer-control runtime that exposes a user's own computer to cloud-based AI agents through the Model Context Protocol (MCP).

The cloud agent performs reasoning and decides which tools to call. MCPNexus receives those requests, executes the corresponding actions on the user's machine, and returns structured results. MCPNexus does not include or run a local language model.

The product is intended to make a normal personal computer available as an MCP tool environment without requiring a public inbound port, a rented VPS, or a centrally hosted MHDLabs relay.

## 2. The problem

Cloud AI agents often need access to the user's real working environment: the open desktop session, an authenticated browser, local files, a terminal, running processes, and system state.

A cloud-only tool cannot directly see these resources. A local runtime can, but exposing it safely and reliably across NAT and changing networks is difficult.

MCPNexus is designed to bridge this gap:

- Execute actions locally.
- Use MCP as the client-facing tool protocol.
- Use a user-owned Cloudflare deployment as the remote connectivity layer.
- Keep the local runtime and cloud agent independent from specific AI vendors.

## 3. Product goals

### Primary goals

1. Provide one local runtime for computer, browser, file, terminal, process, and system tools.
2. Expose those tools through a standard MCP interface.
3. Reach the runtime through an outbound connection from the user's machine.
4. Support a CLI and headless daemon from the beginning of implementation.
5. Provide a Tauri dashboard with system tray integration without creating a second execution engine.
6. Start with Arch Linux, SwayFX, Wayland, and Firefox.

### Quality goals

- Lightweight resource usage.
- Clear separation between presentation, transport, tool definitions, and platform engines.
- Observable state through logs, status commands, and dashboard sections.
- Honest capability reporting when a platform feature is unavailable.
- A simple setup and deployment flow.

## 4. What MCPNexus is not

MCPNexus is not:

- An AI assistant, model, agent planner, or prompt orchestration framework.
- A browser replacement or a headless-only browser automation product.
- A hosted remote desktop service.
- A central MHDLabs cloud service.
- A general-purpose multi-tenant relay platform.
- A promise of universal Wayland, Linux, or cross-platform input support.
- A security-policy framework for enterprise fleet management.

## 5. Main user workflow

1. The user installs or runs MCPNexus on their own computer.
2. The user configures their Cloudflare account connection.
3. MCPNexus provisions the user's Worker and Durable Object relay resources.
4. The local runtime starts and establishes an outbound WebSocket connection to the relay.
5. The user configures a compatible cloud MCP client with the MCP endpoint.
6. The cloud agent discovers the available tools and invokes them as needed.
7. MCPNexus executes a tool through a local engine and returns its result.
8. The user manages the service, tools, connections, and logs from the dashboard or CLI.

The exact onboarding and client-configuration UX remains an implementation task.

## 6. Initial users and environments

The first target is a technically comfortable Linux user who wants an AI service running remotely to interact with their own desktop and system.

Initial platform target:

- Distribution: Arch Linux.
- Desktop/compositor: SwayFX on Wayland.
- Browser: Firefox.
- Local runtime: Rust.
- Desktop management UI: Tauri 2.
- CLI: Clap-based command interface.
- Optional terminal UI: Ratatui, only if it provides clear value without bloating the base CLI.

Other distributions, compositors, browsers, and operating systems may be considered after the initial workflow is stable.

## 7. MVP scope

The MVP should prove one complete path:

**Cloud MCP client → user-owned relay → local runtime → real local tool → response to the client.**

The minimum useful vertical slice includes:

- A running local core daemon.
- Basic CLI lifecycle and status commands.
- A shared tool registry and stable tool schemas.
- A small but useful set of local tools.
- Cloudflare Worker and Durable Object provisioning.
- A persistent outbound bridge connection.
- An MCP Streamable HTTP endpoint.
- Request/response correlation and understandable error handling.
- End-to-end verification with a real MCP client.

The full product roadmap expands this foundation to desktop control, Firefox, system tools, and the Tauri dashboard.

## 8. Deferred scope

The following are intentionally deferred beyond the initial MVP unless a concrete implementation dependency makes one necessary:

- Broad support for multiple operating systems and desktop environments.
- Browser integrations beyond Firefox.
- Multiple local computers attached to one relay.
- Multi-user hosting and organization management.
- Complex role-based permission systems.
- Advanced audit, policy, and approval workflows.
- Sophisticated security hardening and compliance features.
- A local AI model or agent runtime.
- A public hosted relay operated by MHDLabs.

## 9. Success criteria

The project should not be considered MVP-complete merely because the UI opens or the Worker deploys. The MVP is complete when a compatible cloud MCP client can discover and invoke a documented local tool through the user's relay, receive the real result, and observe a useful error when the local bridge or target capability is unavailable.

Additional acceptance criteria are defined phase by phase in the [roadmap](ROADMAP.md).
