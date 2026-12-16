import test from "node:test";
import assert from "node:assert/strict";
import { Relay } from "../.test-dist/src/index.js";

const relayToken = "relay-test-token";
const clientToken = "client-test-token";

class TestResponse {
  constructor(body, init = {}) {
    this.body = body;
    this.status = init.status ?? 200;
    this.headers = new Headers(init.headers ?? {});
    this.webSocket = init.webSocket;
  }

  async json() {
    return JSON.parse(String(this.body ?? ""));
  }

  async text() {
    return String(this.body ?? "");
  }

  static json(value, init = {}) {
    const headers = new Headers(init.headers ?? {});
    headers.set("content-type", "application/json");
    return new TestResponse(JSON.stringify(value), { ...init, headers });
  }
}

class FakeSocket {
  constructor() {
    this.readyState = 1;
    this.sent = [];
    this.closed = null;
    this.attachment = null;
  }

  send(message) {
    if (this.readyState !== 1) throw new Error("socket is not open");
    this.sent.push(JSON.parse(String(message)));
  }

  close(code = 1000, reason = "") {
    this.readyState = 3;
    this.closed = { code, reason };
  }

  serializeAttachment(value) {
    this.attachment = structuredClone(value);
  }

  deserializeAttachment() {
    return this.attachment;
  }
}

function FakeWebSocketPair() {
  const client = new FakeSocket();
  const server = new FakeSocket();
  client.peer = server;
  server.peer = client;
  return [client, server];
}

const nativeResponse = globalThis.Response;
const nativeWebSocketPair = globalThis.WebSocketPair;
globalThis.Response = TestResponse;
globalThis.WebSocketPair = FakeWebSocketPair;

test.after(() => {
  globalThis.Response = nativeResponse;
  if (nativeWebSocketPair === undefined) {
    delete globalThis.WebSocketPair;
  } else {
    globalThis.WebSocketPair = nativeWebSocketPair;
  }
});

function createHarness() {
  const values = new Map();
  const sockets = [];
  const state = {
    storage: {
      async get(key) {
        return values.get(key);
      },
      async put(key, value) {
        values.set(key, value);
      },
      async delete(key) {
        return values.delete(key);
      },
    },
    getWebSockets() {
      return sockets;
    },
    acceptWebSocket(socket) {
      sockets.push(socket);
    },
  };
  const env = {
    RELAY: {},
    MCPNEXUS_CLIENT_TOKEN: clientToken,
    MCPNEXUS_RELAY_TOKEN: relayToken,
  };
  return { relay: new Relay(state, env), state, sockets, values };
}

async function connect(relay, token = relayToken) {
  const response = await relay.fetch(new Request("https://relay/connect", {
    method: "GET",
    headers: {
      Upgrade: "websocket",
      Authorization: "Bearer " + token,
    },
  }));
  return response;
}

function dispatch(relay, id, method = "tools/list") {
  const payload = { jsonrpc: "2.0", id, method, params: {} };
  return relay.fetch(new Request("https://relay/dispatch", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(payload),
  }));
}

async function flush() {
  await new Promise((resolve) => setImmediate(resolve));
}

function responseFrame(requestId, id, result) {
  return JSON.stringify({
    type: "response",
    request_id: requestId,
    payload: { jsonrpc: "2.0", id, result },
  });
}

test("Durable Object accepts only the dedicated relay credential", async () => {
  const { relay, sockets } = createHarness();
  const denied = await connect(relay, clientToken);
  assert.equal(denied.status, 401);
  assert.equal(sockets.length, 0);

  const accepted = await connect(relay);
  assert.equal(accepted.status, 101);
  assert.equal(sockets.length, 1);
});

test("correlates concurrent requests when responses arrive out of order", async () => {
  const { relay, sockets } = createHarness();
  assert.equal((await connect(relay)).status, 101);
  const socket = sockets[0];

  const first = dispatch(relay, "rpc-first");
  const second = dispatch(relay, "rpc-second");
  await flush();

  assert.equal(socket.sent.length, 2);
  const firstFrame = socket.sent.find((frame) => frame.payload.id === "rpc-first");
  const secondFrame = socket.sent.find((frame) => frame.payload.id === "rpc-second");
  assert.ok(firstFrame);
  assert.ok(secondFrame);

  await relay.webSocketMessage(socket, responseFrame(
    secondFrame.request_id,
    "rpc-second",
    { order: "second" },
  ));
  const secondResponse = await second;
  assert.equal(secondResponse.status, 200);
  assert.deepEqual(await secondResponse.json(), {
    jsonrpc: "2.0",
    id: "rpc-second",
    result: { order: "second" },
  });

  await relay.webSocketMessage(socket, responseFrame(
    firstFrame.request_id,
    "rpc-first",
    { order: "first" },
  ));
  const firstResponse = await first;
  assert.equal(firstResponse.status, 200);
  assert.deepEqual(await firstResponse.json(), {
    jsonrpc: "2.0",
    id: "rpc-first",
    result: { order: "first" },
  });
});

test("disconnect rejects pending requests and releases their state", async () => {
  const { relay, sockets } = createHarness();
  await connect(relay);
  const socket = sockets[0];

  const pending = dispatch(relay, "disconnect-me");
  await flush();
  assert.equal(socket.sent.length, 1);

  await relay.webSocketClose(socket);
  const response = await pending;
  const body = await response.json();

  assert.equal(response.status, 200);
  assert.equal(body.id, "disconnect-me");
  assert.match(body.error.message, /disconnected/i);
  assert.equal(relay.pending.size, 0);
});

test("a replacement connection rejects old work and serves new requests", async () => {
  const { relay, sockets } = createHarness();
  await connect(relay);
  const oldSocket = sockets[0];

  const pendingOld = dispatch(relay, "old-connection-request");
  await flush();
  const oldRequestId = oldSocket.sent[0].request_id;

  assert.equal((await connect(relay)).status, 101);
  const newSocket = sockets[1];
  assert.ok(newSocket);
  assert.equal(oldSocket.closed.code, 1012);

  const replaced = await pendingOld;
  const replacedBody = await replaced.json();
  assert.match(replacedBody.error.message, /replaced/i);

  await relay.webSocketMessage(oldSocket, responseFrame(
    oldRequestId,
    "old-connection-request",
    { stale: true },
  ));

  const pendingNew = dispatch(relay, "new-connection-request");
  await flush();
  assert.equal(newSocket.sent.length, 1);
  const newRequestId = newSocket.sent[0].request_id;
  await relay.webSocketMessage(newSocket, responseFrame(
    newRequestId,
    "new-connection-request",
    { connected: true },
  ));

  const newResponse = await pendingNew;
  assert.deepEqual(await newResponse.json(), {
    jsonrpc: "2.0",
    id: "new-connection-request",
    result: { connected: true },
  });
});

test("enforces the 64-request in-flight limit", async () => {
  const { relay, sockets } = createHarness();
  await connect(relay);
  const socket = sockets[0];

  const pending = Array.from({ length: 64 }, (_, index) =>
    dispatch(relay, "concurrent-" + index),
  );
  await flush();
  assert.equal(socket.sent.length, 64);

  const overflow = await dispatch(relay, "concurrent-overflow");
  assert.equal(overflow.status, 429);
  assert.match(await overflow.text?.() ?? "", /concurrent request limit/i);
  assert.equal(relay.pending.size, 64);

  for (const frame of socket.sent) {
    await relay.webSocketMessage(socket, responseFrame(
      frame.request_id,
      frame.payload.id,
      { completed: true },
    ));
  }
  const responses = await Promise.all(pending);
  assert.equal(responses.length, 64);
  assert.ok(responses.every((response) => response.status === 200));
  assert.equal(relay.pending.size, 0);
});

test("times out a pending request and clears its correlation entry", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { relay, sockets } = createHarness();
    await connect(relay);
    const pending = dispatch(relay, "timeout-request");
    await flush();
    assert.equal(sockets[0].sent.length, 1);

    t.mock.timers.tick(60_000);
    const response = await pending;
    const body = await response.json();

    assert.equal(body.id, "timeout-request");
    assert.equal(body.error.code, -32002);
    assert.match(body.error.message, /timed out/i);
    assert.equal(relay.pending.size, 0);
  } finally {
    t.mock.timers.reset();
  }
});
