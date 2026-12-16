# MCPNexus Cloudflare Relay

## Requirements

- Node.js 24.x (the repository pins this in `.nvmrc` and `.node-version`).
- npm bundled with Node.js 24.
- Wrangler authentication in the user's own Cloudflare account.

From the repository root, activate the pinned runtime with `nvm use` (or your version manager's equivalent), then run `npm ci` from `cloudflare/`.

This Worker and Durable Object are deployed into **your own Cloudflare account**. MHDLabs does not host a shared relay, account, or VPS.

## Deploy through MCPNexus

1. Run `mhd-mcp cloudflare setup`. It copies the Worker template, asks for the Worker HTTPS base URL and generates two independent credentials.
2. Authenticate Wrangler with your Cloudflare account: `npx wrangler login`.
3. Run `mhd-mcp cloudflare deploy`. The CLI installs the pinned Worker dependencies, deploys the Worker and uploads both secrets:
   - `MCPNEXUS_RELAY_TOKEN`: daemon-only credential for the outbound WebSocket.
   - `MCPNEXUS_CLIENT_TOKEN`: credential for remote MCP clients.
4. Run `mhd-mcp cloudflare client-token` to explicitly print the client credential for MCP client configuration.
5. Start the local daemon and configure the remote client with the Worker `/mcp` endpoint and the client credential.

**Never give `MCPNEXUS_RELAY_TOKEN` to a remote MCP client.** The two credentials protect separate trust boundaries.

## Endpoints

- `POST /mcp`: MCP Streamable HTTP request/response endpoint; requires the client credential.
- `GET /health`: operational relay and local-daemon state; intentionally public and contains no credentials or user data.
- `GET /connect` (WebSocket upgrade): authenticated persistent local-daemon connection; requires the relay credential.

The Worker validates modern MCP routing headers and forwards JSON-RPC payloads to the Durable Object. The Durable Object correlates concurrent requests, enforces a 60-second timeout and returns an explicit offline error when no daemon socket is connected.

## Manual secret management

If operating Wrangler manually, upload each secret separately:

```sh
npx wrangler secret put MCPNEXUS_RELAY_TOKEN
npx wrangler secret put MCPNEXUS_CLIENT_TOKEN
```

Do not paste either value into source control, logs or issue reports. The local configuration file is private and `mhd-mcp config show` masks both values.

This template is an MVP relay implementation. A deployed external MCP-client interoperability test and real target-session validation remain release-gate requirements.
