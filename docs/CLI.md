# CLI Specification

## 1. Purpose

The CLI is a first-class interface to MCPNexus. It must support setup, lifecycle, status, troubleshooting, and tool inspection without requiring the Tauri dashboard or a graphical session.

The CLI and dashboard are clients of the same local Rust Core. They must not maintain separate copies of application state or business logic.

## 2. Executable name

The command name **mhd-mcp** is a provisional working name from the planning stage. The project name is MCPNexus. The final executable name can be confirmed before packaging.

## 3. Command groups

The lifecycle, status, logs, config, and tools list/info/enable/disable/call commands have source implementations. The tools call command accepts a JSON argument object and dispatches through the daemon's shared Tool Registry. Cloudflare, MCP, and dashboard commands currently return explicit not-implemented messages until their respective milestones are delivered.

| Command | Purpose |
| --- | --- |
| start | Start the local service/daemon |
| daemon | Run the Core in foreground daemon mode |
| stop | Stop the running daemon |
| restart | Restart the daemon |
| status | Show Core, engine, and relay status |
| logs | Show recent logs |
| logs --follow | Stream new log entries |
| cloudflare setup | Configure the user's Cloudflare deployment |
| cloudflare status | Inspect deployment and relay state |
| cloudflare deploy | Create or update the Worker deployment |
| tools list | List registered tools and availability |
| tools info NAME | Show a tool's schema and metadata |
| tools enable NAME | Enable a registered tool |
| tools disable NAME | Disable a registered tool |
| tools call NAME --arguments JSON | Invoke an available local tool through the Core |
| mcp status | Show MCP endpoint and transport state |
| mcp clients | Show observable client/session information |
| config show | Display effective configuration with sensitive values masked |
| config edit | Open or update the local configuration |
| dashboard | Open the local dashboard when installed |

The exact subcommand and option syntax should be kept consistent across help output and documentation.

## 4. Lifecycle expectations

### Start

- Starts the daemon if it is not already running.
- Does not create a second Core instance when one is already active.
- Reports whether startup succeeded and which components are available.

### Daemon

Runs the Core in the foreground for service managers, containers, debugging, or headless operation. It should write logs to the configured output and handle shutdown signals cleanly.

### Stop and restart

- Stop requests a graceful shutdown.
- Restart performs a controlled stop followed by a new start.
- Both commands report failure when the daemon cannot be reached or does not exit as expected.

### Status

Status should distinguish at least:

- Core daemon state.
- Relay deployment state.
- Local WebSocket bridge state.
- MCP endpoint state.
- Engine availability.
- Last error or warning when applicable.

A single green “online” indicator is not enough if one of the essential components is unavailable.

## 5. Logs

The CLI should support:

- Recent log output.
- Follow mode.
- Component and severity filtering as a later improvement.
- Clear distinction between Core, relay, MCP, Firefox, and engine messages.

Log retention and storage limits should be configurable or have sensible bounded defaults.

## 6. Cloudflare commands

Cloudflare commands manage the user's own Cloudflare resources. They should be usable without opening the GUI.

- Setup collects the account and API details required for provisioning.
- Status reports deployment identity, endpoint, and relay health.
- Deploy creates or updates the required resources and publishes the Worker.

The CLI must not print a full API token in ordinary output. Advanced token lifecycle and storage hardening are tracked after the core MVP flow.

## 7. Tool commands

Tool commands inspect the same Tool Registry used by MCP discovery and invocation.

Tool information should include:

- Name and description.
- Input schema.
- Owning engine.
- Enabled/disabled state.
- Current availability and its reason.

A tool can be registered but unavailable because a platform dependency is missing. The CLI must distinguish those states.

## 8. Configuration

Configuration should cover the minimum required local behavior:

- Cloudflare account/deployment settings.
- Relay endpoint and connection options.
- Engine configuration.
- Logging preferences.
- Daemon and dashboard behavior.
- Startup behavior where supported.

Configuration format and exact file location are implementation decisions. Do not publish a path as final until it is selected.

## 9. Optional TUI

A Ratatui terminal UI may later provide:

- Overview status.
- Live log view.
- Engine availability.
- Relay and MCP state.
- Tool catalogue browsing.

The TUI is optional. The normal CLI must remain useful on its own and must not depend on a full-screen terminal.

## 10. Headless requirements

A headless installation must be able to:

- Start the daemon.
- Provision and inspect the relay.
- Inspect tools and their availability.
- View logs and status.
- Operate the MCP endpoint.
- Stop and restart the service.

No Tauri runtime, webview, display server, or mouse interaction may be required for these flows.


## MCP commands

- `mhd-mcp mcp status` reports the local daemon, configured endpoint and Cloudflare relay health.
- `mhd-mcp mcp clients` reports relay in-flight requests where available. The selected Streamable HTTP transport is stateless, so it does not claim to maintain named persistent client sessions.

The relay health endpoint is public and contains operational status only; it does not expose the authentication token.
