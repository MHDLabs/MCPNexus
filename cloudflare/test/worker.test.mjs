import test from "node:test";
import assert from "node:assert/strict";
import worker from "../.test-dist/src/index.js";

const clientToken = "test-mcp-client-secret";
const relayToken = "test-local-relay-secret";
let dispatched = [];
const relayStub = {
  async fetch(input, init) {
    const request = input instanceof Request ? input : new Request(input, init);
    const url = new URL(request.url);
    if (url.pathname === "/health") {
      return Response.json({ service: "mcpnexus-relay", local_daemon: "online", active_requests: 0 });
    }
    if (url.pathname === "/dispatch") {
      dispatched.push(await request.json());
      return Response.json({ jsonrpc: "2.0", id: 1, result: { ok: true } });
    }
    if (url.pathname === "/connect") return new Response("upgrade forwarded");
    return new Response("not found", { status: 404 });
  },
};
const env = {
  MCPNEXUS_CLIENT_TOKEN: clientToken,
  MCPNEXUS_RELAY_TOKEN: relayToken,
  RELAY: {
    idFromName: () => "primary",
    get: () => relayStub,
  },
};
function request(path, { method = "POST", headers = {}, body } = {}) {
  return new Request("https://mcpnexus.test" + path, { method, headers, body });
}
function legacyHeaders(extra = {}) {
  return {
    authorization: "Bearer " + clientToken,
    "content-type": "application/json",
    accept: "application/json, text/event-stream",
    "MCP-Protocol-Version": "2025-11-25",
    ...extra,
  };
}

test("health is public and forwarded to the Durable Object", async () => {
  const response = await worker.fetch(request("/health", { method: "GET" }), env);
  assert.equal(response.status, 200);
  assert.equal((await response.json()).local_daemon, "online");
});

test("WebSocket connect rejects foreign Origin headers", async () => {
  const response = await worker.fetch(request("/connect", {
    method: "GET",
    headers: {
      authorization: "Bearer " + relayToken,
      origin: "https://attacker.example",
    },
  }), env);
  assert.equal(response.status, 403);
});

test("MCP rejects foreign browser origins", async () => {
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      origin: "https://attacker.example",
    },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "MCPNexus test client", version: "1.0.0" } } }),
  }), env);
  assert.equal(response.status, 403);
});

test("MCP client credential cannot open the daemon relay socket", async () => {
  const response = await worker.fetch(request("/connect", {
    method: "GET",
    headers: { authorization: "Bearer " + clientToken },
  }), env);
  assert.equal(response.status, 401);
});

test("daemon relay credential cannot invoke the public MCP endpoint", async () => {
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + relayToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
    },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "MCPNexus test client", version: "1.0.0" } } }),
  }), env);
  assert.equal(response.status, 401);
});

test("MCP rejects missing bearer credentials", async () => {
  const response = await worker.fetch(request("/mcp", {
    headers: { "content-type": "application/json", accept: "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "MCPNexus test client", version: "1.0.0" } } }),
  }), env);
  assert.equal(response.status, 401);
});

test("MCP rejects non-POST methods", async () => {
  const response = await worker.fetch(request("/mcp", {
    method: "GET",
    headers: { authorization: "Bearer " + clientToken },
  }), env);
  assert.equal(response.status, 405);
  assert.equal(response.headers.get("allow"), "POST");
});

test("MCP validates content type and JSON-RPC envelope", async () => {
  const wrongType = await worker.fetch(request("/mcp", {
    headers: { authorization: "Bearer " + clientToken, "content-type": "text/plain" },
    body: "{}",
  }), env);
  assert.equal(wrongType.status, 415);

  const invalid = await worker.fetch(request("/mcp", {
    headers: legacyHeaders(),
    body: JSON.stringify({ jsonrpc: "1.0", id: 1, method: "initialize" }),
  }), env);
  assert.equal(invalid.status, 400);
});

test("MCP rejects an incomplete Accept header", async () => {
  const payload = {
    jsonrpc: "2.0",
    id: "init-accept",
    method: "initialize",
    params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "MCPNexus test client", version: "1.0.0" } },
  };
  const onlyJson = await worker.fetch(request("/mcp", {
    headers: legacyHeaders({ accept: "application/json" }),
    body: JSON.stringify(payload),
  }), env);
  assert.equal(onlyJson.status, 406);

  const onlyEvents = await worker.fetch(request("/mcp", {
    headers: legacyHeaders({ accept: "text/event-stream" }),
    body: JSON.stringify(payload),
  }), env);
  assert.equal(onlyEvents.status, 406);
});

test("MCP rejects foreign or malformed Origin headers", async () => {
  const payload = {
    jsonrpc: "2.0",
    id: "origin-check",
    method: "initialize",
    params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "MCPNexus test client", version: "1.0.0" } },
  };
  const foreign = await worker.fetch(request("/mcp", {
    headers: legacyHeaders({ origin: "https://attacker.example" }),
    body: JSON.stringify(payload),
  }), env);
  assert.equal(foreign.status, 403);

  const sameOrigin = await worker.fetch(request("/mcp", {
    headers: legacyHeaders({ origin: "https://mcpnexus.test" }),
    body: JSON.stringify(payload),
  }), env);
  assert.equal(sameOrigin.status, 200);
});

test("MCP rejects request bodies larger than 2 MiB", async () => {
  const payload = JSON.stringify({
    jsonrpc: "2.0",
    id: "large",
    method: "initialize",
    params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "MCPNexus test client", version: "1.0.0" } },
    data: "x".repeat(2 * 1024 * 1024),
  });
  const response = await worker.fetch(request("/mcp", {
    headers: legacyHeaders(),
    body: payload,
  }), env);
  assert.equal(response.status, 413);
});

test("legacy initialize is forwarded and returns the MCP response", async () => {
  dispatched = [];
  const payload = {
    jsonrpc: "2.0",
    id: "init-1",
    method: "initialize",
    params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "MCPNexus test client", version: "1.0.0" } },
  };
  const response = await worker.fetch(request("/mcp", {
    headers: legacyHeaders(),
    body: JSON.stringify(payload),
  }), env);
  assert.equal(response.status, 200);
  assert.equal((await response.json()).result.ok, true);
  assert.equal(dispatched.length, 1);
  assert.equal(dispatched[0].method, "initialize");
});

test("legacy notifications return HTTP 202 without an RPC response", async () => {
  const response = await worker.fetch(request("/mcp", {
    headers: legacyHeaders(),
    body: JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }),
  }), env);
  assert.equal(response.status, 202);
});

test("MCP rejects fractional JSON-RPC IDs and non-object params", async () => {
  const fractional = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2025-11-25",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 1.5,
      method: "tools/list",
    }),
  }), env);
  assert.equal(fractional.status, 400);
  const fractionalBody = await fractional.json();
  assert.equal(fractionalBody.id, null);

  const invalidParams = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2025-11-25",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 10,
      method: "tools/list",
      params: [],
    }),
  }), env);
  assert.equal(invalidParams.status, 400);
});

test("modern MCP rejects missing per-request client capabilities", async () => {
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2026-07-28",
      "Mcp-Method": "server/discover",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 8,
      method: "server/discover",
      params: { _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } },
    }),
  }), env);
  assert.equal(response.status, 400);
});

test("modern MCP rejects malformed optional client identity metadata", async () => {
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2026-07-28",
      "Mcp-Method": "server/discover",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 9,
      method: "server/discover",
      params: { _meta: {
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { name: "broken" },
      } },
    }),
  }), env);
  assert.equal(response.status, 400);
});

test("modern MCP requests validate required metadata headers", async () => {
  const payload = {
    jsonrpc: "2.0",
    id: "discover-1",
    method: "server/discover",
    params: { _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} } },
  };
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2026-07-28",
      "Mcp-Method": "server/discover",
    },
    body: JSON.stringify(payload),
  }), env);
  assert.equal(response.status, 200);
  assert.equal(dispatched.at(-1).method, "server/discover");
});

test("modern MCP rejects mismatched method and name metadata", async () => {
  const payload = {
    jsonrpc: "2.0",
    id: "tool-call-1",
    method: "tools/call",
    params: {
      name: "files_read",
      arguments: { path: "/tmp/example.txt" },
      _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} },
    },
  };
  const headers = {
    authorization: "Bearer " + clientToken,
    "content-type": "application/json",
    accept: "application/json, text/event-stream",
    "MCP-Protocol-Version": "2026-07-28",
    "Mcp-Method": "tools/call",
    "Mcp-Name": "files_write",
  };
  const response = await worker.fetch(request("/mcp", {
    headers,
    body: JSON.stringify(payload),
  }), env);
  assert.equal(response.status, 400);
});

test("modern MCP rejects a mismatched Mcp-Method header", async () => {
  const payload = {
    jsonrpc: "2.0",
    id: "method-mismatch",
    method: "server/discover",
    params: { _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} } },
  };
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2026-07-28",
      "Mcp-Method": "tools/list",
    },
    body: JSON.stringify(payload),
  }), env);
  assert.equal(response.status, 400);
});

test("modern MCP rejects a missing Mcp-Name for tools/call", async () => {
  const payload = {
    jsonrpc: "2.0",
    id: "missing-name",
    method: "tools/call",
    params: {
      name: "files_read",
      arguments: {},
      _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} },
    },
  };
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2026-07-28",
      "Mcp-Method": "tools/call",
    },
    body: JSON.stringify(payload),
  }), env);
  assert.equal(response.status, 400);
});

test("modern MCP decodes Base64 sentinel values in Mcp-Name", async () => {
  const name = "fíles_read";
  const encoded = "=?base64?" + Buffer.from(name, "utf8").toString("base64") + "?=";
  const payload = {
    jsonrpc: "2.0",
    id: "tool-call-unicode",
    method: "tools/call",
    params: {
      name,
      arguments: {},
      _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} },
    },
  };
  const response = await worker.fetch(request("/mcp", {
    headers: {
      authorization: "Bearer " + clientToken,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2026-07-28",
      "Mcp-Method": "tools/call",
      "Mcp-Name": encoded,
    },
    body: JSON.stringify(payload),
  }), env);
  assert.equal(response.status, 200);
});
