use crate::{
    AppConfig, AppPaths, IpcAction, IpcRequest, IpcResponse, ToolRegistry, ToolState,
    firefox::FirefoxManager,
};
use serde_json::{Value, json};
use std::{
    fs, io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    sync::{Mutex, RwLock, mpsc, watch},
};
use tracing::{error, info, warn};

#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("daemon is already running")]
    AlreadyRunning,
}

struct Runtime {
    config: Mutex<AppConfig>,
    paths: AppPaths,
    registry: Arc<Mutex<ToolRegistry>>,
    relay_state: Arc<RwLock<String>>,
    paused: Arc<AtomicBool>,
    terminals: crate::engines::TerminalManager,
    firefox: FirefoxManager,
    shutdown: watch::Sender<bool>,
}

pub async fn run_daemon() -> Result<(), DaemonError> {
    let paths = AppPaths::discover()?;
    paths.ensure()?;
    let config = AppConfig::load(&paths)?;
    let relay_config = config.clone();
    let _log_guard = crate::logging::init(&paths, &config.log_level)?;

    if paths.socket_file.exists() {
        match tokio::time::timeout(
            Duration::from_millis(300),
            UnixStream::connect(&paths.socket_file),
        )
        .await
        {
            Ok(Ok(_)) => return Err(DaemonError::AlreadyRunning),
            _ => fs::remove_file(&paths.socket_file)?,
        }
    }

    let listener = UnixListener::bind(&paths.socket_file)?;
    if paths.firefox_socket_file.exists() {
        fs::remove_file(&paths.firefox_socket_file)?;
    }
    let firefox_listener = match UnixListener::bind(&paths.firefox_socket_file) {
        Ok(listener) => listener,
        Err(error) => {
            drop(listener);
            let _ = fs::remove_file(&paths.socket_file);
            return Err(DaemonError::Io(error));
        }
    };
    let (shutdown, _) = watch::channel(false);
    let registry = Arc::new(Mutex::new(
        ToolRegistry::detect(&config.disabled_tools, config.security.mode).await,
    ));
    let runtime = Arc::new(Runtime {
        registry,
        terminals: crate::engines::TerminalManager::default(),
        firefox: FirefoxManager::default(),
        relay_state: Arc::new(RwLock::new("not_configured".into())),
        paused: Arc::new(AtomicBool::new(false)),
        config: Mutex::new(config),
        paths: paths.clone(),
        shutdown: shutdown.clone(),
    });
    let relay_task = if relay_config.cloudflare.endpoint.is_some()
        && relay_config.cloudflare.relay_token.is_some()
    {
        let relay_runtime = runtime.clone();
        Some(tokio::spawn(async move {
            crate::relay::run_relay_loop(
                relay_config,
                relay_runtime.registry.clone(),
                relay_runtime.terminals.clone(),
                relay_runtime.firefox.clone(),
                relay_runtime.relay_state.clone(),
                relay_runtime.paused.clone(),
            )
            .await;
        }))
    } else {
        None
    };
    info!(event = "daemon_started", socket = %paths.socket_file.display(), version = crate::VERSION);

    let mut stop = shutdown.subscribe();
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);
    loop {
        tokio::select! {
            changed = stop.changed() => {
                if changed.is_err() || *stop.borrow() { break; }
            }
            _ = &mut ctrl_c => {
                info!(event = "daemon_signal", signal = "SIGINT");
                break;
            }
            _ = terminate.recv() => {
                info!(event = "daemon_signal", signal = "SIGTERM");
                break;
            }
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    let runtime = runtime.clone();
                    tokio::spawn(async move {
                        if let Err(err) = handle_client(stream, runtime).await {
                            warn!(event = "ipc_client_error", error = %err);
                        }
                    });
                }
                Err(err) => error!(event = "ipc_accept_error", error = %err),
            },
            accepted = firefox_listener.accept() => match accepted {
                Ok((stream, _)) => {
                    let manager = runtime.firefox.clone();
                    let registry = runtime.registry.clone();
                    tokio::spawn(async move {
                        if let Err(err) = handle_firefox_host(stream, manager, registry).await {
                            warn!(event = "firefox_host_error", error = %err);
                        }
                    });
                }
                Err(err) => error!(event = "firefox_accept_error", error = %err),
            },
        }
    }

    drop(listener);
    drop(firefox_listener);
    if let Some(relay_task) = relay_task {
        relay_task.abort();
        let _ = relay_task.await;
    }
    runtime.terminals.shutdown().await;
    let _ = fs::remove_file(&paths.socket_file);
    let _ = fs::remove_file(&paths.firefox_socket_file);
    info!(event = "daemon_stopped");
    Ok(())
}

async fn handle_firefox_host(
    stream: UnixStream,
    manager: FirefoxManager,
    registry: Arc<Mutex<ToolRegistry>>,
) -> io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let mut line = String::new();
    if reader.read_line(&mut line).await? == 0 {
        return Ok(());
    }
    let hello: Value = serde_json::from_str(&line).map_err(io::Error::other)?;
    if hello["type"] != "host_connected" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Firefox host handshake is invalid",
        ));
    }

    let (sender, mut receiver) = mpsc::channel::<String>(64);
    let connection_id = manager.attach(sender.clone()).await;
    {
        let mut registry = registry.lock().await;
        for name in [
            "firefox_tabs_list",
            "firefox_tab_activate",
            "firefox_tab_navigate",
            "firefox_tab_close",
            "firefox_page_read",
            "firefox_element_click",
            "firefox_form_fill",
        ] {
            registry.mark_unavailable(name, "Firefox Native Messaging extension is not ready");
        }
    }
    write
        .write_all(b"{\"type\":\"daemon_connected\",\"version\":\"0.1.0\"}\n")
        .await?;
    let writer = tokio::spawn(async move {
        while let Some(frame) = receiver.recv().await {
            if write.write_all(frame.as_bytes()).await.is_err()
                || write.write_all(b"\n").await.is_err()
            {
                break;
            }
        }
    });

    let mut disconnect_reason = "Firefox Native Messaging host disconnected".to_owned();
    line.clear();
    loop {
        match reader.read_line(&mut line).await {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                disconnect_reason = format!("Firefox bridge socket error: {error}");
                break;
            }
        }
        let frame: Value = match serde_json::from_str(&line) {
            Ok(frame) => frame,
            Err(error) => {
                disconnect_reason = format!("invalid Firefox bridge frame: {error}");
                break;
            }
        };
        match frame["type"].as_str().unwrap_or_default() {
            "ready" => {
                if manager.mark_ready(&connection_id).await {
                    let mut registry = registry.lock().await;
                    for name in [
                        "firefox_tabs_list",
                        "firefox_tab_activate",
                        "firefox_tab_navigate",
                        "firefox_tab_close",
                        "firefox_page_read",
                        "firefox_element_click",
                        "firefox_form_fill",
                    ] {
                        registry.mark_available(name);
                    }
                }
            }
            "response" => {
                if let Some(id) = frame["id"].as_str() {
                    manager
                        .resolve(
                            &connection_id,
                            id,
                            frame.get("payload").cloned().unwrap_or(Value::Null),
                        )
                        .await;
                }
            }
            "error" => {
                manager
                    .set_error(
                        &connection_id,
                        frame["message"]
                            .as_str()
                            .unwrap_or("Firefox extension reported an error")
                            .to_owned(),
                    )
                    .await;
            }
            _ => {}
        }
        line.clear();
    }

    let disconnected = manager.disconnect(&connection_id, disconnect_reason).await;
    if disconnected {
        let mut registry = registry.lock().await;
        for name in [
            "firefox_tabs_list",
            "firefox_tab_activate",
            "firefox_tab_navigate",
            "firefox_tab_close",
            "firefox_page_read",
            "firefox_element_click",
            "firefox_form_fill",
        ] {
            registry.mark_unavailable(name, "Firefox Native Messaging extension is not connected");
        }
    }
    drop(sender);
    let _ = writer.await;
    Ok(())
}

async fn handle_client(stream: UnixStream, runtime: Arc<Runtime>) -> io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let mut line = String::new();
    while reader.read_line(&mut line).await? > 0 {
        let response = match serde_json::from_str::<IpcRequest>(&line) {
            Ok(request) => dispatch(request, &runtime).await,
            Err(err) => {
                IpcResponse::failure("invalid".into(), format!("invalid IPC request: {err}"))
            }
        };
        let mut bytes = serde_json::to_vec(&response).map_err(io::Error::other)?;
        bytes.push(b'\n');
        write.write_all(&bytes).await?;
        line.clear();
    }
    Ok(())
}

async fn dispatch(request: IpcRequest, runtime: &Runtime) -> IpcResponse {
    let id = request.id;
    match request.action {
        IpcAction::Status => {
            let relay = runtime.relay_state.read().await.clone();
            let firefox = runtime.firefox.status().await;
            let security_mode = runtime.config.lock().await.security.mode.as_str();
            IpcResponse::success(
                id,
                json!({
                    "service": "running",
                    "version": crate::VERSION,
                    "socket": runtime.paths.socket_file,
                    "relay": relay,
                    "paused": runtime.paused.load(Ordering::Relaxed),
                    "firefox": firefox,
                    "security_mode": security_mode,
                    "mcp": "dispatcher_ready",
                    "engines": "system_files_process_terminal_sway_partial"
                }),
            )
        }
        IpcAction::SecurityStatus => {
            let config = runtime.config.lock().await;
            IpcResponse::success(
                id,
                json!({
                    "mode":config.security.mode.as_str(),
                    "remote_control_enabled":config.security.mode == crate::config::SecurityMode::Trusted,
                    "restricted_tools":crate::registry::restricted_remote_tool_names()
                }),
            )
        }
        IpcAction::SecuritySetMode { mode } => {
            let config_snapshot = {
                let mut config = runtime.config.lock().await;
                config.security.mode = mode;
                if let Err(error) = config.save(&runtime.paths) {
                    return IpcResponse::failure(
                        id,
                        format!("failed to save security mode: {error}"),
                    );
                }
                config.clone()
            };
            let mut registry = ToolRegistry::detect(
                &config_snapshot.disabled_tools,
                config_snapshot.security.mode,
            )
            .await;
            if runtime.firefox.status().await["extension_ready"]
                .as_bool()
                .unwrap_or(false)
            {
                for name in [
                    "firefox_tabs_list",
                    "firefox_tab_activate",
                    "firefox_tab_navigate",
                    "firefox_tab_close",
                    "firefox_page_read",
                    "firefox_element_click",
                    "firefox_form_fill",
                ] {
                    registry.mark_available(name);
                }
            }
            *runtime.registry.lock().await = registry;
            IpcResponse::success(
                id,
                json!({
                    "mode":mode.as_str(),
                    "remote_control_enabled":mode == crate::config::SecurityMode::Trusted
                }),
            )
        }
        IpcAction::Pause => {
            runtime.paused.store(true, Ordering::Relaxed);
            info!(event = "daemon_paused");
            IpcResponse::success(id, json!({"service":"paused","paused":true}))
        }
        IpcAction::Resume => {
            runtime.paused.store(false, Ordering::Relaxed);
            info!(event = "daemon_resumed");
            IpcResponse::success(id, json!({"service":"running","paused":false}))
        }
        IpcAction::Shutdown => {
            let _ = runtime.shutdown.send(true);
            IpcResponse::success(id, json!({"service":"stopping"}))
        }
        IpcAction::Logs { lines } => {
            let path = runtime.paths.log_dir.join("mcpnexus.log");
            let content = fs::read_to_string(path).unwrap_or_default();
            let tail: Vec<&str> = content.lines().rev().take(lines.min(500)).collect();
            IpcResponse::success(
                id,
                json!({"lines":tail.into_iter().rev().collect::<Vec<_>>()}),
            )
        }
        IpcAction::ToolsList => {
            let registry = runtime.registry.lock().await;
            IpcResponse::success(id, json!(registry.list()))
        }
        IpcAction::ToolsInfo { name } => {
            let registry = runtime.registry.lock().await;
            match registry.get(&name) {
                Some(tool) => IpcResponse::success(id, json!(tool)),
                None => IpcResponse::failure(id, format!("unknown tool: {name}")),
            }
        }
        IpcAction::ToolCall { name, arguments } => {
            if runtime.paused.load(Ordering::Relaxed) {
                return IpcResponse::failure(
                    id,
                    "MCPNexus is paused; resume the service before invoking tools",
                );
            }
            let definition = {
                let registry = runtime.registry.lock().await;
                registry.get(&name)
            };
            let Some(definition) = definition else {
                return IpcResponse::failure(id, format!("unknown tool: {name}"));
            };
            match definition.state {
                ToolState::Disabled => {
                    return IpcResponse::failure(id, format!("tool is disabled: {name}"));
                }
                ToolState::Unavailable => {
                    return IpcResponse::failure(
                        id,
                        definition
                            .reason
                            .unwrap_or_else(|| format!("tool is unavailable: {name}")),
                    );
                }
                ToolState::Available => {}
            }
            match crate::engines::execute(&name, arguments, &runtime.terminals, &runtime.firefox)
                .await
            {
                Ok(result) => IpcResponse::success(id, result),
                Err(error) => IpcResponse::failure(id, error),
            }
        }
        IpcAction::ToolsSetEnabled { name, enabled } => {
            let mut registry = runtime.registry.lock().await;
            match registry.set_enabled(&name, enabled) {
                Ok(()) => {
                    let mut config = runtime.config.lock().await;
                    if enabled {
                        config.disabled_tools.retain(|item| item != &name);
                    } else if !config.disabled_tools.contains(&name) {
                        config.disabled_tools.push(name.clone());
                    }
                    if let Err(err) = config.save(&runtime.paths) {
                        return IpcResponse::failure(
                            id,
                            format!("state changed but config save failed: {err}"),
                        );
                    }
                    IpcResponse::success(id, json!({"name":name,"enabled":enabled}))
                }
                Err(err) => IpcResponse::failure(id, err),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn firefox_host_lifecycle_and_request_correlation() {
        let manager = FirefoxManager::default();
        let registry = Arc::new(Mutex::new(ToolRegistry::new(&[])));
        let (client, server) = UnixStream::pair().unwrap();
        let handler = tokio::spawn(handle_firefox_host(
            server,
            manager.clone(),
            registry.clone(),
        ));
        let (read, mut write) = client.into_split();
        let mut reader = BufReader::new(read);
        write
            .write_all(b"{\"type\":\"host_connected\"}\n")
            .await
            .unwrap();

        let mut line = String::new();
        tokio::time::timeout(Duration::from_secs(2), reader.read_line(&mut line))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap()["type"],
            "daemon_connected"
        );

        write.write_all(b"{\"type\":\"ready\"}\n").await.unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if manager.status().await["extension_ready"]
                    .as_bool()
                    .unwrap_or(false)
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(
            registry
                .lock()
                .await
                .get("firefox_tabs_list")
                .unwrap()
                .state,
            ToolState::Available
        );

        let caller = {
            let manager = manager.clone();
            tokio::spawn(async move { manager.request("tabs.list", json!({})).await })
        };
        line.clear();
        tokio::time::timeout(Duration::from_secs(2), reader.read_line(&mut line))
            .await
            .unwrap()
            .unwrap();
        let request: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(request["method"], "tabs.list");
        let response = json!({
            "type":"response",
            "id":request["id"],
            "payload":{"ok":true,"result":[{"id":11,"title":"MCPNexus"}]}
        });
        let mut response_line = serde_json::to_vec(&response).unwrap();
        response_line.push(b'\n');
        write.write_all(&response_line).await.unwrap();
        let result = caller.await.unwrap().unwrap();
        assert_eq!(result[0]["id"], 11);

        drop(write);
        drop(reader);
        handler.await.unwrap().unwrap();
        assert_eq!(
            registry
                .lock()
                .await
                .get("firefox_tabs_list")
                .unwrap()
                .state,
            ToolState::Unavailable
        );
    }
}
