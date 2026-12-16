use mcpnexus_core::{AppConfig, AppPaths, IpcAction, IpcResponse, SecurityMode, request};
use serde_json::Value;
use std::process::Stdio;
use tauri::{
    Emitter, Manager, WindowEvent,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};
use tokio::process::Command;

fn paths() -> Result<AppPaths, String> {
    AppPaths::discover().map_err(|error| error.to_string())
}

async fn ipc(action: IpcAction) -> Result<Value, String> {
    let paths = paths()?;
    let response = request(&paths.socket_file, action).await?;
    ensure_ok(response)
}

fn ensure_ok(response: IpcResponse) -> Result<Value, String> {
    if !response.ok {
        return Err(response
            .error
            .unwrap_or_else(|| "daemon request failed".into()));
    }
    Ok(response.data.unwrap_or(Value::Null))
}

async fn run_cli(args: &[&str]) -> Result<String, String> {
    let output = Command::new("mhd-mcp")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|error| format!("could not start mhd-mcp: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[tauri::command]
async fn get_status() -> Result<Value, String> {
    ipc(IpcAction::Status).await
}

#[tauri::command]
async fn list_tools() -> Result<Value, String> {
    ipc(IpcAction::ToolsList).await
}

#[tauri::command]
async fn tool_info(name: String) -> Result<Value, String> {
    ipc(IpcAction::ToolsInfo { name }).await
}

#[tauri::command]
async fn set_tool_enabled(name: String, enabled: bool) -> Result<Value, String> {
    ipc(IpcAction::ToolsSetEnabled { name, enabled }).await
}

#[tauri::command]
async fn tool_call(name: String, arguments: Value) -> Result<Value, String> {
    ipc(IpcAction::ToolCall { name, arguments }).await
}

#[tauri::command]
async fn get_logs(lines: usize) -> Result<Value, String> {
    ipc(IpcAction::Logs {
        lines: lines.clamp(1, 500),
    })
    .await
}

#[tauri::command]
async fn daemon_start() -> Result<String, String> {
    run_cli(&["start"]).await
}

#[tauri::command]
async fn daemon_stop() -> Result<String, String> {
    run_cli(&["stop"]).await
}

#[tauri::command]
async fn daemon_restart() -> Result<String, String> {
    run_cli(&["restart"]).await
}

#[tauri::command]
async fn daemon_pause() -> Result<String, String> {
    run_cli(&["pause"]).await
}

#[tauri::command]
async fn daemon_resume() -> Result<String, String> {
    run_cli(&["resume"]).await
}

#[tauri::command]
async fn security_set_mode(mode: String) -> Result<Value, String> {
    let mode = match mode.as_str() {
        "restricted" => SecurityMode::Restricted,
        "trusted" => SecurityMode::Trusted,
        _ => return Err("mode must be restricted or trusted".into()),
    };
    ipc(IpcAction::SecuritySetMode { mode }).await
}

#[tauri::command]
fn get_config() -> Result<String, String> {
    let paths = paths()?;
    AppConfig::load(&paths)
        .and_then(|config| config.masked_toml())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn cloudflare_configure(endpoint: String) -> Result<String, String> {
    let endpoint = endpoint.trim();
    if !endpoint.starts_with("https://")
        || endpoint.contains('?')
        || endpoint.contains('#')
        || endpoint.trim_end_matches('/').len() <= "https://".len()
    {
        return Err("Worker endpoint must be a base HTTPS URL without query or fragment".into());
    }
    let paths = paths()?;
    let mut config = AppConfig::load(&paths).map_err(|error| error.to_string())?;
    config.cloudflare.endpoint = Some(endpoint.trim_end_matches('/').to_owned());
    if config
        .cloudflare
        .relay_token
        .as_deref()
        .is_none_or(str::is_empty)
    {
        config.cloudflare.relay_token = Some(uuid::Uuid::new_v4().simple().to_string());
    }
    if config
        .cloudflare
        .client_token
        .as_deref()
        .is_none_or(str::is_empty)
    {
        config.cloudflare.client_token = Some(uuid::Uuid::new_v4().simple().to_string());
    }
    config.save(&paths).map_err(|error| error.to_string())?;
    Ok(
        "Cloudflare endpoint saved; separate daemon relay and MCP client credentials are ready."
            .into(),
    )
}

#[tauri::command]
async fn cloudflare_status() -> Result<Value, String> {
    let output = run_cli(&["cloudflare", "status"]).await?;
    serde_json::from_str(&output).map_err(|error| format!("invalid health response: {error}"))
}

#[tauri::command]
async fn cloudflare_deploy() -> Result<String, String> {
    run_cli(&["cloudflare", "deploy"]).await
}

#[tauri::command]
async fn mcp_status() -> Result<Value, String> {
    let output = run_cli(&["mcp", "status"]).await?;
    serde_json::from_str(&output).map_err(|error| format!("invalid MCP status response: {error}"))
}

#[tauri::command]
async fn mcp_clients() -> Result<Value, String> {
    let output = run_cli(&["mcp", "clients"]).await?;
    serde_json::from_str(&output).map_err(|error| format!("invalid MCP client response: {error}"))
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_status,
            list_tools,
            tool_info,
            set_tool_enabled,
            tool_call,
            get_logs,
            daemon_start,
            daemon_stop,
            daemon_restart,
            daemon_pause,
            daemon_resume,
            get_config,
            security_set_mode,
            cloudflare_configure,
            cloudflare_status,
            cloudflare_deploy,
            mcp_status,
            mcp_clients
        ])
        .setup(|app| {
            let open = MenuItem::with_id(app, "open", "Open Dashboard", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "Pause Service", true, None::<&str>)?;
            let resume = MenuItem::with_id(app, "resume", "Resume Service", true, None::<&str>)?;
            let restart = MenuItem::with_id(app, "restart", "Restart Runtime", true, None::<&str>)?;
            let logs = MenuItem::with_id(app, "logs", "View Logs", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Dashboard", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &pause, &resume, &restart, &logs, &quit])?;
            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or_else(|| std::io::Error::other("missing app icon"))?;
            TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" | "logs" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                            if event.id.as_ref() == "logs" {
                                let _ = window.emit("mcpnexus:navigate", "logs");
                            }
                        }
                    }
                    "pause" | "resume" | "restart" => {
                        let action = match event.id.as_ref() {
                            "pause" => "pause",
                            "resume" => "resume",
                            _ => "restart",
                        };
                        let _ = std::process::Command::new("mhd-mcp").arg(action).spawn();
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("MCPNexus dashboard failed to start");
}
