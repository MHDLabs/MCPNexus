# Dashboard

## Product role

The MCPNexus dashboard is a local Tauri 2 management application. It is a presentation client for the shared Rust Core, not a second runtime and not a hosted web panel.

The application UI is English-only. It uses local HTML, CSS and JavaScript. No remote frontend, hosted font, analytics service or third-party component framework is loaded.

## Visual system

The dashboard uses a dark MHDLabs surface with a restrained green accent and a layered liquid-glass treatment:

- Translucent surfaces combine layered gradients, specular edge highlights and CSS backdrop blur/saturation.
- A local SVG displacement filter adds subtle refraction to the highlight layer where the embedded WebKit implementation supports it.
- Cards and navigation use low-amplitude hover transitions and short page-entry motion.
- Background light fields are decorative; runtime state is never represented by animation alone.
- Reduced-motion preferences disable non-essential animation.
- No network-hosted asset, font or JavaScript dependency is required.

The visual treatment must remain legible on dark backgrounds and should degrade gracefully when backdrop filters or SVG displacement are unavailable.

## Navigation

- **Overview:** daemon, relay, Firefox and tool availability snapshot; recent log activity.
- **Desktop Control:** Sway/Wayland capability diagnostics, screenshot, window listing and AT-SPI2 controls.
- **Firefox:** native-host status, tab operations, page reading, element interaction and form filling.
- **Terminal:** managed Linux PTY sessions with input, output, resize and process-group lifecycle.
- **Cloudflare Relay:** Worker endpoint, health state and deployment action.
- **Connections:** MCP status, relay health, Firefox bridge and the stateless-client visibility model.
- **MCP Tools:** shared Registry search, availability, schema inspection, enable/disable and local invocation.
- **Activity:** a human-readable view derived from structured Core logs.
- **Logs:** bounded recent log output.
- **Settings:** masked local configuration, runtime controls and remote-control mode.

All displayed state must be obtained from the daemon or CLI command handlers. The frontend must not invent connection identities, Cloudflare metrics, tool availability or local execution results.

## Core integration

The frontend uses Tauri commands in the dashboard Rust entry point. Those commands call the existing Core IPC or invoke the CLI for workflows that already have a CLI implementation.

The Tool Registry remains the only source of truth for schemas, availability and tool dispatch. Dashboard invocation uses the same Core request path as other local tools.

Closing the dashboard hides the window. Quitting the dashboard does not stop the independent daemon.

## Tray

The tray exposes Open Dashboard, Pause Service, Resume Service, Restart Service, View Logs and Quit Dashboard. Pause/resume are backed by the daemon's shared IPC state and CLI commands. While paused, local and remote tool calls are rejected; management and connection health remain available.

Tray visibility and interaction depend on a compatible Linux StatusNotifier/AppIndicator host. The Arch + SwayFX/Waybar session remains a required maintainer-side runtime check.

## Validation

GitHub Actions checks JavaScript syntax and builds the Tauri application in the Arch container. The Cloudflare Worker toolchain is pinned to Node.js 24.x. Those checks do not prove visual correctness, WebKit rendering, accessibility, DPI behavior or tray-host compatibility on the target desktop.

The maintainer must validate the dashboard in the real Arch + SwayFX session before calling the graphical experience release-ready.
