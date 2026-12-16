# MCPNexus

> A local computer-control infrastructure for cloud AI agents, built around the Model Context Protocol (MCP).

MCPNexus connects cloud-based AI agents to a user's real computer. AI reasoning stays in the cloud; desktop, browser, filesystem, terminal, and system operations execute locally through a shared Rust runtime.

**The AI stays in the cloud. The computer stays yours.**

## Project status

**Approved MVP — implementation and release validation in progress.**

The shared Rust Core, daemon/IPC, Tool Registry, CLI, Linux capability engines, Sway integration, Cloudflare Worker/relay bridge, MCP JSON-RPC dispatcher and Tauri 2 dashboard are implemented in source. The dashboard is English-only and has a redesigned liquid-glass interface with responsive navigation, refraction highlights, Activity/Connections views, and daemon-backed Pause/Resume tray actions. It shares the daemon's IPC and registry, and supports tool management, Cloudflare setup/deploy/status, logs and configuration. GitHub Actions is configured to check Rust formatting/tests/Clippy, Worker type safety and request tests, then run full workspace checks and a real PKGBUILD build in an Arch container. Release artifacts are accepted only after the complete workflow is green. The Firefox WebExtension/Native Messaging bridge, AT-SPI2 semantic tools and ydotool scrolling path are implemented and covered by protocol/unit, compile and JavaScript syntax checks. Remote-control mutation tools are restricted by default; enabling trusted mode requires explicit local confirmation. The actual SwayFX desktop/tray session, a real Firefox session, a PTY-backed terminal workflow, and a deployed end-to-end Cloudflare/MCP client workflow are not yet verified. These target-machine checks are intentionally reserved for the maintainer; automated build and test validation runs in GitHub Actions only. Separate daemon and MCP-client credentials are now used by the relay. Per-client identity/revocation, per-tool authorization, full PTY support and target-session accessibility verification remain release-gate work.

## Product direction

MCPNexus is a provider-agnostic local computer-control runtime with three interfaces to one shared execution core:

- **MCP:** exposes local capabilities to compatible cloud AI clients.
- **CLI / optional TUI:** manages the daemon and works without a graphical session.
- **Tauri dashboard:** provides local graphical management and system-tray controls.

The application does not run a local AI model or autonomous agent.

## High-level architecture

1. A cloud MCP client sends requests to the user's Worker over MCP Streamable HTTP.
2. The Worker forwards relay traffic to a Durable Object.
3. The local MCPNexus daemon maintains an outbound WebSocket connection to the user's relay.
4. The local Rust Core correlates requests and dispatches them through a shared Tool Registry.
5. Local engines execute the requested operation and return structured results through the relay.

Each user provisions the required Cloudflare resources in their own account. There is no shared MHDLabs Cloudflare account or central VPS. Cloudflare is an intermediary and MCP traffic passes through its infrastructure.

## Approved initial platform

**Arch Linux + SwayFX + Wayland + Firefox.**

The first release targets this environment. The implementation must detect actual compositor, portal, accessibility, and tray capabilities and report unavailable features honestly. Broad cross-platform support is not part of the initial release commitment.

## Product scope

| Area | Planned capabilities |
| --- | --- |
| Rust Core | Daemon lifecycle, configuration, IPC, tool registry, dispatch and shared state |
| Desktop | Screenshots, pointer, keyboard, window inspection and supported window control |
| Accessibility | UI tree inspection and semantic interaction where available |
| Firefox | Real browser session, tabs, navigation, page inspection, element interaction and forms |
| Files | Listing, reading, writing, searching and deleting files |
| Terminal | One-shot commands and managed interactive sessions |
| Processes | Process inspection and lifecycle actions |
| System | Host information, resource usage and service inspection/actions |
| Cloudflare | User-owned Worker/ Durable Object provisioning, deployment and relay status |
| MCP | Streamable HTTP endpoint, tool discovery, invocation and structured results |
| CLI / TUI | Lifecycle, configuration, tools, relay, MCP, logs and headless operation |
| Dashboard | Local Tauri management app, tray, overview, tools, connections, logs and settings |

The full approved scope and delivery criteria are in [Implementation Plan](docs/IMPLEMENTATION-PLAN.md) and [Roadmap](docs/ROADMAP.md).

## Architecture principles

- Keep AI reasoning outside the local runtime.
- Execute computer and system operations on the user's own machine.
- Use one Rust Core for the daemon, CLI, optional TUI and Tauri dashboard.
- Keep the headless runtime independent of Tauri, WebKit and a graphical session.
- Use MCP and small replaceable components rather than provider-specific agent APIs.
- Prioritize delivery of the complete MVP workflows before advanced security hardening.
- Distinguish planned, implemented, tested and platform-dependent capabilities honestly.

## Documentation

- [Project overview](docs/OVERVIEW.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Implementation plan](docs/IMPLEMENTATION-PLAN.md)
- [Cloudflare relay](docs/CLOUD-RELAY.md)
- [Features](docs/FEATURES.md)
- [MCP tool catalogue](docs/MCP-TOOLS.md)
- [Technical references](docs/REFERENCES.md)
- [Roadmap](docs/ROADMAP.md)
- [CLI](docs/CLI.md)
- [Dashboard](docs/DASHBOARD.md)
- [Firefox Integration](docs/FIREFOX.md)
- [Platform](docs/PLATFORM.md)
- [Development](docs/DEVELOPMENT.md)
- [Arch Packaging](docs/ARCH-PACKAGING.md)
- [Security and Production Readiness](docs/SECURITY.md)
- [Architecture decisions](docs/DECISIONS.md)
- [Contributing](CONTRIBUTING.md)

## Development runtime

All Node.js tooling in this repository uses Node.js **24.x**. The pinned version is recorded in `.nvmrc` and `.node-version`; the Cloudflare package rejects other major versions through its `engines` declaration. GitHub Actions uses Node.js 24 and Node-24-compatible action releases.

## License

MCPNexus is licensed under the [MIT License](LICENSE).
