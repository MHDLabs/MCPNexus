# MCPNexus Cloudflare Relay

This Worker and Durable Object are deployed into **your own Cloudflare account**. MHDLabs does not host a shared relay, account, or VPS.

## Deploy

1. Install Node.js and npm.
2. Authenticate Wrangler with your Cloudflare account: `npx wrangler login`.
3. From this directory, install the development dependencies: `npm install`.
4. Generate a long random relay token and store it as a Worker secret:

   `npx wrangler secret put MCPNEXUS_RELAY_TOKEN and MCPNEXUS_CLIENT_TOKEN`

5. Deploy your Worker and Durable Object:

   `npm run deploy`

Wrangler prints your Worker URL. The MCP endpoint is `https://<worker>.workers.dev/mcp`; the local daemon connects outbound to `wss://<worker>.workers.dev/connect`.

## Endpoints

- `POST /mcp`: MCP Streamable HTTP request/response endpoint.
- `GET /health`: relay and local-daemon online state.
- `GET /connect` (WebSocket upgrade): authenticated persistent local-daemon connection.

The Worker validates modern MCP routing headers and forwards JSON-RPC payloads to the Durable Object. The Durable Object correlates concurrent requests, enforces a 60-second timeout, and returns an explicit offline error when no daemon socket is connected.

## Local daemon configuration

Set the same relay token in MCPNexus configuration and the Worker secret. Configure the Worker base URL (without `/mcp`) as the relay endpoint. The daemon opens an outbound WebSocket; no inbound port forwarding is required.

This template is an MVP relay implementation. Production deployment, account-specific Wrangler behavior, WebSocket reconnect behavior and real cloud-client interoperability must be verified in the user's Cloudflare account before claiming the relay fully operational.
