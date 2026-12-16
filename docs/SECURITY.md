# Security and Production Readiness

## Trust boundary

MCPNexus runs tools with the permissions of the logged-in local user. A cloud MCP client can therefore affect the user's local files, processes, terminal and desktop through the enabled tool set. The Cloudflare Worker is an authenticated relay, not a sandbox or authorization policy engine.

**Do not expose an MCPNexus Worker or share its bearer token with untrusted clients.** Anyone who obtains the MCP client token can submit requests that the local daemon may execute with the user's permissions. The relay token is separate and must remain local to the daemon.

## Current protections

- The Worker requires separate Bearer credentials: `MCPNEXUS_CLIENT_TOKEN` for `/mcp` and `MCPNEXUS_RELAY_TOKEN` for `/connect`. The daemon-only relay credential cannot be used to call tools, and the MCP client credential cannot replace the daemon connection.
- Both credentials are generated locally by the CLI and uploaded as separate Wrangler Worker secrets.
- The local config file is restricted to mode `0600`; app config/data/log/runtime directories are restricted to `0700` on Unix.
- `mhd-mcp config show` masks both stored credentials. `mhd-mcp cloudflare client-token` reveals only the remote MCP client credential when the local user explicitly requests it.
- The local relay bridge initiates an outbound TLS WebSocket connection for HTTPS Worker endpoints.
- The Worker caps in-flight dispatches at 64; the local bridge caps tool execution concurrency at 32.
- Pending requests are resolved on relay disconnect and have a bounded timeout.
- Command output, text file operations and terminal session buffers have explicit size limits.
- Daemon pause/resume blocks local IPC tool invocation and remote MCP tools/call execution without tearing down the management daemon or relay connection.

## Important limitations before production use

The current MVP does not yet provide:

- Per-client identities, individual client tokens, revocation or scoped tokens. A single MCP client credential is currently shared by all connected clients.
- Per-tool allowlists, filesystem root restrictions or command allowlists.
- Interactive approval for destructive or sensitive operations.
- A sandbox around terminal commands or child processes.
- End-to-end encryption that hides MCP payloads from Cloudflare. Cloudflare terminates the public HTTPS/WebSocket connections and can process the relayed payloads.
- A completed external MCP-client interoperability test against a deployed Worker.
- A full security audit or penetration test.
- Per-tool consent and authorization for Firefox tab/page access.
- Per-tool consent and authorization for AT-SPI tree inspection, text reads, focus changes and semantic actions.

Filesystem tools accept local paths, and terminal tools execute programs as the logged-in user. Firefox tools can inspect open tabs and page text, navigate, click elements and fill forms through the real user profile. AT-SPI tools can inspect accessible application controls, read exposed text, request focus, invoke exposed actions and replace editable text. This may reveal or change sensitive content in desktop applications. The Native Messaging manifest restricts the host to the fixed extension ID and the daemon bridge uses a private user-local Unix socket, but a client holding the MCP client credential can still request these browser actions. These are powerful capabilities by design, not isolated or sandboxed operations. Use only in a private environment with clients and credentials you trust until policy controls and the remaining hardening work are completed.

## Credential handling

Never commit Cloudflare API tokens, Worker secrets, local config files or private keys. Use Wrangler's secret store for `MCPNEXUS_RELAY_TOKEN` and `MCPNEXUS_CLIENT_TOKEN`. Rotate both independently in Cloudflare and update the corresponding local configuration values if either is suspected to be compromised. Keep backups of configuration encrypted and access-controlled.

## Release gate

A production release must not be declared until the security limitations above have been reviewed, the deployed relay has passed end-to-end MCP interoperability tests, and the target Arch/SwayFX environment has been validated. Passing CI alone is not a production security assessment.


## Remote-control modes

MCPNexus defaults to **restricted** mode, including when loading an older configuration that has no `[security]` section. Read-only inspection remains available, while mutating actions are blocked: filesystem writes/deletes, process termination, service management, command execution and interactive terminal input, desktop input/window mutations, Firefox navigation/tab mutations/form filling, and AT-SPI actions/focus/text changes.

A local user can explicitly enable **trusted** mode with `mhd-mcp security trust` (requires typing `TRUST`) or from the dashboard Settings page. `mhd-mcp security restrict` immediately returns the daemon to restricted mode. The policy is stored in the private user configuration and can be changed through local IPC; remote MCP clients cannot change the policy.

Restricted mode is a mutation guard, not a confidentiality boundary: read-only tools can still expose files readable by the local user, process metadata, browser tab URLs and page text, and accessibility text. Do not connect untrusted clients even while restricted.

Trusted mode is a broad trust decision, not a per-tool approval system. Every authenticated remote client holding the MCP client credential can invoke enabled mutating tools as the logged-in user. Keep the MCP client credential private, connect only clients you trust, and rotate the affected Worker secret if exposure is suspected. Per-client identity, per-tool consent, approval prompts and audit-grade authorization remain future hardening work.
