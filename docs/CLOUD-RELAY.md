# Cloudflare Relay Design

## 1. Purpose

The Cloudflare relay makes a local MCPNexus runtime reachable by a cloud MCP client without requiring the user's computer to accept inbound connections.

Each user provisions and owns their own Cloudflare resources. MCPNexus is not designed around a shared MHDLabs relay account or a central VPS.

## 2. Resource ownership

The intended deployment contains:

- A Cloudflare Worker that exposes the MCP HTTP endpoint.
- A Durable Object that coordinates the user's relay session and local bridge connection.
- A local bridge process managed by the MCPNexus daemon.

The initial template now lives in `cloudflare/`: Worker `mcpnexus-relay`, Durable Object `Relay`, authenticated `/connect` WebSocket, `/mcp` HTTP endpoint and `/health` status endpoint. The Worker validates modern MCP routing headers and the Durable Object correlates concurrent request IDs with a 60-second timeout. The local Rust WebSocket bridge is implemented with bounded concurrency and reconnect backoff. GitHub Actions type-checks the Worker and compiles/tests the Rust bridge; actual Cloudflare deployment and end-to-end client interoperability are not yet verified. Account provisioning remains a CLI-assisted manual Wrangler workflow.

## 3. Connection model

The local computer initiates an outbound WebSocket connection to its Durable Object relay. The connection is maintained while the daemon is active.

The cloud MCP client sends Streamable HTTP requests to the Worker. The Worker routes the MCP request through the Durable Object to the connected local bridge. The local runtime performs the requested operation and sends the response back through the same relay path.

This model avoids the need for:

- A public IP address at the user's home.
- Router port forwarding.
- A publicly listening local MCP server.
- A centrally operated VPS.

Network interruptions are expected. The local bridge must reconnect and report state changes. The implementation must define retry/backoff behavior, stale session cleanup, request timeout handling, and behavior for calls made while offline.

## 4. Provisioning flow

The implemented first-run workflow is CLI-assisted and uses the user's own Wrangler authentication:

1. Run `mhd-mcp cloudflare setup`. It copies the Worker template and lockfile into the private MCPNexus data directory, asks for the Worker HTTPS URL and generates separate daemon-relay and MCP-client credentials if they are not configured.
2. Authenticate Wrangler with the user's Cloudflare account outside MCPNexus.
3. Run `mhd-mcp cloudflare deploy`. The CLI installs the Worker dependencies, deploys the Worker and uploads `MCPNEXUS_RELAY_TOKEN` and `MCPNEXUS_CLIENT_TOKEN` as two separate Worker secrets.
4. Start the daemon. It initiates the outbound authenticated WebSocket connection.
5. Configure the external MCP client with the Worker endpoint and the MCP client credential (never the daemon relay credential).

MCPNexus does not create Cloudflare accounts or request a Cloudflare API token through the dashboard. Two independent credentials are used: `MCPNEXUS_RELAY_TOKEN` authenticates only the local daemon's outbound WebSocket, while `MCPNEXUS_CLIENT_TOKEN` authenticates remote MCP clients. Never give the relay token to an MCP client. Neither is an MCP tool argument. The local configuration masks both in `config show` and stores it in the private user configuration directory.

## 5. MCP endpoint

The client-facing endpoint is `POST /mcp`. The Worker supports MCP 2026-07-28 request metadata headers (`MCP-Protocol-Version`, `Mcp-Method` and, for named methods, `Mcp-Name`) including the Base64 sentinel encoding for unsafe names. It also retains the legacy 2025-11-25 initialize flow.

The Worker requires bearer authentication, same-origin validation when an Origin header is present, `Content-Type: application/json`, both `application/json` and `text/event-stream` in Accept, and a request body no larger than 2 MiB. It accepts POST only; GET and DELETE return 405. A successful request receives a single JSON response, not an SSE response stream. Notifications without an RPC ID return 202 after dispatch.

The Worker and Rust MCP dispatcher cover initialize/discovery, tool listing/calls, JSON-RPC errors and request correlation. The Node test suite validates Worker authentication, method/content type, Origin, body limits, legacy and modern protocol headers, Base64 names and notification handling. It also instantiates the Durable Object Relay class with deterministic in-memory storage and WebSocket doubles to exercise request correlation under concurrency, the 64-request limit, timeout cleanup, disconnect rejection and replacement/reconnect behavior. These tests validate the class logic but do not emulate Cloudflare's deployed edge runtime, WebSocket hibernation, or account networking. External MCP-client interoperability against a deployed Worker still requires a real account-level integration test.

## 6. Durable Object responsibilities

The Durable Object is the relay/session coordinator. Its responsibilities are expected to include:

- Tracking the current local bridge connection.
- Routing correlated MCP tool requests to that connection.
- Returning matching responses to the Worker.
- Handling disconnect and reconnect events.
- Expiring stale request state.
- Keeping per-user relay state isolated by deployment identity.

The Durable Object does not execute shell commands, control the desktop, access the filesystem, or run browser automation.

## 7. Local bridge responsibilities

The local bridge is part of the MCPNexus daemon. It should:

- Initiate the outbound WebSocket connection.
- Register or identify its relay session.
- Maintain connection health.
- Deliver incoming tool requests to the local Core.
- Return correlated results.
- Reconnect after recoverable network interruptions.
- Report connection and error state to the Core.

The bridge must not become a second tool executor. Tool dispatch remains the responsibility of the local Core and Tool Registry.

## 8. Status and usage information

The Cloudflare dashboard section should distinguish:

- Account and deployment identity.
- Worker endpoint and deployment state.
- Durable Object/relay state.
- Local bridge connection state.
- Last connection and last error.
- Usage metrics that can actually be retrieved from supported Cloudflare APIs or analytics.

Metrics must show their time period and last-updated time. Some values may be delayed, approximate, unavailable, or subject to Cloudflare plan limits. The UI must not invent values or imply that all usage is real-time.

## 9. Failure behavior

| Failure | Expected behavior |
| --- | --- |
| Worker unavailable | MCP client receives a transport/service error |
| Durable Object unavailable | Worker returns a clear relay error |
| Local WebSocket disconnected | Relay reports local runtime offline |
| Local daemon stopped | Bridge disconnects; later calls fail as unavailable |
| Tool engine unavailable | Tool returns a capability-specific error |
| Request times out | The call returns a timeout error and releases pending request state |
| Cloudflare metrics unavailable | Dashboard shows unavailable/stale data and timestamp |

Exact timeout and retry values should be decided during implementation and tested under realistic network interruptions.

## 10. Cloudflare as an intermediary

The relay design intentionally routes MCP traffic through Cloudflare infrastructure. Documentation and UI must not claim that Cloudflare cannot observe the traffic or that the architecture is end-to-end opaque to the intermediary.

Advanced transport protections, secret lifecycle controls, and security hardening are later-stage work. They must not block initial delivery of the core product flow, but basic functional boundaries and truthful user-facing descriptions are required from the beginning.

## 11. Deployment lifecycle

The CLI currently supports setup, deploy and status. Setup prepares the template and local endpoint/credential configuration; deploy uses the user's authenticated Wrangler session; status checks the public Worker health endpoint. The dashboard exposes configuration, deploy and health state. It does not provision Cloudflare accounts, manage API tokens, delete Cloudflare resources or report billing/usage analytics. Resource deletion and account cleanup are intentionally not exposed.


## 12. Current Streamable HTTP implementation note

The protocol reference used during this planning pass is the MCP specification revision dated 2026-07-28. That revision changes the transport shape compared with the earlier 2025 revisions: the MCP endpoint uses POST requests, request/notification messages are sent as individual POSTs, and any SSE response stream is scoped to the corresponding request. The former standalone GET event stream and protocol-level session lifecycle are not part of this revision.

The Worker is pinned to modern revision `2026-07-28` and a legacy compatibility path for `2025-11-25`. The modern path validates the required routing headers against the JSON-RPC body, as specified by the [2026-07-28 Streamable HTTP specification](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/docs/specification/2026-07-28/basic/transports/streamable-http.mdx). See [Technical References](REFERENCES.md).

Cloudflare Durable Object WebSocket Hibernation is relevant when the Durable Object accepts the local bridge connection as a WebSocket server. The local computer remains the connection initiator; the Durable Object must not be designed as the side that opens an outbound socket to the local computer.


## Operational health fields

The public `/health` endpoint reports whether a local daemon WebSocket is online, the connection timestamp when available, and the number of currently pending MCP requests. It is intentionally unauthenticated and does not return the bearer credential or user data. It does not identify individual HTTP clients: the configured Streamable HTTP mode is stateless. The CLI's `mcp clients` command reports this distinction rather than fabricating client identities.


## Backpressure and disconnect behavior

The Durable Object rejects new dispatches with HTTP 429 when 64 requests are already in flight and expires a request after 60 seconds. The local Rust relay dispatches at most 32 tool calls concurrently and returns a structured overload error for additional calls. When the local WebSocket closes or errors, pending HTTP requests are resolved immediately instead of waiting for their individual timeout. The Worker also rejects bodies larger than 2 MiB. These limits are implementation safeguards, not throughput guarantees.
