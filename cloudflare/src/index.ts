export interface Env {
  RELAY: DurableObjectNamespace;
  MCPNEXUS_CLIENT_TOKEN: string;
  MCPNEXUS_RELAY_TOKEN: string;
}

const MAX_MCP_REQUEST_BYTES = 2 * 1024 * 1024;

const MODERN_VERSION = "2026-07-28";
const LEGACY_VERSION = "2025-11-25";

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (url.pathname === "/health") {
      const stub = env.RELAY.get(env.RELAY.idFromName("primary"));
      return stub.fetch("https://relay/health");
    }

    if (url.pathname === "/connect") {
      if (!authorizedRelay(request, env)) return new Response("Unauthorized", { status: 401 });
      if (!validOrigin(request, url)) return new Response("Origin is not allowed", { status: 403 });
      const stub = env.RELAY.get(env.RELAY.idFromName("primary"));
      return stub.fetch(new Request("https://relay/connect", {
        method: request.method,
        headers: request.headers,
      }));
    }

    if (url.pathname !== "/mcp") return new Response("Not found", { status: 404 });
    if (!authorizedClient(request, env)) return new Response("Unauthorized", { status: 401 });
    if (!validOrigin(request, url)) return new Response("Forbidden", { status: 403 });
    if (!validOrigin(request, url)) return new Response("Origin is not allowed", { status: 403 });
    if (request.method !== "POST") {
      return new Response("Method not allowed", {
        status: 405,
        headers: { Allow: "POST" },
      });
    }
    const contentType = request.headers.get("content-type")?.split(";")[0].trim().toLowerCase();
    if (contentType !== "application/json") {
      return new Response("Content-Type must be application/json", { status: 415 });
    }

    const contentLength = request.headers.get("content-length");
    if (contentLength !== null) {
      const declaredLength = Number(contentLength);
      if (!Number.isSafeInteger(declaredLength) || declaredLength < 0) {
        return jsonError(null, -32600, "Invalid Content-Length", 400);
      }
      if (declaredLength > MAX_MCP_REQUEST_BYTES) {
        return new Response("MCP request body exceeds the 2 MiB limit", { status: 413 });
      }
    }

    let bodyText: string;
    try {
      bodyText = await readRequestBody(request, MAX_MCP_REQUEST_BYTES);
    } catch (error) {
      if (error instanceof PayloadTooLargeError) {
        return new Response("MCP request body exceeds the 2 MiB limit", { status: 413 });
      }
      return jsonError(null, -32700, "Invalid or unreadable JSON body", 400);
    }

    let payload: JsonRpcRequest;
    try {
      payload = JSON.parse(bodyText) as JsonRpcRequest;
    } catch {
      return jsonError(null, -32700, "Invalid JSON", 400);
    }
    if (payload.jsonrpc !== "2.0" || typeof payload.method !== "string" || payload.method.length === 0) {
      return jsonError(payload.id ?? null, -32600, "Invalid JSON-RPC request", 400);
    }
    if (Object.hasOwn(payload, "id")
      && typeof payload.id !== "string"
      && !(typeof payload.id === "number" && Number.isInteger(payload.id))) {
      return jsonError(payload.id ?? null, -32600, "JSON-RPC id must be a string or integer", 400);
    }
    if (payload.params !== undefined && !isRecord(payload.params)) {
      return jsonError(payload.id ?? null, -32602, "MCP params must be an object", 400);
    }

    const modernVersion = payload.params?._meta?.["io.modelcontextprotocol/protocolVersion"];
    if (modernVersion === MODERN_VERSION) {
      const protocolHeader = request.headers.get("MCP-Protocol-Version");
      const methodHeader = request.headers.get("Mcp-Method");
      if (protocolHeader !== MODERN_VERSION || methodHeader !== payload.method) {
        return jsonError(payload.id ?? null, -32020, "MCP request metadata headers do not match the JSON-RPC request", 400);
      }
      const meta = payload.params?._meta;
      const clientCapabilities = meta?.["io.modelcontextprotocol/clientCapabilities"];
      if (!isRecord(clientCapabilities)) {
        return jsonError(payload.id ?? null, -32602, "Modern MCP requests require clientCapabilities metadata", 400);
      }
      const clientInfo = meta?.["io.modelcontextprotocol/clientInfo"];
      if (clientInfo !== undefined
        && (!isRecord(clientInfo) || typeof clientInfo.name !== "string" || typeof clientInfo.version !== "string")) {
        return jsonError(payload.id ?? null, -32602, "Modern clientInfo requires string name and version", 400);
      }
      const requiresName = ["tools/call", "resources/read", "prompts/get"].includes(payload.method);
      if (requiresName) {
        const expectedName = payload.method === "resources/read"
          ? payload.params?.uri
          : payload.params?.name;
        const nameHeader = request.headers.get("Mcp-Name");
        const decodedName = nameHeader === null ? null : decodeMcpHeaderValue(nameHeader);
        if (typeof expectedName !== "string" || decodedName !== expectedName) {
          return jsonError(payload.id ?? null, -32020, "Mcp-Name does not match the request parameters", 400);
        }
      }
    } else if (payload.method === "initialize") {
      if (payload.params?.protocolVersion !== LEGACY_VERSION) {
        return jsonError(payload.id ?? null, -32602, "Unsupported legacy MCP protocol version", 400);
      }
    } else if (request.headers.get("MCP-Protocol-Version") === LEGACY_VERSION) {
      // Legacy Streamable HTTP clients carry the negotiated version in this header.
    } else if (payload.method.startsWith("notifications/")) {
      // Legacy notifications may be sent without a JSON-RPC response ID.
    } else {
      return jsonError(payload.id ?? null, -32602, "Missing or unsupported MCP protocol version metadata", 400);
    }

    const accept = request.headers.get("accept") ?? "";
    const acceptedTypes = new Set(
      accept.split(",").map((item) => item.split(";")[0].trim().toLowerCase()),
    );
    if (!acceptedTypes.has("application/json") || !acceptedTypes.has("text/event-stream")) {
      return new Response("Accept must include both application/json and text/event-stream", { status: 406 });
    }

    const stub = env.RELAY.get(env.RELAY.idFromName("primary"));
    const response = await stub.fetch("https://relay/dispatch", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (!payload.id && payload.method.startsWith("notifications/")) {
      return new Response(null, { status: 202 });
    }
    return new Response(response.body, {
      status: response.status,
      headers: {
        "content-type": "application/json",
        "cache-control": "no-store",
      },
    });
  },
};

export class Relay {
  private readonly pending = new Map<string, {
    id: string | number | null;
    resolve: (value: unknown) => void;
    timer: ReturnType<typeof setTimeout>;
  }>();

  constructor(
    private readonly state: DurableObjectState,
    private readonly env: Env,
  ) {}

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    if (url.pathname === "/health") {
      const socket = await this.getActiveSocket();
      const attachment = socket?.deserializeAttachment() as { connected_at?: number } | null;
      return Response.json({
        service: "mcpnexus-relay",
        local_daemon: socket ? "online" : "offline",
        active_requests: this.pending.size,
        connected_at: attachment?.connected_at ?? null,
      });
    }

    if (url.pathname === "/connect") {
      if (!authorizedRelay(request, this.env)) return new Response("Unauthorized", { status: 401 });
      if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
        return new Response("WebSocket upgrade required", { status: 426 });
      }
      this.rejectPending("Local daemon connection was replaced");
      const connectionId = crypto.randomUUID();
      await this.state.storage.put("active_connection_id", connectionId);
      for (const socket of this.state.getWebSockets()) {
        try { socket.close(1012, "replaced by a newer daemon connection"); } catch { /* already closed */ }
      }
      const pair = new WebSocketPair();
      const client = pair[0];
      const server = pair[1];
      this.state.acceptWebSocket(server);
      server.serializeAttachment({ connection_id: connectionId, connected_at: Date.now() });
      return new Response(null, { status: 101, webSocket: client });
    }

    if (url.pathname === "/dispatch" && request.method === "POST") {
      const socket = await this.getActiveSocket();
      if (!socket) {
        return jsonErrorResponse(null, -32002, "Local MCPNexus daemon is offline", 503);
      }
      if (this.pending.size >= 64) {
        return jsonErrorResponse(null, -32003, "Relay is at its concurrent request limit", 429);
      }
      const payload = await request.json();
      const requestId = crypto.randomUUID();
      const response = await new Promise<unknown>((resolve) => {
        const timer = setTimeout(() => {
          this.pending.delete(requestId);
          resolve({ jsonrpc: "2.0", id: (payload as JsonRpcRequest).id ?? null,
            error: { code: -32002, message: "Local tool request timed out" } });
        }, 60_000);
        this.pending.set(requestId, {
          id: (payload as JsonRpcRequest).id ?? null,
          resolve,
          timer,
        });
        try {
          socket.send(JSON.stringify({ type: "request", request_id: requestId, payload }));
        } catch {
          clearTimeout(timer);
          this.pending.delete(requestId);
          resolve({ jsonrpc: "2.0", id: (payload as JsonRpcRequest).id ?? null,
            error: { code: -32002, message: "Relay WebSocket send failed" } });
        }
      });
      const body = response === null ? "" : JSON.stringify(response);
      return new Response(body, {
        status: 200,
        headers: { "content-type": "application/json", "cache-control": "no-store" },
      });
    }

    return new Response("Not found", { status: 404 });
  }

  async webSocketMessage(socket: WebSocket, message: string | ArrayBuffer): Promise<void> {
    if (!(await this.isActiveSocket(socket)) || typeof message !== "string") return;
    let frame: RelayResponse;
    try { frame = JSON.parse(message) as RelayResponse; } catch { return; }
    if (frame.type !== "response" || typeof frame.request_id !== "string") return;
    const pending = this.pending.get(frame.request_id);
    if (!pending) return;
    clearTimeout(pending.timer);
    this.pending.delete(frame.request_id);
    pending.resolve(frame.payload ?? null);
  }

  async webSocketClose(socket: WebSocket): Promise<void> {
    if (await this.isActiveSocket(socket)) {
      await this.state.storage.delete("active_connection_id");
      this.rejectPending("Local daemon disconnected");
    }
    try { socket.close(); } catch { /* already closed */ }
  }

  async webSocketError(socket: WebSocket): Promise<void> {
    if (await this.isActiveSocket(socket)) {
      await this.state.storage.delete("active_connection_id");
      this.rejectPending("Local daemon relay socket failed");
    }
    try { socket.close(1011, "relay socket error"); } catch { /* already closed */ }
  }

  private async getActiveSocket(): Promise<WebSocket | null> {
    const activeId = await this.state.storage.get<string>("active_connection_id");
    if (!activeId) return null;
    return this.state.getWebSockets().find((socket) => {
      if (socket.readyState !== WebSocket.OPEN) return false;
      const attachment = socket.deserializeAttachment() as { connection_id?: string } | null;
      return attachment?.connection_id === activeId;
    }) ?? null;
  }

  private async isActiveSocket(socket: WebSocket): Promise<boolean> {
    const attachment = socket.deserializeAttachment() as { connection_id?: string } | null;
    if (!attachment?.connection_id) return false;
    const activeId = await this.state.storage.get<string>("active_connection_id");
    return attachment.connection_id === activeId;
  }

  private rejectPending(reason: string): void {
    for (const [requestId, pending] of this.pending) {
      clearTimeout(pending.timer);
      pending.resolve({
        jsonrpc: "2.0",
        id: pending.id,
        error: { code: -32002, message: reason, data: { request_id: requestId } },
      });
    }
    this.pending.clear();
  }
}

interface JsonRpcRequest {
  jsonrpc?: string;
  id?: string | number;
  method: string;
  params?: {
    protocolVersion?: string;
    name?: string;
    uri?: string;
    _meta?: Record<string, unknown>;
  };
}

interface RelayResponse {
  type: string;
  request_id?: string;
  payload?: unknown;
}

class PayloadTooLargeError extends Error {}

async function readRequestBody(request: Request, maxBytes: number): Promise<string> {
  const reader = request.body?.getReader();
  if (!reader) return "";

  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!value) continue;
      total += value.byteLength;
      if (total > maxBytes) {
        await reader.cancel();
        throw new PayloadTooLargeError();
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }

  const bytes = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(bytes);
}

function decodeMcpHeaderValue(value: string): string | null {
  if (!value.startsWith("=?base64?")) {
    if (value !== value.trim() || /[^\x20-\x7E]/.test(value)) return null;
    return value;
  }
  if (!value.endsWith("?=")) return null;
  try {
    const encoded = value.slice(9, -2);
    const binary = atob(encoded);
    const bytes = Uint8Array.from(binary, (character) => character.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(bytes);
  } catch {
    return null;
  }
}

function validOrigin(request: Request, endpoint: URL): boolean {
  const origin = request.headers.get("origin");
  if (origin === null) return true;
  try {
    const parsed = new URL(origin);
    return parsed.origin === endpoint.origin && parsed.pathname === "/" && !parsed.search && !parsed.hash;
  } catch {
    return false;
  }
}

function constantTimeEqual(left: string, right: string): boolean {
  let difference = left.length ^ right.length;
  const length = Math.max(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    difference |= (left.charCodeAt(index) || 0) ^ (right.charCodeAt(index) || 0);
  }
  return difference === 0;
}

function bearerMatches(request: Request, expected: string | undefined): boolean {
  const authorization = request.headers.get("authorization") ?? "";
  const prefix = "Bearer ";
  if (!expected || !authorization.startsWith(prefix)) return false;
  return constantTimeEqual(authorization.slice(prefix.length), expected);
}

function authorizedClient(request: Request, env: Env): boolean {
  return bearerMatches(request, env.MCPNEXUS_CLIENT_TOKEN);
}

function authorizedRelay(request: Request, env: Env): boolean {
  return bearerMatches(request, env.MCPNEXUS_RELAY_TOKEN);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function jsonError(id: unknown, code: number, message: string, status: number): Response {
  return Response.json({ jsonrpc: "2.0", id, error: { code, message } }, { status });
}

function jsonErrorResponse(id: unknown, code: number, message: string, status: number): Response {
  return jsonError(id, code, message, status);
}
