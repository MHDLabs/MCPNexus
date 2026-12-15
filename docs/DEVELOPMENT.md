# Development Guide

## 1. Current repository state

The repository currently contains documentation only. There is no application source tree, build system, package definition, or CI pipeline yet.

Do not treat the documentation layout as a promise of exact future source paths. The implementation structure should be chosen during the Core foundation phase.

## 2. Proposed component boundaries

The initial codebase is expected to contain the following logical areas:

| Area | Responsibility |
| --- | --- |
| Core | Runtime state, configuration, lifecycle, coordination |
| Tool Registry | Tool definitions, schemas, availability, dispatch |
| Desktop Engine | Sway IPC, screen capture, input, window operations |
| Accessibility Engine | AT-SPI and semantic UI operations |
| Firefox Integration | WebExtension and Native Messaging host |
| Files Engine | Local filesystem operations |
| Terminal Engine | One-shot and interactive terminal sessions |
| Process Engine | Process inspection and lifecycle |
| System Engine | Host information, resources, services |
| Cloudflare Manager | Provisioning and deployment in the user's account |
| Relay Bridge | Outbound WebSocket connection and request forwarding |
| MCP Layer | MCP transport and tool protocol mapping |
| CLI | Command-line management client |
| Tauri App | Local dashboard and tray interface |

This is a conceptual responsibility map, not a required crate or directory layout.

## 3. Development order

Follow the [implementation roadmap](ROADMAP.md). In particular:

1. Build the Core and CLI baseline first.
2. Implement local engines behind stable interfaces.
3. Add Firefox integration.
4. Add Cloudflare provisioning and the local bridge.
5. Complete MCP request/response interoperability.
6. Build the Tauri dashboard on the existing Core API.
7. Integrate, test, document, and package the MVP.

The GUI must not delay the creation of a usable headless runtime.

## 4. Dependency policy

MCPNexus targets modest hardware and should remain lightweight.

- Prefer a small dependency set.
- Avoid large abstractions when a focused library is sufficient.
- Keep frontend dependencies separate from the headless Core.
- Do not make Tauri or WebKit a dependency of the CLI daemon.
- Keep optional TUI dependencies optional.
- Avoid multiple libraries that solve the same problem without a clear reason.

Specific dependency choices should be recorded when they affect architecture or long-term maintenance.

## 5. Interfaces and contracts

Before implementing a major component, define its boundary:

- Inputs and outputs.
- Error types.
- Timeout and cancellation expectations.
- State ownership.
- Platform requirements.
- Logging and observability behavior.

The Tool Registry should be the source of truth for exposed MCP tool definitions. Avoid duplicate JSON schema definitions across the relay, CLI, and dashboard.

## 6. Testing strategy

Testing should be layered:

- Unit tests for configuration, schemas, request correlation, and state transitions.
- Component tests for the Tool Registry and engine adapters.
- Integration tests for Sway IPC, screen capture, Native Messaging, and local IPC.
- Relay tests for connection, reconnection, request routing, and stale session handling.
- MCP compatibility tests with real clients.
- End-to-end tests from a cloud MCP client to a local tool and back.

Platform-dependent tests should state the required desktop session and dependencies. A test skipped because its environment is unavailable must not be reported as passed.

## 7. Documentation updates

Update the relevant documentation when behavior changes:

- FEATURES.md for tool capability and schema changes.
- ARCHITECTURE.md for component or protocol changes.
- CLI.md for command changes.
- DASHBOARD.md for management UX changes.
- CLOUD-RELAY.md for relay behavior.
- PLATFORM.md for platform support and limitations.
- ROADMAP.md when a milestone's scope or status changes.
- DECISIONS.md when an architectural decision is made or reversed.

Keep both README files aligned with the actual state of the project.

## 8. Release discipline

Before calling a feature implemented:

- Confirm the code exists.
- Test its acceptance criteria.
- Verify failure and unavailable states.
- Confirm the relevant documentation is accurate.
- Avoid claiming support beyond the tested environment.

The first release should prioritize one reliable end-to-end workflow over a large number of partially working tools.
