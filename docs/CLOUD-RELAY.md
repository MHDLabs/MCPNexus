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

The planned first-run workflow is:

1. The user opens the Cloudflare section in the local dashboard or runs the CLI setup flow.
2. The user supplies the Cloudflare account information and API token needed for provisioning.
3. The local management component uses the token to create or update the required Worker and Durable Object resources.
4. The deployment process publishes the Worker endpoint and records the relay configuration locally.
5. The local daemon starts the bridge connection.
6. The dashboard and CLI show the deployed endpoint and current connection state.
7. The user configures a compatible MCP client to use the endpoint.

The token is a local deployment input. It is not an MCP tool argument and is not part of the cloud AI client's tool surface. Detailed token storage and advanced hardening are deferred; the MVP still needs the basic functional separation between local provisioning and remote tool execution.

## 5. MCP endpoint

The intended client-facing transport is MCP Streamable HTTP on a Worker route, commonly documented as the user's MCP endpoint.

The implementation must verify compatibility against the MCP protocol version and client behavior supported at the time of development. It must handle initialization, tool discovery, tool calls, request identifiers, protocol errors, and the session behavior required by compatible clients.

Do not assume every MCP client implements transport behavior identically. Maintain a small compatibility test matrix.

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

The dashboard and CLI should eventually support:

- Connect or update Cloudflare account configuration.
- Provision the Worker and Durable Object resources.
- Deploy or redeploy the Worker.
- Display the endpoint.
- Inspect deployment and relay status.
- Refresh available usage metrics.
- Disconnect or remove the deployment through an explicit management action.

Resource deletion and account cleanup behavior must be documented before those operations are exposed.


## 12. Current Streamable HTTP implementation note

The protocol reference used during this planning pass is the MCP specification revision dated 2026-07-28. That revision changes the transport shape compared with the earlier 2025 revisions: the MCP endpoint uses POST requests, request/notification messages are sent as individual POSTs, and any SSE response stream is scoped to the corresponding request. The former standalone GET event stream and protocol-level session lifecycle are not part of this revision.

The Worker implementation must follow the exact revision selected and pinned when the MCP milestone begins. Do not copy examples written for an older revision without checking their transport behavior. See [Technical References](REFERENCES.md).

Cloudflare Durable Object WebSocket Hibernation is relevant when the Durable Object accepts the local bridge connection as a WebSocket server. The local computer remains the connection initiator; the Durable Object must not be designed as the side that opens an outbound socket to the local computer.


## Operational health fields

The public `/health` endpoint reports whether a local daemon WebSocket is online, the connection timestamp when available, and the number of currently pending MCP requests. It does not identify individual HTTP clients: the configured Streamable HTTP mode is stateless. The CLI's `mcp clients` command reports this distinction rather than fabricating client identities.


## Backpressure and disconnect behavior

The Durable Object rejects new dispatches with HTTP 429 when 64 requests are already in flight. The local Rust relay dispatches at most 32 tool calls concurrently and returns a structured overload error for additional calls. When the local WebSocket closes or errors, pending HTTP requests are resolved immediately instead of waiting for their individual timeout. These limits are implementation safeguards, not throughput guarantees.
