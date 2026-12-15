# Security and Production Readiness

## Trust boundary

MCPNexus runs tools with the permissions of the logged-in local user. A cloud MCP client can therefore affect the user's local files, processes, terminal and desktop through the enabled tool set. The Cloudflare Worker is an authenticated relay, not a sandbox or authorization policy engine.

**Do not expose an MCPNexus Worker or share its bearer token with untrusted clients.** Anyone who obtains the token can submit requests that the local daemon may execute with the user's permissions.

## Current protections

- The Worker requires an exact Bearer token for both `/mcp` and `/connect`.
- The token is generated locally by the CLI and uploaded as a Wrangler Worker secret.
- The local config file is restricted to mode `0600`; app config/data/log/runtime directories are restricted to `0700` on Unix.
- `mhd-mcp config show` masks the stored relay token.
- The local relay bridge initiates an outbound TLS WebSocket connection for HTTPS Worker endpoints.
- The Worker caps in-flight dispatches at 64; the local bridge caps tool execution concurrency at 32.
- Pending requests are resolved on relay disconnect and have a bounded timeout.
- Command output, text file operations and terminal session buffers have explicit size limits.

## Important limitations before production use

The current MVP does not yet provide:

- Per-client identities, separate credentials, revocation or scoped tokens.
- Per-tool allowlists, filesystem root restrictions or command allowlists.
- Interactive approval for destructive or sensitive operations.
- A sandbox around terminal commands or child processes.
- End-to-end encryption that hides MCP payloads from Cloudflare. Cloudflare terminates the public HTTPS/WebSocket connections and can process the relayed payloads.
- A completed external MCP-client interoperability test against a deployed Worker.
- A full security audit or penetration test.
- Per-tool consent and authorization for Firefox tab/page access.

Filesystem tools accept local paths, and terminal tools execute programs as the logged-in user. Firefox tools can inspect open tabs and page text, navigate, click elements and fill forms through the real user profile. The Native Messaging manifest restricts the host to the fixed extension ID and the daemon bridge uses a private user-local Unix socket, but a client holding the relay credential can still request these browser actions. These are powerful capabilities by design, not isolated or sandboxed operations. Use only in a private environment with clients and credentials you trust until policy controls and the remaining hardening work are completed.

## Credential handling

Never commit Cloudflare API tokens, Worker secrets, local config files or private keys. Use Wrangler's secret store for `MCPNEXUS_AUTH_TOKEN`. Rotate the secret in Cloudflare and update the local configuration together if it is suspected to be compromised. Keep backups of configuration encrypted and access-controlled.

## Release gate

A production release must not be declared until the security limitations above have been reviewed, the deployed relay has passed end-to-end MCP interoperability tests, and the target Arch/SwayFX environment has been validated. Passing CI alone is not a production security assessment.
