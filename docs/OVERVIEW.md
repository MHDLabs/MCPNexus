# Project Overview

## 1. Purpose

MCPNexus is a local computer-control runtime that exposes a user's own computer to cloud-based AI agents through the Model Context Protocol (MCP).

The cloud agent performs reasoning and decides which tools to call. MCPNexus receives requests, executes actions on the user's machine, and returns structured results. It does not include or run a local language model or autonomous agent.

The product makes a personal computer available as an MCP tool environment without requiring a public inbound port, rented VPS, or centrally hosted MHDLabs relay.

## 2. Product goals

The approved MVP includes:

1. One shared Rust runtime for desktop, browser, filesystem, terminal, process and system capabilities.
2. A standards-based MCP interface for compatible cloud clients.
3. A user-owned Cloudflare relay reached through an outbound local connection.
4. A first-class CLI and headless daemon.
5. A local Tauri 2 dashboard with system tray.
6. Firefox integration with the user's real browser session.
7. An Arch Linux + SwayFX + Wayland first implementation target.

Quality goals:

- Lightweight resource usage suitable for modest hardware.
- Clear separation between presentation, transport, tool definitions and platform engines.
- One source of truth for runtime state and tool schemas.
- Observable state through logs, status commands and dashboard sections.
- Honest capability reporting when a platform feature is unavailable.
- A repeatable setup, deployment and update flow.

## 3. Product interfaces

All interfaces use the same Rust Core:

- **MCP endpoint:** remote tool discovery and invocation by compatible cloud AI clients.
- **CLI:** setup, lifecycle, status, logs, configuration, tools, relay and MCP management.
- **Optional TUI:** terminal-based interactive status and log browsing, without becoming a required dependency.
- **Tauri dashboard:** local graphical management, system tray and settings.

The CLI and dashboard must not contain separate implementations of tool execution or application state.

## 4. Local capability engines

- **Desktop:** Sway IPC, window operations, screen capture, pointer and keyboard input where supported.
- **Accessibility:** AT-SPI2 tree inspection and semantic interaction where applications expose usable accessibility interfaces.
- **Firefox:** WebExtension and Native Messaging host connected to the real user browser session.
- **Filesystem:** listing, reading, writing, searching and deleting files.
- **Terminal:** one-shot command execution and managed interactive sessions.
- **Processes:** process inspection and lifecycle operations.
- **System:** host information, resource metrics, service inspection and supported service actions.

Platform-dependent features must be detected at runtime. Unsupported Wayland protocols, portals or application accessibility features must produce clear unavailable states rather than false success.

## 5. Cloud connectivity

Each user provisions a Worker and Durable Object in their own Cloudflare account. The Worker exposes the MCP Streamable HTTP endpoint. The Durable Object coordinates relay state and the local bridge connection. The local daemon initiates an outbound WebSocket connection.

This avoids inbound port forwarding, a public local listener and a central MHDLabs VPS. Cloudflare is an intermediary and MCP traffic passes through its infrastructure.

## 6. Main user workflow

1. Install or run MCPNexus on the local Arch Linux system.
2. Configure the user's Cloudflare account for relay provisioning.
3. Provision and deploy the Worker and Durable Object.
4. Start the local daemon and establish its outbound WebSocket connection.
5. Configure a compatible cloud MCP client with the endpoint.
6. Let the client discover the tools available on the local runtime.
7. The cloud agent invokes tools; the Core dispatches them to local engines.
8. The user manages the same runtime through the CLI or Tauri dashboard.

The exact onboarding and client-configuration UX is an implementation task.

## 7. Initial platform

- Distribution: Arch Linux.
- Desktop/compositor: SwayFX on Wayland.
- Browser: Firefox.
- Local runtime: Rust and Tokio.
- Desktop management UI: Tauri 2.
- CLI: Clap-based.
- Optional TUI: Ratatui if it provides value without bloating the base CLI.

Other distributions, compositors, browsers and operating systems are outside the initial platform commitment and may be considered after the first release.

## 8. Scope boundaries

MCPNexus is not:

- An AI assistant, model, agent planner or prompt orchestration framework.
- A browser replacement or a headless-only browser automation product.
- A hosted remote desktop service.
- A central MHDLabs cloud service.
- A general-purpose multi-tenant relay platform.
- A promise of universal Wayland, Linux or cross-platform input support.
- An enterprise fleet policy and compliance framework.

Post-MVP work includes broad cross-platform support, additional browsers, multi-computer/multi-user hosting, advanced policy and approval workflows, long-running job orchestration, and comprehensive security hardening.

## 9. MVP completion criteria

The MVP is complete only when:

- The local daemon and CLI work without a graphical session.
- The documented local engines perform real operations on the target platform.
- Firefox integration operates on the user's actual browser session.
- The user can provision and use their own Cloudflare relay.
- A compatible cloud MCP client can discover and invoke local tools through the relay.
- Concurrent requests, disconnects, timeouts and unavailable engines return useful results or errors.
- The Tauri dashboard and tray manage the same daemon and state as the CLI.
- Arch-focused installation, setup, upgrade and removal are documented.
- Relevant tests and platform limitations are reported accurately.

See the [Implementation Plan](IMPLEMENTATION-PLAN.md) and [Roadmap](ROADMAP.md) for phase details and acceptance criteria.
