const NATIVE_HOST = "dev.mhdlabs.mcpnexus";
let port = null;
let reconnectDelay = 1000;
let reconnectTimer = null;

function scheduleReconnect() {
  if (reconnectTimer !== null) return;
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    connectNativeHost();
  }, reconnectDelay);
  reconnectDelay = Math.min(reconnectDelay * 2, 30000);
}

function connectNativeHost() {
  try {
    port = browser.runtime.connectNative(NATIVE_HOST);
    port.onMessage.addListener(handleNativeRequest);
    port.onDisconnect.addListener(() => {
      port = null;
      scheduleReconnect();
    });
    port.postMessage({ type: "ready", version: "0.1.0" });
    reconnectDelay = 1000;
  } catch (error) {
    console.error("MCPNexus Native Messaging connection failed:", error);
    scheduleReconnect();
  }
}

function requireTabId(params) {
  const id = Number(params.tab_id);
  if (!Number.isSafeInteger(id) || id < 1) {
    throw new Error("tab_id must be a positive integer");
  }
  return id;
}

async function execute(method, params) {
  switch (method) {
    case "tabs.list": {
      const tabs = await browser.tabs.query({});
      return tabs.map(tab => ({
        id: tab.id,
        window_id: tab.windowId,
        active: tab.active,
        title: tab.title ?? "",
        url: tab.url ?? "",
        discarded: Boolean(tab.discarded),
        pinned: Boolean(tab.pinned)
      }));
    }
    case "tabs.activate": {
      const tabId = requireTabId(params);
      const tab = await browser.tabs.update(tabId, { active: true });
      if (tab?.windowId !== undefined) {
        await browser.windows.update(tab.windowId, { focused: true });
      }
      return { tab_id: tabId, active: true };
    }
    case "tabs.navigate": {
      const tabId = requireTabId(params);
      const target = new URL(String(params.url ?? ""));
      if (!["http:", "https:"].includes(target.protocol)) {
        throw new Error("Only HTTP and HTTPS navigation is allowed");
      }
      const tab = await browser.tabs.update(tabId, { url: target.href });
      return { tab_id: tabId, url: tab.url ?? target.href };
    }
    case "tabs.close": {
      const tabId = requireTabId(params);
      await browser.tabs.remove(tabId);
      return { tab_id: tabId, closed: true };
    }
    case "page.read": {
      const tabId = requireTabId(params);
      return await browser.tabs.sendMessage(tabId, { type: "read" });
    }
    case "element.click": {
      const tabId = requireTabId(params);
      return await browser.tabs.sendMessage(tabId, {
        type: "click",
        selector: typeof params.selector === "string" ? params.selector : "",
        text: typeof params.text === "string" ? params.text : ""
      });
    }
    case "form.fill": {
      const tabId = requireTabId(params);
      if (typeof params.selector !== "string" || !params.selector.trim()) {
        throw new Error("selector is required");
      }
      if (typeof params.value !== "string") {
        throw new Error("value must be a string");
      }
      return await browser.tabs.sendMessage(tabId, {
        type: "fill",
        selector: params.selector,
        value: params.value
      });
    }
    default:
      throw new Error("Unknown Firefox bridge method: " + method);
  }
}

async function handleNativeRequest(request) {
  if (!request || request.type !== "request" || typeof request.id !== "string") {
    return;
  }
  const activePort = port;
  try {
    const result = await execute(String(request.method ?? ""), request.params ?? {});
    activePort?.postMessage({
      type: "response",
      id: request.id,
      payload: { ok: true, result }
    });
  } catch (error) {
    activePort?.postMessage({
      type: "response",
      id: request.id,
      payload: { ok: false, error: String(error?.message ?? error) }
    });
  }
}

connectNativeHost();
