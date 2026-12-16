const tauri = window.__TAURI__;
const invoke = tauri && tauri.core ? tauri.core.invoke : null;
const listen = tauri && tauri.event ? tauri.event.listen : null;
const content = document.querySelector("#content");
const title = document.querySelector("#page-title");
const description = document.querySelector("#page-description");
const kicker = document.querySelector("#page-kicker");
const toast = document.querySelector("#toast");
const sidebarState = document.querySelector("#sidebar-state");
const runtimePulse = document.querySelector("#runtime-pulse");
let currentPage = "overview";
let tools = [];
let toastTimer = null;

const pageMeta = {
  overview: { title: "Overview", kicker: "WORKSPACE", description: "A live view of your local execution plane." },
  desktop: { title: "Desktop Control", kicker: "LOCAL ENGINES", description: "Inspect Sway, Wayland and accessibility capabilities." },
  firefox: { title: "Firefox", kicker: "BROWSER BRIDGE", description: "Connect to tabs and pages in your real Firefox session." },
  terminal: { title: "Terminal", kicker: "LOCAL ENGINES", description: "Manage local command sessions running as your user." },
  cloudflare: { title: "Cloudflare Relay", kicker: "INFRASTRUCTURE", description: "Manage your own Worker and outbound relay connection." },
  connections: { title: "Connections", kicker: "INFRASTRUCTURE", description: "Inspect the relay, MCP endpoint and browser bridge." },
  tools: { title: "MCP Tools", kicker: "MANAGEMENT", description: "Explore and manage the shared local tool registry." },
  activity: { title: "Activity", kicker: "MANAGEMENT", description: "Review recent runtime events and operational signals." },
  logs: { title: "Logs", kicker: "MANAGEMENT", description: "Inspect structured logs emitted by the local Core." },
  settings: { title: "Settings", kicker: "MANAGEMENT", description: "Review local configuration and remote-control policy." }
};

function notify(message, error) {
  toast.textContent = String(message || (error ? "Operation failed." : "Done."));
  toast.classList.toggle("error", Boolean(error));
  toast.classList.add("show");
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(function () { toast.classList.remove("show"); }, 3200);
}
function esc(value) {
  return String(value === null || value === undefined ? "" : value).replace(/[&<>"']/g, function (c) {
    return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c];
  });
}
function pretty(value) { return JSON.stringify(value, null, 2); }
function q(selector, root) { return (root || document).querySelector(selector); }
function button(label, action, style, extra) {
  return '<button class="button ' + (style || "secondary") + '" type="button" data-action="' + esc(action) + '" ' + (extra || "") + '>' + esc(label) + '</button>';
}
function badge(label, tone) { return '<span class="status ' + (tone || "") + '">' + esc(label) + '</span>'; }
function metric(label, value, note, icon) {
  return '<article class="card metric-card"><div class="metric-top"><span class="metric-label">' + esc(label) + '</span><span class="metric-icon">' + (icon || "") + '</span></div><div><div class="metric-value">' + esc(value) + '</div><div class="metric-note">' + esc(note || "") + '</div></div></article>';
}
async function call(name, args) {
  if (!invoke) throw new Error("The Tauri bridge is unavailable. Open MCPNexus from its desktop application.");
  try { return await invoke(name, args || {}); }
  catch (error) { notify(String(error), true); throw error; }
}
async function maybe(name, args, fallback) {
  try { return await call(name, args); } catch (_) { return fallback; }
}
function setRuntimeState(status) {
  const running = Boolean(status && status.service === "running");
  const paused = Boolean(status && status.paused);
  sidebarState.textContent = !running ? "Runtime offline" : paused ? "Service paused" : "Runtime online";
  runtimePulse.classList.toggle("online", running && !paused);
  runtimePulse.classList.toggle("paused", running && paused);
}
function toolRows(list) {
  return list.map(function (tool) {
    const state = String(tool.state || "unknown").toLowerCase();
    const available = state === "available";
    const toggleable = available || state === "disabled";
    const toggleLabel = available ? "Disable" : "Enable";
    const reason = tool.reason ? '<div class="tool-description">' + esc(tool.reason) + '</div>' : "";
    return '<tr><td><div class="tool-name">' + esc(tool.name) + '</div><div class="tool-description">' + esc(tool.description) + '</div>' + reason + '</td>' +
      '<td>' + esc(tool.engine || "—") + '</td><td>' + badge(state, available ? "" : state === "disabled" ? "warning" : "neutral") + '</td>' +
      '<td><div class="tool-actions"><button class="button" type="button" data-tool-info="' + esc(tool.name) + '">Schema</button>' +
      '<button class="button" type="button" data-tool-toggle="' + esc(tool.name) + '" data-enabled="' + String(!available) + '" ' + (toggleable ? "" : 'disabled title="Capability unavailable"') + '>' + toggleLabel + '</button>' +
      '<button class="button primary" type="button" data-tool-run="' + esc(tool.name) + '" ' + (available ? "" : "disabled") + '>Run</button></div></td></tr>';
  }).join("");
}
async function renderOverview() {
  const values = await Promise.all([
    maybe("get_status", {}, {}), maybe("list_tools", {}, []), maybe("get_logs", { lines: 12 }, { lines: [] })
  ]);
  const status = values[0] || {};
  tools = Array.isArray(values[1]) ? values[1] : [];
  const logs = values[2] && Array.isArray(values[2].lines) ? values[2].lines : [];
  setRuntimeState(status);
  const online = status.service === "running";
  const paused = Boolean(status.paused);
  const readyTools = tools.filter(function (tool) { return String(tool.state).toLowerCase() === "available"; }).length;
  const firefoxReady = Boolean(status.firefox && status.firefox.extension_ready);
  const activity = logs.slice(-5).reverse().map(function (line) {
    let item = {};
    try { item = JSON.parse(line); } catch (_) { item = { message: line }; }
    const label = item.event || item.message || item.target || "Runtime event";
    const detail = [item.component, item.level, item.operation].filter(Boolean).join(" · ");
    return '<div class="activity-item"><span class="activity-dot"></span><div><strong>' + esc(label) + '</strong><small>' + esc(detail || "Local runtime") + '</small></div><span class="activity-time">' + esc(item.timestamp || "") + '</span></div>';
  }).join("");
  const hero = '<article class="card hero-card"><div class="hero-overline">LOCAL EXECUTION PLANE · ' + (online ? "ACTIVE" : "IDLE") + '</div>' +
    '<h2>' + (online ? "Your computer. Connected to your AI workflow." : "Your local control plane is ready.") + '</h2>' +
    '<p>MCPNexus keeps reasoning in the cloud and runs approved computer operations locally through one shared Rust Core. Your machine stays the execution authority.</p>' +
    '<div class="hero-actions">' +
    (online && !paused ? button("Pause service", "pause", "primary") : online ? button("Resume service", "resume", "primary") : button("Start runtime", "start", "primary")) +
    button("Open MCP tools", "go-tools", "secondary") + (online ? button("Restart", "restart", "ghost") : "") +
    '</div><div class="hero-orbit" aria-hidden="true"><svg viewBox="0 0 64 64"><path d="M32 6 54 18v28L32 58 10 46V18L32 6Z"/><path d="M22 40V24h5l10 12V24h5v16h-5L27 28v12h-5Z"/><circle cx="32" cy="32" r="26" stroke-dasharray="2 5" opacity=".35"/></svg></div></article>';
  content.innerHTML = '<div class="page-stack"><div class="grid">' + hero +
    metric("CORE DAEMON", online ? (paused ? "Paused" : "Running") : "Stopped", "Shared Rust runtime · " + (status.version || "version unavailable"), '<svg viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="16" rx="3"/><path d="M9 9h6v6H9z"/></svg>') +
    metric("RELAY BRIDGE", status.relay || "Unknown", "Outbound Cloudflare connection", '<svg viewBox="0 0 24 24"><path d="M4 14h13a3 3 0 0 0 .4-6A6 6 0 0 0 6 8.5 3.3 3.3 0 0 0 4 14Z"/></svg>') +
    metric("FIREFOX BRIDGE", firefoxReady ? "Connected" : "Waiting", "Native Messaging · real browser session", '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.5"/><path d="M7 8c3-2 7-1 9 2"/></svg>') +
    metric("AVAILABLE TOOLS", readyTools + " / " + tools.length, "Detected from the shared Tool Registry", '<svg viewBox="0 0 24 24"><path d="m12 3 9 5v8l-9 5-9-5V8l9-5Z"/><path d="m8 10 4 2 4-2"/></svg>') +
    '</div><div class="grid">' +
    '<article class="card span-7"><h2 class="card-title">Recent activity</h2><div class="activity-list">' + (activity || '<div class="empty">No runtime events have been recorded yet.</div>') + '</div></article>' +
    '<article class="card span-5"><h2 class="card-title">Runtime snapshot</h2><div class="data-list">' +
    '<div class="data-row"><span>MCP dispatcher</span><strong>' + esc(status.mcp || "Unknown") + '</strong></div>' +
    '<div class="data-row"><span>Security mode</span><strong>' + esc(status.security_mode || "Unknown") + '</strong></div>' +
    '<div class="data-row"><span>Engine profile</span><strong>' + esc(status.engines || "Not reported") + '</strong></div>' +
    '<div class="data-row"><span>Local IPC</span><strong>' + esc(status.socket || "Unavailable") + '</strong></div></div>' +
    '<div class="actions">' + button("View connections", "go-connections") + button("View logs", "go-logs") + '</div></article></div></div>';
}
async function renderTools(filter) {
  tools = await call("list_tools");
  if (!Array.isArray(tools)) tools = [];
  const term = String(filter || "").toLowerCase();
  const filtered = tools.filter(function (tool) {
    return String(tool.name).toLowerCase().includes(term) || String(tool.description).toLowerCase().includes(term) || String(tool.engine).toLowerCase().includes(term);
  });
  const available = tools.filter(function (tool) { return String(tool.state).toLowerCase() === "available"; }).length;
  content.innerHTML = '<div class="page-stack"><div class="section-head"><div><h2>MCP Tool Registry</h2><p>One registry powers local management, MCP discovery and invocation.</p></div>' +
    badge(available + " AVAILABLE", "") + '</div><article class="card span-12"><div class="field"><label for="tool-search">Search by name, engine or description</label><input class="input" id="tool-search" placeholder="Search registered tools…" value="' + esc(filter || "") + '"></div>' +
    '<div class="row"><span class="muted" id="tool-count">Showing ' + filtered.length + ' of ' + tools.length + ' tools</span>' + button("Refresh registry", "refresh") + '</div>' +
    '<div class="table-wrap" style="margin-top:13px"><table class="table"><thead><tr><th>Tool</th><th>Engine</th><th>Availability</th><th>Actions</th></tr></thead><tbody id="tool-rows">' +
    (filtered.length ? toolRows(filtered) : '<tr><td colspan="4"><div class="empty">No tools match this search.</div></td></tr>') + '</tbody></table></div></article>' +
    '<article class="card span-12"><h2 class="card-title">Manual tool invocation</h2><p class="muted">Calls execute through the local Core and respect current tool availability and remote-control policy.</p><div class="split">' +
    '<div class="field"><label for="invoke-name">Tool name</label><input id="invoke-name" class="input" placeholder="system_info"></div>' +
    '<div class="field"><label for="invoke-args">Arguments (JSON object)</label><textarea id="invoke-args" class="textarea">{}</textarea></div></div>' +
    '<div class="actions">' + button("Execute locally", "invoke", "primary") + '</div><pre id="invoke-result" class="pre" hidden></pre></article></div>';
}
async function renderCloudflare() {
  const values = await Promise.all([maybe("cloudflare_status", {}, null), maybe("get_config", {}, "")]);
  const health = values[0];
  const config = values[1] || "";
  const endpoint = (config.match(/endpoint\s*=\s*"(.*?)"/) || [null, ""])[1];
  const localOnline = health && health.local_daemon === "online";
  content.innerHTML = '<div class="page-stack"><div class="grid">' +
    '<article class="card span-8"><div class="row"><h2 class="card-title">Worker relay</h2>' + badge(health ? (localOnline ? "DAEMON ONLINE" : "DAEMON OFFLINE") : "HEALTH UNAVAILABLE", localOnline ? "" : "warning") + '</div>' +
    '<div class="metric-value">' + esc(health && health.service ? health.service : "No health response") + '</div><p class="muted">Your Worker and Durable Object provide the public MCP endpoint. The local daemon keeps an outbound authenticated WebSocket open; local tools never execute in Cloudflare.</p>' +
    '<div class="actions">' + button("Deploy Worker", "deploy", "primary") + button("Refresh health", "refresh") + '</div></article>' +
    '<article class="card span-4"><div class="metric-label">IN-FLIGHT REQUESTS</div><div class="metric-value">' + esc(health && health.active_requests !== undefined ? health.active_requests : "—") + '</div><p class="metric-note">Requests currently waiting at the relay.</p>' + badge(health ? "HEALTH RESPONDED" : "NOT REACHABLE", health ? "" : "warning") + '</article>' +
    '</div><div class="grid"><article class="card span-6"><h2 class="card-title">Worker endpoint</h2><p class="muted">Enter the HTTPS base URL for the Worker deployment in your Cloudflare account.</p>' +
    '<div class="field"><label for="worker-endpoint">HTTPS base URL</label><input id="worker-endpoint" class="input" placeholder="https://mcpnexus-relay.example.workers.dev" value="' + esc(endpoint) + '"></div>' +
    '<div class="actions">' + button("Save endpoint", "save-endpoint", "primary") + '</div></article>' +
    '<article class="card span-6"><h2 class="card-title">Credential boundaries</h2><div class="data-list"><div class="data-row"><span>Daemon relay token</span><strong>Worker WebSocket only</strong></div>' +
    '<div class="data-row"><span>MCP client token</span><strong>Remote MCP clients</strong></div></div><p class="muted">The two credentials are generated and stored separately. The dashboard never displays their secret values.</p></article></div>' +
    '<article class="card span-12"><div class="row"><h2 class="card-title">Health response</h2>' + badge(health ? "LATEST RESPONSE" : "UNAVAILABLE", health ? "" : "warning") + '</div>' +
    '<pre class="pre">' + esc(health ? pretty(health) : "Configure the Worker endpoint and deploy the relay to retrieve health information.") + '</pre></article></div>';
}
async function renderFirefox() {
  const status = await maybe("tool_call", { name: "firefox_status", arguments: {} }, {});
  const ready = Boolean(status && status.extension_ready);
  content.innerHTML = '<div class="page-stack"><div class="grid"><article class="card span-8"><div class="row"><h2 class="card-title">Firefox bridge</h2>' +
    badge(ready ? "CONNECTED" : "DISCONNECTED", ready ? "" : "warning") + '</div><div class="metric-value">' + (ready ? "Extension is ready" : "Waiting for Firefox") + '</div>' +
    '<p class="muted">This bridge operates on your actual Firefox profile through WebExtension Native Messaging. Browser availability and extension readiness are reported separately by the Core.</p>' +
    '<div class="data-list"><div class="data-row"><span>Native host</span><strong>' + esc(status.native_host_connected ? "Connected" : "Not connected") + '</strong></div>' +
    '<div class="data-row"><span>Pending requests</span><strong>' + esc(status.pending_requests || 0) + '</strong></div>' +
    '<div class="data-row"><span>Last error</span><strong>' + esc(status.last_error || "None") + '</strong></div></div></article>' +
    '<article class="card span-4"><div class="metric-label">BROWSER SESSION</div><div class="metric-value">' + (ready ? "Ready" : "Offline") + '</div><p class="metric-note">Connection state from the local Native Messaging host.</p>' +
    '<div class="actions">' + button("Refresh status", "refresh") + button("List tabs", "firefox-tabs", "primary", ready ? "" : "disabled") + '</div></article></div>' +
    '<div class="grid"><article class="card span-6"><h2 class="card-title">Tab operations</h2><div class="field"><label for="firefox-tab-id">Tab ID</label><input id="firefox-tab-id" class="input" type="number" min="1" placeholder="Firefox tab ID"></div>' +
    '<div class="field"><label for="firefox-url">Navigate URL</label><input id="firefox-url" class="input" placeholder="https://example.com"></div>' +
    '<div class="actions">' + button("Activate", "firefox-activate") + button("Navigate", "firefox-navigate") + button("Close tab", "firefox-close", "danger") + button("Read page", "firefox-read") + '</div></article>' +
    '<article class="card span-6"><h2 class="card-title">Page interaction</h2><div class="field"><label for="firefox-selector">CSS selector</label><input id="firefox-selector" class="input" placeholder="button.submit"></div>' +
    '<div class="field"><label for="firefox-value">Text / form value</label><input id="firefox-value" class="input" placeholder="Visible text or form value"></div>' +
    '<div class="actions">' + button("Click element", "firefox-click") + button("Fill form", "firefox-fill", "primary") + '</div></article></div>' +
    '<article class="card span-12"><div class="row"><h2 class="card-title">Browser response</h2>' + badge("LOCAL", "neutral") + '</div><pre id="firefox-result" class="pre">' + esc(pretty(status)) + '</pre></article></div>';
}
async function renderDesktop() {
  const values = await Promise.all([
    maybe("tool_call", { name: "desktop_capabilities", arguments: {} }, null),
    maybe("tool_call", { name: "accessibility_status", arguments: {} }, null)
  ]);
  const desktop = values[0];
  const accessibility = values[1];
  const a11y = Boolean(accessibility && accessibility.available);
  const compositorReady = Boolean(desktop && desktop.compositor && desktop.compositor !== "unavailable");
  content.innerHTML = '<div class="page-stack"><div class="grid"><article class="card span-8"><div class="row"><h2 class="card-title">Sway / Wayland environment</h2>' +
    badge(compositorReady ? "COMPOSITOR DETECTED" : "CAPABILITY CHECK", compositorReady ? "" : "warning") + '</div>' +
    '<p class="muted">The Core checks the current compositor, display session and helper availability. A registered tool is not advertised to MCP when its required capability is missing.</p>' +
    '<div class="actions">' + button("Refresh capabilities", "refresh") + button("Capture screenshot", "desktop-screenshot", "primary") + button("List windows", "desktop-windows") + '</div>' +
    '<pre class="pre">' + esc(desktop ? pretty(desktop) : "Desktop capability detection is unavailable while the daemon is stopped.") + '</pre><img id="screen-preview" class="preview-image" alt="Desktop screenshot preview" hidden></article>' +
    '<article class="card span-4"><div class="row"><h2 class="card-title">Accessibility</h2>' + badge(a11y ? "AVAILABLE" : "UNAVAILABLE", a11y ? "" : "warning") + '</div>' +
    '<p class="muted">' + esc(accessibility && accessibility.error ? accessibility.error : "AT-SPI2 semantic inspection is available when the session bus and application accessibility interfaces are exposed.") + '</p>' +
    '<div class="actions">' + button("Read UI tree", "accessibility-tree", "primary") + '</div></article></div>' +
    '<div class="grid"><article class="card span-6"><h2 class="card-title">Accessible element</h2><div class="field"><label for="accessibility-element-id">Element ID (bus | object path)</label><input id="accessibility-element-id" class="input" placeholder=":1.42|/org/example/button"></div>' +
    '<div class="field"><label for="accessibility-action-name">Action name</label><input id="accessibility-action-name" class="input" placeholder="click"></div><div class="field"><label for="accessibility-text">Text to set</label><textarea id="accessibility-text" class="textarea" rows="2"></textarea></div>' +
    '<div class="actions">' + button("Inspect", "accessibility-info") + button("Focus", "accessibility-focus") + button("Read text", "accessibility-read") + button("Invoke", "accessibility-action") + button("Set text", "accessibility-set", "primary") + '</div></article>' +
    '<article class="card span-6"><h2 class="card-title">Desktop response</h2><pre id="desktop-result" class="pre">Select a diagnostic action to inspect the local desktop engine.</pre></article></div></div>';
}
async function renderTerminal() {
  const data = await call("tool_call", { name: "terminal_list", arguments: {} });
  const sessions = data && Array.isArray(data.sessions) ? data.sessions : [];
  const sessionCards = sessions.map(function (session) {
    const id = esc(session.session_id);
    const state = session.running ? "Running" : "Exited · " + (session.exit_code === null ? "unknown" : session.exit_code);
    return '<article class="card span-12" data-terminal-session="' + id + '"><div class="row"><h2 class="card-title">PTY Session ' + id.slice(0, 8) + '</h2>' + badge(state, session.running ? "" : "warning") + '</div>' +
      '<div class="data-row"><span>Process ID</span><strong>' + esc(session.pid) + '</strong></div><div class="actions">' + button("Read output", "terminal-read") + button("Stop process group", "terminal-stop", "danger") + button("Close session", "terminal-close") + '</div>' +
      '<pre class="pre" id="terminal-output-' + id + '">Output is not loaded. Select Read output.</pre><div class="field"><label for="terminal-input-' + id + '">Send input</label><textarea class="textarea" id="terminal-input-' + id + '" rows="2" placeholder="Send input to the running PTY"></textarea></div>' +
      '<div class="split"><div class="field"><label for="terminal-rows-' + id + '">Rows</label><input id="terminal-rows-' + id + '" class="input" type="number" min="5" max="200" value="' + esc(session.rows || 24) + '"></div><div class="field"><label for="terminal-cols-' + id + '">Columns</label><input id="terminal-cols-' + id + '" class="input" type="number" min="10" max="500" value="' + esc(session.cols || 100) + '"></div></div>' +
      '<div class="actions">' + button("Send input + Enter", "terminal-send", "primary") + button("Send Ctrl+C", "terminal-interrupt") + button("Resize PTY", "terminal-resize") + '</div></article>';
  }).join("");
  content.innerHTML = '<div class="page-stack"><div class="grid"><article class="card span-12"><h2 class="card-title">Start a managed process</h2><div class="split">' +
    '<div class="field"><label for="terminal-command">Program</label><input id="terminal-command" class="input" value="bash" autocomplete="off"></div>' +
    '<div class="field"><label for="terminal-args">Arguments (JSON array)</label><input id="terminal-args" class="input" value="[]" spellcheck="false"></div></div>' +
    '<div class="field"><label for="terminal-cwd">Working directory (optional)</label><input id="terminal-cwd" class="input" placeholder="/home/user/project"></div>' +
    '<div class="split"><div class="field"><label for="terminal-rows">Initial rows</label><input id="terminal-rows" class="input" type="number" min="5" max="200" value="24"></div><div class="field"><label for="terminal-cols">Initial columns</label><input id="terminal-cols" class="input" type="number" min="10" max="500" value="100"></div></div>' +
    '<div class="actions">' + button("Start PTY session", "terminal-start", "primary") + button("Refresh sessions", "terminal-refresh") + '</div>' +
    '<p class="muted">Each session owns a real pseudo-terminal. Programs run with the current user’s permissions. Only start software you trust.</p></article>' +
    '<div class="section-head"><div><h2>Managed sessions</h2><p>' + sessions.length + ' active or retained session(s).</p></div></div>' +
    (sessionCards || '<article class="card span-12"><div class="empty">No managed terminal sessions are currently registered.</div></article>') + '</div></div>';
}
async function renderConnections() {
  const values = await Promise.all([
    maybe("mcp_status", {}, null), maybe("mcp_clients", {}, null),
    maybe("cloudflare_status", {}, null), maybe("tool_call", { name: "firefox_status", arguments: {} }, null)
  ]);
  const mcp = values[0], clients = values[1], cloudflare = values[2], firefox = values[3];
  content.innerHTML = '<div class="page-stack"><div class="grid">' +
    '<article class="card span-6"><h2 class="card-title">MCP endpoint</h2>' + badge(mcp ? "STATUS AVAILABLE" : "UNAVAILABLE", mcp ? "" : "warning") + '<pre class="pre">' + esc(mcp ? pretty(mcp) : "MCP status is unavailable.") + '</pre></article>' +
    '<article class="card span-6"><h2 class="card-title">Cloudflare relay</h2>' + badge(cloudflare && cloudflare.local_daemon === "online" ? "DAEMON ONLINE" : "OFFLINE / UNKNOWN", cloudflare && cloudflare.local_daemon === "online" ? "" : "warning") + '<pre class="pre">' + esc(cloudflare ? pretty(cloudflare) : "Cloudflare health is unavailable.") + '</pre></article>' +
    '<article class="card span-6"><h2 class="card-title">Firefox Native Messaging</h2>' + badge(firefox && firefox.extension_ready ? "EXTENSION READY" : "DISCONNECTED", firefox && firefox.extension_ready ? "" : "warning") + '<pre class="pre">' + esc(firefox ? pretty(firefox) : "Firefox status is unavailable.") + '</pre></article>' +
    '<article class="card span-6"><h2 class="card-title">MCP client visibility</h2><p class="muted">The configured Streamable HTTP mode is stateless. The relay reports in-flight requests, not named persistent client sessions.</p><pre class="pre">' + esc(clients ? pretty(clients) : "Client visibility is unavailable.") + '</pre></article></div></div>';
}
function parseLog(line) { try { return JSON.parse(line); } catch (_) { return { message: line }; } }
function activityRows(lines) {
  return lines.slice().reverse().map(function (line) {
    const item = parseLog(line);
    const label = item.event || item.message || item.target || "Runtime event";
    const level = String(item.level || item.severity || "info").toLowerCase();
    const tone = level === "error" ? "danger" : level === "warn" || level === "warning" ? "warning" : "";
    const detail = [item.component, item.operation, item.error].filter(Boolean).join(" · ");
    return '<div class="activity-item"><span class="activity-dot"></span><div><strong>' + esc(label) + '</strong><small>' + esc(detail || line) + '</small></div><span class="activity-time">' + badge(level, tone) + '</span></div>';
  }).join("");
}
async function renderActivity() {
  const data = await call("get_logs", { lines: 300 });
  const lines = data && Array.isArray(data.lines) ? data.lines : [];
  content.innerHTML = '<div class="page-stack"><article class="card span-12"><div class="section-head"><div><h2>Recent activity</h2><p>Events are derived from the structured local runtime log.</p></div>' +
    badge(lines.length + " EVENTS", "neutral") + '</div><div class="activity-list">' + (activityRows(lines) || '<div class="empty">No activity has been recorded yet.</div>') + '</div></article></div>';
}
async function renderLogs() {
  const data = await call("get_logs", { lines: 500 });
  const lines = data && Array.isArray(data.lines) ? data.lines : [];
  content.innerHTML = '<div class="page-stack"><article class="card span-12"><div class="section-head"><div><h2>Runtime logs</h2><p>Latest 500 structured log entries from the local Core.</p></div>' +
    badge(lines.length + " LINES", "neutral") + '</div><pre class="pre">' + esc(lines.join("\n") || "No log entries yet.") + '</pre></article></div>';
}
async function renderSettings() {
  const values = await Promise.all([maybe("get_config", {}, ""), maybe("get_status", {}, {})]);
  const config = values[0] || "", status = values[1] || {};
  const trusted = status.security_mode === "trusted";
  content.innerHTML = '<div class="page-stack"><div class="grid"><article class="card span-12"><div class="row"><h2 class="card-title">Remote-control policy</h2>' +
    badge(trusted ? "TRUSTED MODE" : "RESTRICTED MODE", trusted ? "warning" : "") + '</div><p class="muted">Restricted mode blocks selected remote mutations by default. Trusted mode permits authenticated MCP clients to invoke enabled mutating tools as the local user. This is a broad trust switch, not per-client authorization.</p>' +
    '<div class="actions">' + button("Enable trusted mode", "security-trust", "danger") + button("Restrict remote control", "security-restrict", "primary") + '</div></article>' +
    '<article class="card span-12"><div class="row"><h2 class="card-title">Local configuration</h2>' + badge("SECRETS MASKED", "") + '</div><p class="muted">The Core masks both Cloudflare credentials before returning configuration to the dashboard.</p><pre class="pre">' + esc(config || "Configuration is unavailable while the daemon is stopped.") + '</pre></article>' +
    '<article class="card span-12"><h2 class="card-title">Runtime lifecycle</h2><p class="muted">The dashboard manages the same independent daemon used by the CLI.</p><div class="actions">' +
    button("Start", "start", "primary") + button("Pause", "pause") + button("Resume", "resume") + button("Restart", "restart") + button("Stop", "stop", "danger") + '</div></article></div></div>';
}
async function render(page) {
  currentPage = page || currentPage;
  const meta = pageMeta[currentPage] || pageMeta.overview;
  document.querySelectorAll(".nav-item").forEach(function (item) {
    const active = item.dataset.page === currentPage;
    item.classList.toggle("active", active);
    if (active) item.setAttribute("aria-current", "page");
    else item.removeAttribute("aria-current");
  });
  title.textContent = meta.title; description.textContent = meta.description; kicker.textContent = meta.kicker;
  content.classList.remove("page-enter");
  content.innerHTML = '<div class="loading-state"><span class="loading-orbit"></span><span>Loading ' + esc(meta.title.toLowerCase()) + '…</span></div>';
  try {
    if (currentPage === "overview") await renderOverview();
    else if (currentPage === "tools") await renderTools("");
    else if (currentPage === "cloudflare") await renderCloudflare();
    else if (currentPage === "firefox") await renderFirefox();
    else if (currentPage === "desktop") await renderDesktop();
    else if (currentPage === "terminal") await renderTerminal();
    else if (currentPage === "connections") await renderConnections();
    else if (currentPage === "activity") await renderActivity();
    else if (currentPage === "logs") await renderLogs();
    else if (currentPage === "settings") await renderSettings();
    else await renderOverview();
  } catch (error) {
    content.innerHTML = '<article class="card span-12"><div class="row"><h2 class="card-title">Unable to load this view</h2>' + badge("ERROR", "danger") + '</div><p class="muted">' + esc(String(error)) + '</p>' + button("Retry", "refresh", "primary") + '</article>';
  }
  content.classList.add("page-enter");
}
async function runTool(name, args, outputSelector) {
  try {
    const result = await call("tool_call", { name: name, arguments: args || {} });
    const output = q(outputSelector);
    if (output) { output.hidden = false; output.textContent = pretty(result); }
    return result;
  } catch (error) {
    const output = q(outputSelector);
    if (output) { output.hidden = false; output.textContent = String(error); }
    throw error;
  }
}
document.querySelector("#navigation").addEventListener("click", function (event) {
  const item = event.target.closest("[data-page]");
  if (item) render(item.dataset.page);
});
document.querySelector("#refresh").addEventListener("click", function () { render(currentPage); });
content.addEventListener("input", function (event) {
  if (event.target.id === "tool-search") {
    const filter = event.target.value.toLowerCase();
    const filtered = tools.filter(function (tool) {
      return String(tool.name).toLowerCase().includes(filter) || String(tool.description).toLowerCase().includes(filter) || String(tool.engine).toLowerCase().includes(filter);
    });
    const rows = q("#tool-rows");
    if (rows) rows.innerHTML = filtered.length ? toolRows(filtered) : '<tr><td colspan="4"><div class="empty">No tools match this search.</div></td></tr>';
    const count = q("#tool-count");
    if (count) count.textContent = "Showing " + filtered.length + " of " + tools.length + " tools";
  }
});
content.addEventListener("click", async function (event) {
  const target = event.target.closest("button");
  if (!target || target.disabled) return;
  const action = target.dataset.action;
  try {
    if (action === "refresh") { await render(currentPage); return; }
    if (action === "go-tools") { await render("tools"); return; }
    if (action === "go-connections") { await render("connections"); return; }
    if (action === "go-logs") { await render("logs"); return; }
    if (action === "start" || action === "stop" || action === "restart" || action === "pause" || action === "resume") {
      const command = action === "start" ? "daemon_start" : action === "stop" ? "daemon_stop" : action === "restart" ? "daemon_restart" : action === "pause" ? "daemon_pause" : "daemon_resume";
      notify(await call(command));
      await render(currentPage);
      return;
    }
    if (action === "security-trust" || action === "security-restrict") {
      const mode = action === "security-trust" ? "trusted" : "restricted";
      if (mode === "trusted" && !window.confirm("Enable trusted remote control? Authenticated MCP clients may modify files, execute programs and control desktop/browser applications as your local user.")) return;
      await call("security_set_mode", { mode: mode });
      notify("Security mode updated.");
      await renderSettings();
      return;
    }
    if (action === "deploy") { notify(await call("cloudflare_deploy")); await renderCloudflare(); return; }
    if (action === "save-endpoint") {
      const endpoint = q("#worker-endpoint").value.trim();
      if (!endpoint.startsWith("https://")) throw new Error("Enter a valid HTTPS Worker endpoint.");
      notify(await call("cloudflare_configure", { endpoint: endpoint }));
      await renderCloudflare();
      return;
    }
    if (action === "terminal-refresh") { await renderTerminal(); return; }
    if (action === "terminal-start") {
      const command = q("#terminal-command").value.trim();
      const rawArgs = q("#terminal-args").value || "[]";
      const cwd = q("#terminal-cwd").value.trim();
      if (!command) throw new Error("Program is required.");
      const args = JSON.parse(rawArgs);
      if (!Array.isArray(args) || args.some(function (value) { return typeof value !== "string"; })) throw new Error("Arguments must be a JSON array of strings.");
      const rows = Number(q("#terminal-rows").value);
      const cols = Number(q("#terminal-cols").value);
      if (!Number.isInteger(rows) || rows < 5 || rows > 200) throw new Error("Rows must be between 5 and 200.");
      if (!Number.isInteger(cols) || cols < 10 || cols > 500) throw new Error("Columns must be between 10 and 500.");
      const payload = { command: command, args: args, rows: rows, cols: cols };
      if (cwd) payload.cwd = cwd;
      const result = await call("tool_call", { name: "terminal_start", arguments: payload });
      notify("Session started · " + result.session_id);
      await renderTerminal();
      return;
    }
    if (action === "terminal-read" || action === "terminal-send" || action === "terminal-interrupt" || action === "terminal-resize" || action === "terminal-stop" || action === "terminal-close") {
      const session = target.closest("[data-terminal-session]");
      if (!session) return;
      const id = session.dataset.terminalSession;
      if (action === "terminal-read") {
        const result = await call("tool_call", { name: "terminal_read", arguments: { session_id: id } });
        const output = q("#terminal-output-" + id);
        if (output) output.textContent = result.output || "(no new output)";
        return;
      }
      if (action === "terminal-send" || action === "terminal-interrupt") {
        const input = q("#terminal-input-" + id);
        const value = action === "terminal-interrupt"
          ? "\u0003"
          : (input ? (input.value.endsWith("\n") ? input.value : input.value + "\n") : "\n");
        const result = await call("tool_call", { name: "terminal_send_input", arguments: { session_id: id, input: value } });
        if (input && action === "terminal-send") input.value = "";
        notify(action === "terminal-interrupt" ? "Sent Ctrl+C to the PTY." : "Sent " + result.sent_bytes + " byte(s), including Enter.");
        return;
      }
      if (action === "terminal-resize") {
        const rows = Number(q("#terminal-rows-" + id).value);
        const cols = Number(q("#terminal-cols-" + id).value);
        const result = await call("tool_call", { name: "terminal_resize", arguments: { session_id: id, rows: rows, cols: cols } });
        notify("PTY resized to " + result.cols + " × " + result.rows + ".");
        return;
      }
      if (action === "terminal-stop") {
        await call("tool_call", { name: "terminal_stop", arguments: { session_id: id } });
        notify("Stop signal sent.");
        await renderTerminal();
        return;
      }
      await call("tool_call", { name: "terminal_close", arguments: { session_id: id } });
      notify("Session closed.");
      await renderTerminal();
      return;
    }
    if (action && action.indexOf("firefox-") === 0) {
      const tabField = q("#firefox-tab-id");
      const tabId = Number(tabField && tabField.value);
      const selectorField = q("#firefox-selector");
      const valueField = q("#firefox-value");
      const urlField = q("#firefox-url");
      const selector = selectorField ? selectorField.value : "";
      const value = valueField ? valueField.value : "";
      const url = urlField ? urlField.value : "";
      const mapping = {
        "firefox-tabs": ["firefox_tabs_list", {}],
        "firefox-activate": ["firefox_tab_activate", { tab_id: tabId }],
        "firefox-navigate": ["firefox_tab_navigate", { tab_id: tabId, url: url }],
        "firefox-close": ["firefox_tab_close", { tab_id: tabId }],
        "firefox-read": ["firefox_page_read", { tab_id: tabId }],
        "firefox-click": ["firefox_element_click", { tab_id: tabId, selector: selector, text: value }],
        "firefox-fill": ["firefox_form_fill", { tab_id: tabId, selector: selector, value: value }]
      };
      const entry = mapping[action];
      if (!entry) return;
      await runTool(entry[0], entry[1], "#firefox-result");
      if (action === "firefox-tabs") notify("Firefox tabs loaded.");
      return;
    }
    if (action && action.indexOf("desktop-") === 0) {
      if (action === "desktop-screenshot") {
        const result = await call("tool_call", { name: "desktop_screenshot", arguments: {} });
        const image = q("#screen-preview");
        if (image && result && result.data_base64) {
          image.src = "data:" + (result.mime_type || "image/png") + ";base64," + result.data_base64;
          image.hidden = false;
        }
        const output = q("#desktop-result");
        if (output) output.textContent = "Screenshot captured · " + (result.size_bytes || 0) + " bytes";
        return;
      }
      if (action === "desktop-windows") { await runTool("desktop_windows_list", {}, "#desktop-result"); return; }
    }
    if (action && action.indexOf("accessibility-") === 0) {
      const idField = q("#accessibility-element-id");
      const nameField = q("#accessibility-action-name");
      const textField = q("#accessibility-text");
      const id = idField ? idField.value : "";
      const actionName = nameField ? nameField.value : "";
      const textValue = textField ? textField.value : "";
      const mapping = {
        "accessibility-tree": ["accessibility_tree", { max_depth: 8, max_nodes: 200 }],
        "accessibility-info": ["accessibility_element_info", { element_id: id }],
        "accessibility-focus": ["accessibility_focus", { element_id: id }],
        "accessibility-read": ["accessibility_read_text", { element_id: id }],
        "accessibility-action": ["accessibility_action", { element_id: id, action: actionName }],
        "accessibility-set": ["accessibility_set_text", { element_id: id, text: textValue }]
      };
      const entry = mapping[action];
      if (entry) {
        await runTool(entry[0], entry[1], "#desktop-result");
        if (action === "accessibility-tree") notify("Accessibility tree loaded.");
        return;
      }
    }
    if (target.dataset.toolToggle) {
      await call("set_tool_enabled", { name: target.dataset.toolToggle, enabled: target.dataset.enabled === "true" });
      notify("Tool state updated.");
      const filter = q("#tool-search") ? q("#tool-search").value : "";
      await renderTools(filter);
      return;
    }
    if (target.dataset.toolInfo) {
      const info = await call("tool_info", { name: target.dataset.toolInfo });
      if (q("#invoke-name")) q("#invoke-name").value = info.name;
      if (q("#invoke-args")) q("#invoke-args").value = "{}";
      const output = q("#invoke-result");
      if (output) { output.hidden = false; output.textContent = "Input schema:\n" + pretty(info.input_schema); }
      return;
    }
    if (target.dataset.toolRun) {
      if (q("#invoke-name")) q("#invoke-name").value = target.dataset.toolRun;
      if (q("#invoke-args")) q("#invoke-args").value = "{}";
      if (q("#invoke-name")) q("#invoke-name").focus();
      return;
    }
    if (action === "invoke") {
      const name = q("#invoke-name").value.trim();
      const args = JSON.parse(q("#invoke-args").value || "{}");
      const result = await call("tool_call", { name: name, arguments: args });
      const output = q("#invoke-result");
      output.hidden = false;
      output.textContent = pretty(result);
      return;
    }
  } catch (error) {
    notify(String(error), true);
    const output = q("#invoke-result") || q("#desktop-result") || q("#firefox-result");
    if (output && (action === "invoke" || (action && action.indexOf("desktop-") === 0) || (action && action.indexOf("firefox-") === 0))) {
      output.hidden = false;
      output.textContent = String(error);
    }
  }
});
if (listen) listen("mcpnexus:navigate", function (event) { render(event.payload); });
if (!invoke) {
  content.innerHTML = '<article class="card span-12"><h2 class="card-title">Desktop bridge unavailable</h2><p class="muted">Open this interface from the MCPNexus Tauri application. The dashboard requires the local Tauri IPC bridge.</p></article>';
} else {
  render("overview");
}
