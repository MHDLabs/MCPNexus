# Architecture

## 1. Architectural summary

MCPNexus separates the system into a local execution plane, a cloud connectivity plane, and two local presentation clients.

The local machine owns the execution plane. Cloudflare provides the user's remote rendezvous point. The AI provider is outside the product boundary and communicates through MCP.

### Logical request path

Cloud AI MCP Client → Cloudflare Worker (MCP Streamable HTTP) → Durable Object (relay/session routing) → outbound WebSocket bridge → Local Rust Core → Tool Registry → Local Engine → result back through the same path.

### Local management path

Tauri Dashboard ─┐
                 ├→ Local Core API / IPC → Shared Rust Core
CLI / optional TUI ┘

The dashboard and CLI are presentation layers. They must not contain independent copies of tool execution or lifecycle logic.

## 2. Major components

### 2.1 Local Rust Core

The Rust Core is the central runtime and the source of truth for local application state.

Responsibilities:

- Load and validate application configuration.
- Manage daemon lifecycle and component state.
- Maintain the tool registry.
- Dispatch tool calls to the correct engine.
- Coordinate concurrent requests.
- Manage the Cloudflare bridge connection.
- Provide local management operations to the CLI and dashboard.
- Produce structured logs and operation status.
- Normalize results and errors for the MCP layer.

The core must remain independent from Tauri, its webview, and frontend-specific state.

### 2.2 Tool Registry

The Tool Registry is the common catalogue of MCP-exposed capabilities.

Each tool definition should describe:

- Stable tool name.
- Human-readable description.
- Input JSON Schema.
- Owning engine.
- Availability/capability requirements.
- Invocation and result semantics.
- Error conditions.

The registry is the single source of truth used by MCP discovery, tool inspection in the dashboard, and CLI tool-management commands.

Tools may be grouped by engine or category. Enabling or disabling a tool should affect its exposure without requiring the dashboard to implement a second tool system.

### 2.3 Local Engines

Engines implement platform-specific work behind stable interfaces.

- **Desktop Engine:** screen capture, pointer and keyboard input, and window operations.
- **Accessibility Engine:** UI tree and semantic element operations where AT-SPI or equivalent interfaces are available.
- **Firefox Engine:** communication with the user's real Firefox instance through a WebExtension and Native Messaging.
- **Files Engine:** local filesystem operations.
- **Terminal Engine:** command execution and managed terminal sessions.
- **Process Engine:** process inspection and lifecycle operations.
- **System Engine:** system information, resource usage, and service operations.

An unavailable engine must report its capability state clearly. A tool must not claim support just because its name exists in the registry.

### 2.4 Local daemon

The daemon owns the long-running Rust Core instance. It manages relay connectivity and tool execution independently of whether the dashboard is open.

The daemon enforces one instance per user session and exposes a newline-delimited JSON request/response protocol over a private Unix domain socket. Every request carries a UUID correlation ID; the client validates the matching response ID. Socket parent directories are restricted to mode `0700`. A separate private Unix socket bridges Firefox Native Messaging.

Avoid launching a second independent Core merely because the GUI starts. The CLI and dashboard should connect to the same daemon and observe the same state.

### 2.5 CLI and optional TUI

The CLI is a first-class interface for setup, lifecycle, status, logs, configuration, tools, and MCP diagnostics.

A Ratatui TUI is not implemented and remains optional. It must not become a dependency of headless operation.

### 2.6 Tauri Dashboard

The Tauri 2 application embeds a lightweight local HTML/CSS/JavaScript dashboard and system tray. Tauri commands call the same daemon IPC used by the CLI; the GUI does not run a second Core or independently dispatch tools.

It must not directly implement desktop control, filesystem execution, terminal execution, MCP routing, or Cloudflare relay logic in frontend code.

### 2.7 Cloudflare Relay

The relay contains the public-facing MCP endpoint and the routing/session component. It does not execute local tools.

- Worker: receives MCP HTTP requests and coordinates responses.
- Durable Object: owns relay session state and the connection path to the local bridge.
- Local bridge: initiates an outbound WebSocket connection and carries tool requests to the local daemon.

The user's own Cloudflare account owns the deployed resources.

### 2.8 Firefox WebExtension and Native Messaging host

The Firefox integration consists of a browser extension and a local Native Messaging host.

The extension interacts with the actual Firefox browser context. The native host connects browser-side messages to the local MCPNexus core. This design is intended to work with the user's current browser profile and authenticated session, subject to Firefox's extension and permission boundaries.

## 3. Process model

The initial process model should be simple:

- One long-running daemon owns the Core and relay connection.
- The CLI sends management requests to the daemon or starts/stops it.
- The Tauri frontend connects to the same daemon.
- Firefox communicates through the Native Messaging host.
- A headless machine can run the daemon and CLI without starting Tauri or a webview.

The implementation must define startup ownership, PID/lock behavior, daemon restart behavior, IPC failure handling, and clean shutdown. These details belong to the Core implementation phase.

## 4. Protocol boundaries

| Boundary | Intended transport |
| --- | --- |
| Cloud MCP client → Worker | MCP Streamable HTTP |
| Worker ↔ Durable Object | Cloudflare internal request/session coordination |
| Local bridge ↔ Durable Object | Outbound WebSocket |
| Dashboard/CLI ↔ daemon | Newline-delimited JSON over a private Unix domain socket |
| Firefox extension ↔ native host | Firefox Native Messaging (length-prefixed JSON) → private Unix socket |
| Desktop/window management | Sway IPC and supported Wayland interfaces |
| Screen capture | PipeWire and ScreenCast portal |
| Accessibility | AT-SPI2 where available |

Each protocol boundary should have explicit timeouts, error mapping, and connection state.

## 5. Request lifecycle

1. The MCP client sends a tool call to the Worker endpoint.
2. The Worker validates the MCP transport request and selects the user's relay Durable Object.
3. The Durable Object identifies the connected local bridge and forwards a correlated request.
4. The bridge delivers the request to the local Core.
5. The Tool Registry resolves the tool and validates its input.
6. The owning engine performs the operation.
7. The Core normalizes the result or error.
8. The bridge returns the correlated response to the Durable Object.
9. The Worker returns the MCP response to the cloud client.

Correlation identifiers must prevent responses from concurrent calls from being mixed. The first implementation may focus on request/response calls; rich progress streaming and durable long-running jobs can be added later.

## 6. Concurrency and state

The design must support multiple in-flight tool requests without blocking unrelated work unnecessarily.

Initial expectations:

- Correlate each request and response.
- Track the local bridge connection state.
- Track relay reachability separately from local engine availability.
- Track tool availability independently by engine.
- Return a clear unavailable/offline error when the local bridge is disconnected.
- Avoid reporting a tool as ready when its platform dependency is missing.
- Keep daemon state authoritative; GUI state is a view, not a second source of truth.

The Worker limits pending requests to 64 and the local relay limits concurrent dispatches to 32. The Worker request timeout is 60 seconds; the local daemon applies its configured execution timeout (default 30 seconds, clamped to 1–55 seconds) and the outbound WebSocket connection attempt times out after 15 seconds. These are conservative defaults, not measured target-machine performance guarantees.

## 7. Error model

Errors should identify the failing boundary where possible:

- MCP request or schema error.
- Relay not provisioned or unavailable.
- Local bridge disconnected.
- Local daemon unavailable.
- Tool not found or disabled.
- Engine unavailable on the current platform.
- Permission or desktop-session limitation.
- Tool execution failure.
- Timeout or cancelled operation.

The dashboard and CLI should expose actionable messages. MCP callers should receive stable, understandable tool errors rather than internal stack traces.

## 8. Observability

The Core should emit structured logs with component, severity, operation, and correlation context. The dashboard and CLI should offer:

- Current service state.
- Relay connection state and last successful connection.
- Engine availability.
- MCP client/session state where observable.
- Recent tool activity.
- Recent failures and useful diagnostics.

Do not label delayed or approximate Cloudflare metrics as real-time. Display a last-updated timestamp and an unavailable state when a metric cannot be fetched.

## 9. Resource constraints

The first target includes modest desktop hardware. Keep the runtime and dashboard lightweight:

- Avoid unnecessary background workers and heavyweight frameworks.
- Load optional engines only when needed.
- Keep the GUI a management shell rather than a second runtime.
- Avoid expensive screen polling when the caller has not requested screen updates.
- Prefer bounded buffers and explicit limits for logs and tool output.

## 10. Decisions intentionally left open

The following should be finalized with a small technical spike rather than guessed in advance:

- Exact local IPC protocol.
- Exact daemon launch and supervision strategy.
- How to package the Firefox extension and Native Messaging manifest.
- Which Wayland input protocols are available in the target SwayFX environment.
- Whether screen capture is implemented through a portal request per session or a managed session.
- Maximum simultaneous tool calls and timeout defaults.
- Exact relay framing and reconnection/backoff details.

See [Architecture Decisions](DECISIONS.md) for the current decision log.
