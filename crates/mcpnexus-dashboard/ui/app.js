const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const content = document.querySelector("#content");
const title = document.querySelector("#page-title");
const toast = document.querySelector("#toast");
let currentPage = "overview";
let tools = [];

function notify(message, error = false) {
  toast.textContent = message;
  toast.classList.toggle("error", error);
  toast.classList.add("show");
  setTimeout(() => toast.classList.remove("show"), 2800);
}
function esc(value) {
  return String(value ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
}
async function call(name, args) {
  try { return await invoke(name, args); }
  catch (error) { notify(String(error), true); throw error; }
}
function card(label, value, note = "") {
  return `<article class="card"><h2>${esc(label)}</h2><div class="metric">${esc(value)}</div><div class="muted">${esc(note)}</div></article>`;
}
function button(label, action, style = "secondary") {
  return `<button class="${style}" data-action="${action}">${esc(label)}</button>`;
}
async function renderOverview() {
  let status = {};
  try { status = await call("get_status"); } catch {}
  const online = status.service === "running";
  document.querySelector("#sidebar-state").textContent = online ? "Runtime online" : "Runtime offline";
  content.innerHTML = `
    <div class="grid">
      <article class="card wide"><div class="row"><h2>LOCAL RUNTIME</h2><span class="status ${online ? "" : "offline"}">${online ? "Online" : "Offline"}</span></div><div class="metric">${online ? "MCPNexus is running" : "Runtime is not running"}</div><div class="muted">The local daemon executes requests from trusted cloud MCP clients. AI reasoning stays outside this machine.</div><div class="actions">${button("Start Runtime","start","primary")}${button("Stop Runtime","stop","danger")}${button("Restart","restart")}</div></article>
      ${card("VERSION",status.version ?? "—","Shared Rust Core")}
      ${card("CLOUDFLARE RELAY",status.relay ?? "unknown","Outbound bridge state")}
      ${card("MCP DISPATCHER",status.mcp ?? "unknown","Shared tool registry")}
      ${card("ENGINE SNAPSHOT",status.engines ?? "—","Detected implementation status")}
      <article class="card"><h2>LOCAL SOCKET</h2><div class="muted">${esc(status.socket ?? "Unavailable")}</div></article>
      <article class="card full"><div class="row"><h2>PRODUCT BOUNDARY</h2><span class="status">LOCAL EXECUTION</span></div><div class="muted">MCPNexus does not run a local AI model. The cloud client requests tools; the local daemon executes them with the current user's permissions. Only connect clients and credentials you trust.</div></article>
    </div>`;
}
function toolRows(filtered) {
  return filtered.map(t => `<tr><td><div class="tool-name">${esc(t.name)}</div><div class="muted">${esc(t.description)}</div></td><td>${esc(t.engine)}</td><td><span class="status ${t.state === "available" ? "" : "offline"}">${esc(t.state)}</span></td><td><button class="secondary" data-tool-info="${esc(t.name)}">Info</button> <button class="secondary" data-tool-toggle="${esc(t.name)}" data-enabled="${t.state !== "available"}">${t.state === "available" ? "Disable" : "Enable"}</button> <button class="primary" data-tool-run="${esc(t.name)}">Run</button></td></tr>`).join("");
}
async function renderTools(filter = "") {
  tools = await call("list_tools");
  const filtered = tools.filter(t => t.name.includes(filter) || t.description.toLowerCase().includes(filter.toLowerCase()));
  content.innerHTML = `
    <div class="section-head"><h2>Registered MCP tools</h2><span class="muted" id="tool-count">${filtered.length} / ${tools.length} tools</span></div>
    <div class="field"><input class="input" id="tool-search" placeholder="Search tools…" value="${esc(filter)}"></div>
    <div class="table-wrap"><table class="table"><thead><tr><th>Tool</th><th>Engine</th><th>State</th><th>Controls</th></tr></thead><tbody id="tool-rows">${toolRows(filtered)}</tbody></table></div>
    <article class="card full" style="margin-top:16px"><h2>Tool invocation</h2><div class="field"><label>Selected tool</label><input id="invoke-name" class="input" placeholder="tool_name"></div><div class="field"><label>Arguments (JSON)</label><textarea id="invoke-args" class="textarea">{}</textarea></div><div class="actions">${button("Execute locally","invoke","primary")}</div><pre id="invoke-result" class="pre" hidden></pre></article>`;
}
async function renderCloudflare() {
  let health = null; try { health = await call("cloudflare_status"); } catch {}
  const cfg = await call("get_config");
  const endpoint = (cfg.match(/endpoint\s*=\s*"(.*?)"/) || [,""])[1];
  content.innerHTML = `
    <div class="grid">
      <article class="card wide"><div class="row"><h2>WORKER RELAY</h2><span class="status ${health?.local_daemon === "online" ? "" : "offline"}">${esc(health?.local_daemon ?? "Unknown")}</span></div><div class="metric">${esc(health?.service ?? "No health data")}</div><div class="muted">A user-owned Cloudflare Worker and Durable Object forward MCP requests to the local outbound WebSocket bridge.</div><div class="actions">${button("Deploy Worker","deploy","primary")}${button("Refresh health","refresh")}</div></article>
      ${card("ACTIVE REQUESTS",health?.active_requests ?? "—","In-flight requests at the relay")}
      <article class="card full"><h2>Worker endpoint</h2><div class="field"><label>HTTPS base URL</label><input id="worker-endpoint" class="input" placeholder="https://mcpnexus-relay.example.workers.dev" value="${esc(endpoint)}"></div><div class="actions">${button("Save endpoint","save-endpoint","primary")}</div><div class="muted">Saving generates a local relay credential if one does not exist. Deploy uploads it to the Worker as a Wrangler secret.</div></article>
      <article class="card full"><h2>Health response</h2><pre class="pre">${esc(health ? JSON.stringify(health,null,2) : "Relay health is unavailable. Configure the endpoint and deploy the Worker.")}</pre></article>
    </div>`;
}
async function renderFirefox() {
  let status = {};
  try { status = await call("tool_call",{name:"firefox_status",arguments:{}}); } catch {}
  const ready = Boolean(status.extension_ready);
  content.innerHTML = `
    <div class="grid">
      <article class="card wide"><div class="row"><h2>FIREFOX BRIDGE</h2><span class="status ${ready ? "" : "offline"}">${ready ? "Connected" : "Disconnected"}</span></div><div class="metric">${ready ? "Extension is ready" : "Waiting for Firefox"}</div><div class="muted">Install the MCPNexus Firefox extension and keep its Native Messaging host connected to the local daemon.</div></article>
      ${card("PENDING REQUESTS",status.pending_requests ?? 0,"Correlated browser operations")}
      <article class="card full"><h2>Browser tabs</h2><div class="actions">${button("List tabs","firefox-tabs","primary")}</div><div class="field"><label>Tab ID</label><input id="firefox-tab-id" class="input" type="number" min="1" placeholder="Firefox tab ID"></div><div class="field"><label>Navigate URL</label><input id="firefox-url" class="input" placeholder="https://example.com"></div><div class="actions">${button("Activate","firefox-activate")}${button("Navigate","firefox-navigate")}${button("Close tab","firefox-close","danger")}${button("Read page","firefox-read")}</div></article>
      <article class="card full"><h2>Page interaction</h2><div class="field"><label>CSS selector</label><input id="firefox-selector" class="input" placeholder="button.submit"></div><div class="field"><label>Text / form value</label><input id="firefox-value" class="input" placeholder="Text to match or value to fill"></div><div class="actions">${button("Click element","firefox-click")}${button("Fill form control","firefox-fill")}</div><pre id="firefox-result" class="pre" hidden></pre></article>
      <article class="card full"><h2>Native host status</h2><pre class="pre">${esc(JSON.stringify(status,null,2))}</pre></article>
    </div>`;
}
async function renderLogs() {
  const result = await call("get_logs",{lines:300});
  content.innerHTML = `<div class="section-head"><h2>Runtime logs</h2>${button("Refresh","refresh")}</div><pre class="pre">${esc((result.lines ?? []).join("\n") || "No log entries yet.")}</pre>`;
}
async function renderSettings() {
  const config = await call("get_config");
  let status = {};
  try { status = await call("get_status"); } catch {}
  const mode = status.security_mode ?? "restricted";
  const trusted = mode === "trusted";
  content.innerHTML = `
    <div class="grid">
      <article class="card full"><div class="row"><h2>REMOTE-CONTROL SECURITY</h2><span class="status ${trusted ? "offline" : ""}">${trusted ? "Trusted mode" : "Restricted mode"}</span></div><div class="muted">Restricted mode blocks file writes/deletes, command execution, process termination, service management, desktop input, browser mutations and accessibility actions. Read-only tools remain available.</div><div class="actions">${button("Enable trusted mode","security-trust","danger")}${button("Restrict remote control","security-restrict","primary")}</div><p class="muted">Trusted mode gives any authenticated remote MCP client the ability to perform the enabled actions as your local user. Use it only with clients and credentials you trust.</p></article>
      <article class="card full"><h2>Local configuration</h2><div class="muted">Sensitive values are masked before the configuration is returned to the dashboard.</div><pre class="pre" style="margin-top:14px">${esc(config)}</pre></article>
      <article class="card full"><h2>Runtime management</h2><div class="actions">${button("Start","start","primary")}${button("Stop","stop","danger")}${button("Restart","restart")}</div></article>
    </div>`;
}
async function renderDesktop() {
  let result, accessibility;
  try { result = await call("tool_call",{name:"desktop_capabilities",arguments:{}}); } catch {}
  try { accessibility = await call("tool_call",{name:"accessibility_status",arguments:{}}); } catch {}
  const a11yReady = Boolean(accessibility?.available);
  content.innerHTML = `
    <div class="grid">
      <article class="card full"><h2>Sway / Wayland capabilities</h2><pre class="pre">${esc(result ? JSON.stringify(result,null,2) : "No active Sway session or capability detection is unavailable.")}</pre></article>
      <article class="card wide"><div class="row"><h2>AT-SPI2 ACCESSIBILITY</h2><span class="status ${a11yReady ? "" : "offline"}">${a11yReady ? "Available" : "Unavailable"}</span></div><div class="muted">${esc(accessibility?.error ?? "Semantic UI tree and actions are available when applications expose AT-SPI interfaces.")}</div><div class="actions">${button("Read accessibility tree","accessibility-tree","primary")}</div></article>
      <article class="card full"><h2>Accessible element</h2><div class="field"><label>Element ID (bus|object-path)</label><input id="accessibility-element-id" class="input" placeholder=":1.42|/org/example/button"></div><div class="field"><label>Action name</label><input id="accessibility-action-name" class="input" placeholder="click"></div><div class="field"><label>Text to set</label><textarea id="accessibility-text" class="textarea" rows="2"></textarea></div><div class="actions">${button("Inspect","accessibility-info")}${button("Focus","accessibility-focus")}${button("Read text","accessibility-read")}${button("Invoke action","accessibility-action")}${button("Set text","accessibility-set","primary")}</div><pre id="accessibility-result" class="pre" hidden></pre></article>
    </div>`;
}
async function renderTerminal() {
  const data = await call("tool_call",{name:"terminal_list",arguments:{}});
  const sessions = data.sessions ?? [];
  const sessionCards = sessions.map(session => {
    const id = esc(session.session_id);
    const state = session.running ? "Running" : `Exited (code ${session.exit_code ?? "unknown"})`;
    return `
      <article class="card full" data-terminal-session="${id}">
        <div class="row"><h2>SESSION ${id.slice(0,8)}</h2><span class="status ${session.running ? "" : "offline"}">${state}</span></div>
        <div class="muted">PID ${esc(session.pid)} · ${id}</div>
        <div class="actions">
          ${button("Read output","terminal-read")}
          ${button("Stop","terminal-stop","danger")}
          ${button("Close session","terminal-close")}
        </div>
        <pre class="pre" id="terminal-output-${id}">Output is not loaded. Select Read output.</pre>
        <div class="field"><label>Input</label><textarea class="textarea" id="terminal-input-${id}" rows="2" placeholder="Send text to the running process, for example a command followed by Enter"></textarea></div>
        <div class="actions">${button("Send input","terminal-send","primary")}</div>
      </article>`;
  }).join("");
  content.innerHTML = `
    <div class="grid">
      <article class="card full">
        <h2>Start a managed process</h2>
        <div class="field"><label for="terminal-command">Program</label><input class="input" id="terminal-command" value="bash" autocomplete="off"></div>
        <div class="field"><label for="terminal-args">Arguments (JSON array)</label><input class="input" id="terminal-args" value="[]" spellcheck="false"></div>
        <div class="field"><label for="terminal-cwd">Working directory (optional)</label><input class="input" id="terminal-cwd" placeholder="/home/user/project"></div>
        <div class="actions">${button("Start session","terminal-start","primary")}${button("Refresh sessions","terminal-refresh")}</div>
        <div class="muted">Processes run as the logged-in user and are not sandboxed. Only start programs you trust.</div>
      </article>
      <article class="card full"><div class="section-head"><h2>Managed sessions</h2><span class="muted">${sessions.length} session(s)</span></div></article>
      ${sessionCards || '<article class="card full"><div class="empty">No managed terminal sessions are active.</div></article>'}
    </div>`;
}
async function renderPlaceholder(page) {
  if(page === "connections") {
    let data; try { data = await call("mcp_clients"); } catch {}
    content.innerHTML = `<article class="card full"><h2>Relay connections</h2><pre class="pre">${esc(data ? JSON.stringify(data,null,2) : "Relay status unavailable.")}</pre></article>`;
  } else {
    content.innerHTML = `<article class="card full"><h2>${esc(page)}</h2><div class="empty">${esc(copy[page] ?? "This section is not available yet.")}</div></article>`;
  }
}
async function render(page = currentPage) {
  currentPage = page;
  document.querySelectorAll(".nav-item").forEach(el => el.classList.toggle("active",el.dataset.page === page));
  title.textContent = ({overview:"Overview",cloudflare:"Cloudflare Relay",desktop:"Desktop",firefox:"Firefox",terminal:"Terminal",tools:"MCP Tools",connections:"Connections",logs:"Logs",settings:"Settings"})[page];
  content.innerHTML = '<div class="loading">Loading local state…</div>';
  try {
    if(page === "overview") await renderOverview();
    else if(page === "tools") await renderTools();
    else if(page === "cloudflare") await renderCloudflare();
    else if(page === "logs") await renderLogs();
    else if(page === "settings") await renderSettings();
    else if(page === "desktop") await renderDesktop();
    else if(page === "firefox") await renderFirefox();
    else if(page === "terminal") await renderTerminal();
    else await renderPlaceholder(page);
  } catch(error) {
    content.innerHTML = `<div class="empty">${esc(error)}</div>`;
  }
}
document.querySelector("#navigation").addEventListener("click",event => {
  const item=event.target.closest("[data-page]"); if(item) render(item.dataset.page);
});
document.querySelector("#refresh").addEventListener("click",()=>render());
content.addEventListener("input",event=>{
  if(event.target.id==="tool-search") {
    const filtered=tools.filter(t=>t.name.includes(event.target.value)||t.description.toLowerCase().includes(event.target.value.toLowerCase()));
    document.querySelector("#tool-rows").innerHTML=toolRows(filtered);
    document.querySelector("#tool-count").textContent=filtered.length+" / "+tools.length+" tools";
  }
});
content.addEventListener("click",async event=>{
  const target=event.target;
  if(target.dataset.action==="start" || target.dataset.action==="stop" || target.dataset.action==="restart") {
    const cmd=target.dataset.action==="start"?"daemon_start":target.dataset.action==="stop"?"daemon_stop":"daemon_restart";
    try { notify(await call(cmd)); await render(); } catch {}
  }
  if(target.dataset.action==="refresh") render();
  if(target.dataset.action==="security-trust" || target.dataset.action==="security-restrict") {
    const mode=target.dataset.action==="security-trust" ? "trusted" : "restricted";
    if(mode==="trusted" && !confirm("Enable trusted remote control? Authenticated remote clients will be able to modify files, execute commands and control desktop/browser applications.")) return;
    try {
      await invoke("security_set_mode",{mode});
      await renderSettings();
    } catch(error) {
      alert(String(error));
    }
  }
  if(target.dataset.action?.startsWith("accessibility-")) {
    const action=target.dataset.action;
    const elementId=document.querySelector("#accessibility-element-id")?.value ?? "";
    const actionName=document.querySelector("#accessibility-action-name")?.value ?? "";
    const textValue=document.querySelector("#accessibility-text")?.value ?? "";
    const actions={
      "accessibility-tree":["accessibility_tree",{max_depth:8,max_nodes:200}],
      "accessibility-info":["accessibility_element_info",{element_id:elementId}],
      "accessibility-focus":["accessibility_focus",{element_id:elementId}],
      "accessibility-read":["accessibility_read_text",{element_id:elementId}],
      "accessibility-action":["accessibility_action",{element_id:elementId,action:actionName}],
      "accessibility-set":["accessibility_set_text",{element_id:elementId,text:textValue}]
    };
    const [name,args]=actions[action];
    try {
      const result=await call("tool_call",{name,arguments:args});
      const output=document.querySelector("#accessibility-result");
      output.hidden=false;
      output.textContent=JSON.stringify(result,null,2);
    } catch(error) {
      const output=document.querySelector("#accessibility-result");
      output.hidden=false;
      output.textContent=String(error);
    }
  }
  if(target.dataset.action==="terminal-refresh") { try { await renderTerminal(); } catch {} }
  if(target.dataset.action==="terminal-start") {
    const command=document.querySelector("#terminal-command")?.value.trim();
    const rawArgs=document.querySelector("#terminal-args")?.value ?? "[]";
    const cwd=document.querySelector("#terminal-cwd")?.value.trim() ?? "";
    try {
      if(!command) throw new Error("Program is required.");
      const args=JSON.parse(rawArgs);
      if(!Array.isArray(args) || args.some(arg=>typeof arg!=="string")) throw new Error("Arguments must be a JSON array of strings.");
      const payload={command,args};
      if(cwd) payload.cwd=cwd;
      const result=await call("tool_call",{name:"terminal_start",arguments:payload});
      notify("Terminal session started: "+result.session_id);
      await renderTerminal();
    } catch(error) { notify(String(error),true); }
  }
  if(["terminal-read","terminal-send","terminal-stop","terminal-close"].includes(target.dataset.action)) {
    const sessionId=target.closest("[data-terminal-session]")?.dataset.terminalSession;
    if(sessionId) {
      try {
        if(target.dataset.action==="terminal-read") {
          const result=await call("tool_call",{name:"terminal_read",arguments:{session_id:sessionId}});
          const output=document.getElementById("terminal-output-"+sessionId);
          if(output) output.textContent=result.output || "(no new output)";
          const state=target.closest("[data-terminal-session]")?.querySelector(".status");
          if(state) { state.textContent=result.running?"Running":`Exited (code ${result.exit_code ?? "unknown"})`; state.classList.toggle("offline",!result.running); }
        } else if(target.dataset.action==="terminal-send") {
          const input=document.getElementById("terminal-input-"+sessionId)?.value ?? "";
          const result=await call("tool_call",{name:"terminal_send_input",arguments:{session_id:sessionId,input}});
          notify(`Sent ${result.sent_bytes} byte(s).`);
        } else if(target.dataset.action==="terminal-stop") {
          await call("tool_call",{name:"terminal_stop",arguments:{session_id:sessionId}});
          notify("Stop signal sent.");
          await renderTerminal();
        } else {
          await call("tool_call",{name:"terminal_close",arguments:{session_id:sessionId}});
          notify("Terminal session closed.");
          await renderTerminal();
        }
      } catch(error) { notify(String(error),true); }
    }
  }
  if(target.dataset.action?.startsWith("firefox-")) {
    const action=target.dataset.action;
    const tabId=Number(document.querySelector("#firefox-tab-id")?.value);
    const selector=document.querySelector("#firefox-selector")?.value ?? "";
    const value=document.querySelector("#firefox-value")?.value ?? "";
    const url=document.querySelector("#firefox-url")?.value ?? "";
    const actions={
      "firefox-tabs":["firefox_tabs_list",{}],
      "firefox-activate":["firefox_tab_activate",{tab_id:tabId}],
      "firefox-navigate":["firefox_tab_navigate",{tab_id:tabId,url}],
      "firefox-close":["firefox_tab_close",{tab_id:tabId}],
      "firefox-read":["firefox_page_read",{tab_id:tabId}],
      "firefox-click":["firefox_element_click",{tab_id:tabId,selector,text:value}],
      "firefox-fill":["firefox_form_fill",{tab_id:tabId,selector,value}]
    };
    const [name,args]=actions[action];
    try {
      const result=await call("tool_call",{name,arguments:args});
      const output=document.querySelector("#firefox-result");
      output.hidden=false;
      output.textContent=JSON.stringify(result,null,2);
    } catch(error) {
      const output=document.querySelector("#firefox-result");
      output.hidden=false;
      output.textContent=String(error);
    }
  }
  if(target.dataset.action==="deploy") { try { notify(await call("cloudflare_deploy")); await renderCloudflare(); } catch {} }
  if(target.dataset.action==="save-endpoint") {
    const endpoint=document.querySelector("#worker-endpoint").value.trim();
    try { notify(await call("cloudflare_configure",{endpoint})); await renderCloudflare(); } catch {}
  }
  if(target.dataset.toolToggle) {
    try { await call("set_tool_enabled",{name:target.dataset.toolToggle,enabled:target.dataset.enabled==="true"}); await renderTools(document.querySelector("#tool-search")?.value ?? ""); } catch {}
  }
  if(target.dataset.toolInfo) {
    try {
      const data=await call("tool_info",{name:target.dataset.toolInfo});
      document.querySelector("#invoke-name").value=data.name;
      document.querySelector("#invoke-args").value="{}";
      const output=document.querySelector("#invoke-result"); output.hidden=false; output.textContent="Input schema:\n"+JSON.stringify(data.input_schema,null,2);
    } catch {}
  }
  if(target.dataset.toolRun) {
    document.querySelector("#invoke-name").value=target.dataset.toolRun;
    document.querySelector("#invoke-args").value="{}";
    document.querySelector("#invoke-name").focus();
  }
  if(target.dataset.action==="invoke") {
    const name=document.querySelector("#invoke-name").value.trim();
    try {
      const args=JSON.parse(document.querySelector("#invoke-args").value || "{}");
      const result=await call("tool_call",{name,arguments:args});
      const output=document.querySelector("#invoke-result"); output.hidden=false; output.textContent=JSON.stringify(result,null,2);
    } catch(error) { const output=document.querySelector("#invoke-result"); output.hidden=false; output.textContent=String(error); }
  }
});
listen("mcpnexus:navigate",event=>render(event.payload));
render("overview");
