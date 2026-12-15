# Development Guide

## 1. Repository and implementation status

The product scope is approved. Implementation is in progress on `main`: the Rust workspace, Core/daemon/IPC, Tool Registry, Clap CLI, initial Linux system/filesystem/process/terminal engines and a partial Sway IPC desktop integration are committed. Interactive terminal sessions are managed by the shared Core. GitHub Actions passes formatting, workspace tests and Clippy on Ubuntu. Target-specific integration and runtime tests on Arch + SwayFX remain pending because the connected development device is offline.

The target for the first implementation is Arch Linux + SwayFX + Wayland + Firefox. Follow the [Implementation Plan](IMPLEMENTATION-PLAN.md) and [Roadmap](ROADMAP.md).

## 2. Component boundaries

The implementation should keep these responsibilities separate while sharing one Rust Core:

| Area | Responsibility |
| --- | --- |
| Core | Runtime state, configuration, lifecycle and coordination |
| Tool Registry | Tool definitions, schemas, availability and dispatch |
| Desktop Engine | Sway IPC, screen capture, pointer, keyboard and window operations |
| Accessibility Engine | AT-SPI and semantic UI operations |
| Firefox Integration | WebExtension and Native Messaging host |
| Files Engine | Local filesystem operations |
| Terminal Engine | One-shot commands and interactive terminal sessions |
| Process Engine | Process inspection and lifecycle |
| System Engine | Host information, resources and services |
| Cloudflare Manager | Provisioning and deployment in the user's account |
| Relay Bridge | Outbound WebSocket and request forwarding |
| MCP Layer | MCP protocol and tool mapping |
| CLI / optional TUI | Headless management client |
| Tauri App | Local dashboard and tray interface |

This is a responsibility map, not a requirement to create one crate per row.

## 3. Implementation order

1. Rust workspace, shared Core, daemon, configuration, IPC, logging and Tool Registry.
2. CLI and headless management.
3. Filesystem, terminal, process and system engines.
4. SwayFX desktop and accessibility engines.
5. Firefox WebExtension and Native Messaging.
6. Cloudflare provisioning and local relay bridge.
7. MCP endpoint and end-to-end remote tool calls.
8. Tauri dashboard and system tray.
9. Integration, Arch packaging and MVP release.

The dashboard is in the approved MVP. It follows the Core management interface so it does not duplicate runtime logic.

## 4. Dependency and performance policy

MCPNexus targets modest hardware.

- Prefer small, focused dependencies.
- Keep the headless Core independent of Tauri and WebKit.
- Keep frontend dependencies separate from the daemon.
- Make Ratatui optional.
- Avoid duplicate libraries and unnecessary abstractions.
- Measure startup, idle memory and CPU use during integration.

## 5. Interfaces and contracts

Before implementing each subsystem, define its inputs, outputs, errors, timeouts, cancellation behavior, state ownership, platform requirements and logging behavior.

The Tool Registry is the source of truth for MCP discovery, invocation and dashboard inspection. Do not duplicate tool schemas in separate interfaces.

## 6. Testing strategy

- Unit tests for configuration, schemas, correlation and state transitions.
- Component tests for registry and engine adapters.
- Integration tests for Sway IPC, portals, Native Messaging and local IPC.
- Relay tests for connection, reconnection, routing and stale requests.
- MCP compatibility tests with real clients.
- End-to-end tests from a cloud MCP client to a local tool and back.

Run builds and tests in the development environment. A test skipped because its required environment is missing must not be reported as passed. Do not ask the user to perform routine installation or test steps.

## 7. Documentation updates

Update the relevant documentation with each behavior change: FEATURES, ARCHITECTURE, CLI, DASHBOARD, CLOUD-RELAY, PLATFORM, ROADMAP and DECISIONS. Keep both README files aligned with the actual implementation state.

## 8. Implementation discipline

- The approved scope authorizes implementation of the complete MVP.
- Do not stop for confirmation between ordinary implementation steps.
- Investigate and fix ordinary build, test and integration failures autonomously.
- Do not add unrelated features or expand platform scope without a clear need.
- Keep the main branch as the primary integration branch unless explicitly directed otherwise.
- Do not claim a capability is implemented until its code and relevant acceptance checks pass.
- Prioritize the working product flows before advanced security hardening.


## Arch Linux CI and package workflow

GitHub Actions includes an Arch Linux container job that checks formatting, runs workspace tests and Clippy, and builds release binaries. This is a reproducible package/build check; it does not replace runtime validation on an actual SwayFX desktop.

The initial PKGBUILD and user service unit live under `packaging/`. The PKGBUILD is tag-based and must only be used after the matching version tag exists. See [Arch Packaging](ARCH-PACKAGING.md).
