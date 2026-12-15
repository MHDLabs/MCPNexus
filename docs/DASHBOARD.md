# Desktop Dashboard Specification

## Implementation status

The first Tauri 2 dashboard implementation is present in `crates/mcpnexus-dashboard` and is included in the Arch Linux CI build. It uses the shared Core IPC for status, tool listing/invocation, enablement and logs. It also exposes Cloudflare endpoint configuration, deploy/status, MCP status and relay health. The local frontend is static HTML/CSS/JavaScript; no frontend framework or remote UI is loaded.

Implemented pages: Overview, Cloudflare Relay, Desktop capability snapshot, Firefox status/tab/page controls, managed Terminal sessions, MCP Tools, Connections/relay health, Logs and Settings. The Terminal page starts managed processes, lists sessions, reads buffered output, sends input, and stops or closes sessions through the shared Core Tool Registry. It does not create a second command-execution backend. The Connections page accurately reports the current stateless transport instead of inventing named client sessions.

The tray menu currently provides Open Dashboard, Start Runtime, Stop Runtime, Restart Runtime, View Logs and Quit Dashboard. Closing the window hides it; quitting the dashboard does not stop the independent daemon. Runtime behavior on an actual SwayFX/Waybar session is still unverified.

## 1. Purpose

The MCPNexus dashboard is a local desktop management application built with Tauri 2. It provides a graphical view of the local Core and a convenient place to manage its services, relay, tools, and activity.

It is not a cloud-hosted public panel and it is not a second implementation of the runtime.

## 2. Architecture relationship

The dashboard frontend communicates with the local daemon through the Core's management interface. The Rust Core owns the real state and performs operations.

The dashboard must not:

- Implement its own tool execution engine.
- Connect directly to Cloudflare to perform business logic independently from the Core.
- Duplicate the Tool Registry.
- Become responsible for keeping the relay alive after the window closes.

The same management operations must be available through the CLI where they make sense.

## 3. Main sections

### Overview

Show the overall system at a glance:

- Core/daemon state.
- Relay deployment and connection state.
- MCP endpoint state.
- Engine availability.
- Connected clients/sessions when observable.
- Recent activity and errors.

Status indicators must represent distinct components rather than hiding partial failures behind one overall state.

### Cloudflare

Provide:

- Account and deployment information.
- API token configuration state.
- Worker name and endpoint.
- Durable Object/relay state.
- Deploy and redeploy actions.
- Usage metrics when available.
- Last-updated timestamp and recent deployment errors.

Token display should show configuration state and a masked representation, not the complete token. Full token lifecycle hardening is deferred, but the UI should not casually expose the value.

### Desktop Control

Show the availability of:

- Screen capture.
- Pointer input.
- Keyboard input.
- Window inspection and control.
- Accessibility integration.

Where appropriate, provide local diagnostic actions to confirm which desktop capabilities are supported. A missing Wayland protocol or desktop service must be shown as unavailable with a useful reason.

### Firefox

Show:

- Extension connection state.
- Native Messaging host state.
- Firefox availability.
- Open tabs when connected.
- Last browser error.

The dashboard distinguishes the Native Messaging host from the extension-ready state and provides tab listing, activation, navigation, closing, page reading, element clicking and form filling.

### Terminal

Provide a management view for terminal sessions and output. The CLI remains available for headless use. A graphical terminal panel should not create a separate command execution backend.

### MCP Tools

Show the Tool Registry:

- Tool name and description.
- Category/engine.
- Enabled state.
- Current availability.
- Input schema and relevant metadata.

Enabling or disabling a tool should update the shared registry state.

### Connections

Show the relay connection, observable MCP sessions/clients, current connection state, and last successful connection. Do not claim a client identity or connection count that the transport cannot reliably provide.

### Logs and Activity

Provide recent structured logs and tool activity. Include component, severity, time, and useful error context. Keep buffers bounded and offer filtering as the UI grows.

### Settings

Provide local configuration for:

- General behavior.
- Network and relay preferences.
- Startup and daemon behavior.
- Dashboard/tray behavior.
- Logging and diagnostics.

## 4. System tray behavior

The dashboard should integrate with the Linux StatusNotifierItem/AppIndicator ecosystem and be usable with a compatible tray host.

Implemented menu:

- Open Dashboard
- Pause Service / Resume Service
- Restart Service
- View Logs
- Quit

The menu should reflect the current daemon state. Actions should operate on the existing daemon rather than starting duplicate processes.

## 5. Window lifecycle

The desired behavior is:

- Closing or hiding the dashboard window keeps the daemon running.
- The window can be reopened from the tray.
- The service can be paused/resumed or restarted from the tray.
- Quit Dashboard exits the GUI process while leaving the independently managed daemon running.
- Dashboard crashes or webview reloads must not implicitly terminate the Core daemon.

The current close-to-tray behavior is fixed: closing the window hides it. A configurable preference is not implemented yet.

## 6. Startup integration

An optional “start with user session” setting is not implemented yet. It should start the local runtime and tray app according to the chosen lifecycle design, without requiring the dashboard window to stay visible.

Headless service startup must remain possible independently from the desktop startup option.

## 7. Visual and performance direction

- Dark, low-distraction visual design.
- MHDLabs visual identity.
- Lightweight layout with clear status hierarchy.
- Avoid heavy animations, large background effects, and unnecessarily complex frontend state.
- Keep the interface responsive on modest hardware.
- Do not use the frontend as a high-frequency monitoring loop.

## 8. SwayFX and tray compatibility

Tauri's tray behavior on Linux depends on the available desktop integration and tray host. The initial environment is SwayFX. Compatibility must be tested with a StatusNotifier-capable host such as a properly configured Waybar tray module.

Do not assume that a tray icon will appear on every Wayland session automatically.

## 9. Dashboard acceptance criteria

- The dashboard displays daemon state from the Core.
- CLI and GUI show consistent configuration and tool availability.
- Hiding/closing the window does not unexpectedly stop the daemon.
- Tray actions invoke real lifecycle operations.
- Cloudflare, Firefox, and desktop status are distinguishable.
- Missing platform integrations produce useful status messages.
- The GUI remains a management client, not a parallel runtime.
