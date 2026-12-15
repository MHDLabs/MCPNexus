# MCPNexus

> A local computer-control bridge for cloud AI agents, built around the Model Context Protocol (MCP).

MCPNexus is a planned, self-hosted bridge between cloud-based AI agents and a user's own computer. It is designed to expose practical desktop, browser, filesystem, terminal, and system capabilities through a standard MCP interface while keeping actual execution on the local machine.

**The AI stays in the cloud. The computer stays yours.**

## Project status

<em>Documentation and architecture planning</em>

This repository currently defines the product direction, architecture, scope, and implementation roadmap. The application itself has not been implemented yet. All features described below are targets, not claims about existing functionality.

## What MCPNexus is

MCPNexus is intended to provide:

- **Local execution:** tools run on the user's computer, not on a hosted VPS.
- **Cloud-agent connectivity:** a cloud AI client can reach the local runtime through a user-owned Cloudflare relay.
- **MCP interoperability:** expose capabilities through the Model Context Protocol rather than a provider-specific agent API.
- **Real desktop control:** interact with the actual desktop session, including windows, pointer, keyboard, and screen capture where the compositor supports it.
- **Real Firefox integration:** connect to the user's existing Firefox installation and session through a WebExtension and Native Messaging.
- **A shared management experience:** a Tauri desktop dashboard and a CLI operate the same Rust core.
- **Headless operation:** the core and CLI remain usable without a graphical environment.

MCPNexus is not an AI model, an autonomous coding agent, a cloud-hosted remote desktop service, or a replacement for the user's browser.

## High-level architecture

1. A cloud AI agent connects to the user's MCP endpoint over Streamable HTTP.
2. A Worker receives MCP traffic and forwards it to a Durable Object responsible for the user's relay session.
3. The local MCPNexus bridge maintains an outbound WebSocket connection to the relay.
4. The local Rust core dispatches the request to the relevant tool and local engine.
5. The result travels back through the relay to the MCP client.

The user provisions the Cloudflare resources in their own account. MCPNexus does not depend on a shared MHDLabs Cloudflare account or a central VPS. Cloudflare is an intermediary in this design: MCP traffic passes through its infrastructure.

## Initial platform

The first implementation target is **Arch Linux with SwayFX on Wayland**. The design prioritizes a lightweight footprint and a modular architecture so that additional desktop environments and operating systems can be considered later. Broad cross-platform support is not part of the initial MVP commitment.

## Main capability areas

| Area | Intended capabilities |
| --- | --- |
| Desktop | Screenshots, pointer and keyboard input, window inspection and control |
| Accessibility | UI tree inspection and semantic element interaction where supported |
| Firefox | Tabs, navigation, page inspection, element interaction and forms |
| Files | Listing, reading, writing, searching and deleting files |
| Terminal | Command execution and managed terminal sessions |
| Processes | Process inspection and lifecycle actions |
| System | Hardware/resource information and service inspection/actions |
| Relay and MCP | Cloudflare provisioning, relay status and MCP tool exposure |

See [FEATURES](docs/FEATURES.md) for the planned capability catalogue and its implementation boundaries.

## Documentation

- [Project overview](docs/OVERVIEW.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Cloudflare relay design](docs/CLOUD-RELAY.md)
- [Feature catalogue](docs/FEATURES.md)
- [MCP tool catalogue](docs/MCP-TOOLS.md)
- [Technical references](docs/REFERENCES.md)
- [Implementation roadmap](docs/ROADMAP.md)
- [CLI specification](docs/CLI.md)
- [Desktop dashboard specification](docs/DASHBOARD.md)
- [Platform and integration notes](docs/PLATFORM.md)
- [Development guide](docs/DEVELOPMENT.md)
- [Architecture decisions](docs/DECISIONS.md)
- [Contributing](CONTRIBUTING.md)
- [Persian README](README-fa.md)

## Design principles

- Keep the local runtime independent from any specific AI provider.
- Keep computer-control and system execution local.
- Prefer standard protocols and small, replaceable components.
- Keep the GUI and CLI as clients of one shared core; do not duplicate business logic.
- Build the useful MVP first. Advanced hardening and security refinements are planned after the main product flows are implemented, without turning them into a blocker for core development.
- Document planned behavior honestly and distinguish it from implemented behavior.

## Current scope boundary

The MVP focuses on a usable local runtime, a CLI, core computer-control engines, Firefox integration, a user-owned Cloudflare relay, and MCP request/response interoperability. The Tauri dashboard and tray experience are part of the product plan and will be built on top of the same core.

Features such as broad multi-OS support, advanced policy systems, sophisticated audit controls, multi-user hosting, and elaborate security hardening are intentionally outside the first implementation milestone.

## License

MCPNexus is licensed under the [MIT License](LICENSE). You are free to use, modify, distribute, and build upon the project, subject to the license terms.
