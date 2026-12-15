use crate::{AppConfig, AppPaths, IpcAction, IpcRequest, IpcResponse, ToolRegistry, ToolState};
use serde_json::json;
use std::{fs, io, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    sync::{Mutex, RwLock, watch},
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
    terminals: crate::engines::TerminalManager,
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
    let (shutdown, _) = watch::channel(false);
    let registry = Arc::new(Mutex::new(
        ToolRegistry::detect(&config.disabled_tools).await,
    ));
    let runtime = Arc::new(Runtime {
        registry,
        terminals: crate::engines::TerminalManager::default(),
        relay_state: Arc::new(RwLock::new("not_configured".into())),
        config: Mutex::new(config),
        paths: paths.clone(),
        shutdown: shutdown.clone(),
    });
    if relay_config.cloudflare.endpoint.is_some() && relay_config.cloudflare.auth_token.is_some() {
        let relay_runtime = runtime.clone();
        tokio::spawn(async move {
            crate::relay::run_relay_loop(
                relay_config,
                relay_runtime.registry.clone(),
                relay_runtime.terminals.clone(),
                relay_runtime.relay_state.clone(),
            )
            .await;
        });
    }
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
            }
        }
    }

    drop(listener);
    let _ = fs::remove_file(&paths.socket_file);
    info!(event = "daemon_stopped");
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
            IpcResponse::success(
                id,
                json!({
                    "service": "running",
                    "version": crate::VERSION,
                    "socket": runtime.paths.socket_file,
                    "relay": relay,
                    "mcp": "dispatcher_ready",
                    "engines": "system_files_process_terminal_sway_partial"
                }),
            )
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
            match crate::engines::execute(&name, arguments, &runtime.terminals).await {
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
