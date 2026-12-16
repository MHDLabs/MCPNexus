use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use mcpnexus_core::{AppConfig, AppPaths, IpcAction, SecurityMode, request, run_daemon};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::UnixStream,
};

#[derive(Parser)]
#[command(name = "mhd-mcp", version, about = "Manage the local MCPNexus runtime")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Start,
    Daemon,
    Stop,
    Restart,
    Pause,
    Resume,
    Status,
    Logs {
        #[arg(long)]
        follow: bool,
        #[arg(short = 'n', long, default_value_t = 50)]
        lines: usize,
    },
    Cloudflare {
        #[command(subcommand)]
        command: CloudflareCommands,
    },
    Tools {
        #[command(subcommand)]
        command: ToolCommands,
    },
    Security {
        #[command(subcommand)]
        command: SecurityCommands,
    },
    Mcp {
        #[command(subcommand)]
        command: McpCommands,
    },
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
    Dashboard,
    /// Native Messaging host entry point launched by Firefox.
    NativeHost,
}
#[derive(Subcommand)]
enum CloudflareCommands {
    Setup,
    Status,
    Deploy,
    /// Print the MCP client credential for configuring a remote MCP client.
    ClientToken,
}
#[derive(Subcommand)]
enum SecurityCommands {
    Status,
    /// Enable all registered remote-control actions after explicit confirmation.
    Trust,
    /// Disable mutating remote-control actions immediately.
    Restrict,
}
#[derive(Subcommand)]
enum ToolCommands {
    List,
    Info {
        name: String,
    },
    Enable {
        name: String,
    },
    Disable {
        name: String,
    },
    Call {
        name: String,
        #[arg(long, default_value = "{}")]
        arguments: String,
    },
}
#[derive(Subcommand)]
enum McpCommands {
    Status,
    Clients,
}
#[derive(Subcommand)]
enum ConfigCommands {
    Show,
    Edit,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = AppPaths::discover().context("cannot determine MCPNexus directories")?;
    match cli.command {
        Commands::Daemon => run_daemon().await.context("daemon stopped with an error")?,
        Commands::Start => start(&paths).await?,
        Commands::Stop => stop(&paths).await?,
        Commands::Pause => print_response(&paths, IpcAction::Pause).await?,
        Commands::Resume => print_response(&paths, IpcAction::Resume).await?,
        Commands::Restart => {
            stop(&paths).await?;
            start(&paths).await?;
        }
        Commands::Status => print_response(&paths, IpcAction::Status).await?,
        Commands::Logs { follow, lines } => logs(&paths, follow, lines).await?,
        Commands::Cloudflare { command } => match command {
            CloudflareCommands::Setup => cloudflare_setup(&paths)?,
            CloudflareCommands::Status => cloudflare_status(&paths).await?,
            CloudflareCommands::Deploy => cloudflare_deploy(&paths).await?,
            CloudflareCommands::ClientToken => cloudflare_client_token(&paths)?,
        },
        Commands::Security { command } => security_command(&paths, command).await?,
        Commands::Tools { command } => match command {
            ToolCommands::List => print_response(&paths, IpcAction::ToolsList).await?,
            ToolCommands::Info { name } => {
                print_response(&paths, IpcAction::ToolsInfo { name }).await?
            }
            ToolCommands::Enable { name } => {
                print_response(
                    &paths,
                    IpcAction::ToolsSetEnabled {
                        name,
                        enabled: true,
                    },
                )
                .await?
            }
            ToolCommands::Disable { name } => {
                print_response(
                    &paths,
                    IpcAction::ToolsSetEnabled {
                        name,
                        enabled: false,
                    },
                )
                .await?
            }
            ToolCommands::Call { name, arguments } => {
                let arguments = serde_json::from_str(&arguments)?;
                print_response(&paths, IpcAction::ToolCall { name, arguments }).await?
            }
        },
        Commands::Mcp { command } => match command {
            McpCommands::Status => mcp_status(&paths).await?,
            McpCommands::Clients => mcp_clients(&paths).await?,
        },
        Commands::Config { command } => match command {
            ConfigCommands::Show => {
                let config = AppConfig::load(&paths)?;
                print!("{}", config.masked_toml()?);
            }
            ConfigCommands::Edit => edit_config(&paths)?,
        },
        Commands::NativeHost => native_host(&paths).await?,
        Commands::Dashboard => {
            Command::new("mcpnexus-dashboard")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .context("failed to start the Tauri dashboard")?;
        }
    }
    Ok(())
}

async fn start(paths: &AppPaths) -> Result<()> {
    paths.ensure()?;
    if let Ok(response) = request(&paths.socket_file, IpcAction::Status).await
        && response.ok
    {
        println!("MCPNexus is already running.");
        return Ok(());
    }
    let executable = std::env::current_exe()?;
    Command::new(executable)
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("failed to spawn daemon")?;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if let Ok(response) = request(&paths.socket_file, IpcAction::Status).await
            && response.ok
        {
            println!("MCPNexus daemon started.");
            return Ok(());
        }
    }
    bail!("daemon did not become ready; inspect the daemon log file")
}

async fn stop(paths: &AppPaths) -> Result<()> {
    let response = request(&paths.socket_file, IpcAction::Shutdown)
        .await
        .map_err(anyhow::Error::msg)?;
    ensure_ok(response)?;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if request(&paths.socket_file, IpcAction::Status)
            .await
            .is_err()
        {
            println!("MCPNexus daemon stopped.");
            return Ok(());
        }
    }
    bail!("daemon did not stop within 4 seconds")
}

async fn print_response(paths: &AppPaths, action: IpcAction) -> Result<()> {
    let response = request(&paths.socket_file, action)
        .await
        .map_err(anyhow::Error::msg)?;
    ensure_ok(response)
}

fn ensure_ok(response: mcpnexus_core::IpcResponse) -> Result<()> {
    if !response.ok {
        bail!(
            "{}",
            response
                .error
                .unwrap_or_else(|| "daemon request failed".into())
        );
    }
    if let Some(data) = response.data {
        println!("{}", serde_json::to_string_pretty(&data)?);
    }
    Ok(())
}

async fn logs(paths: &AppPaths, follow: bool, lines: usize) -> Result<()> {
    let mut last_seen: Option<String> = None;
    loop {
        let response = request(&paths.socket_file, IpcAction::Logs { lines })
            .await
            .map_err(anyhow::Error::msg)?;
        let data = response.data.unwrap_or(Value::Null);
        if let Some(items) = data.get("lines").and_then(Value::as_array) {
            let start = if follow {
                last_seen
                    .as_ref()
                    .and_then(|last| items.iter().rposition(|item| item.as_str() == Some(last)))
                    .map(|index| index + 1)
                    .unwrap_or(0)
            } else {
                0
            };
            for item in items.iter().skip(start) {
                if let Some(line) = item.as_str() {
                    println!("{line}");
                }
            }
            last_seen = items.last().and_then(Value::as_str).map(str::to_owned);
        }
        if !follow {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Ok(())
}

fn edit_config(paths: &AppPaths) -> Result<()> {
    paths.ensure()?;
    if !paths.config_file.exists() {
        AppConfig::default().save(paths)?;
    }
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    let status = Command::new(editor)
        .arg(&paths.config_file)
        .status()
        .context("failed to launch configured editor")?;
    if !status.success() {
        bail!("editor exited with {status}");
    }
    let _ = AppConfig::load(paths).context("edited configuration is invalid")?;
    Ok(())
}

fn cloudflare_template_dir(paths: &AppPaths) -> PathBuf {
    paths.data_dir.join("cloudflare")
}

fn ensure_cloudflare_template(paths: &AppPaths) -> Result<PathBuf> {
    let root = cloudflare_template_dir(paths);
    let source_dir = root.join("src");
    fs::create_dir_all(&source_dir)?;
    fs::write(
        root.join("wrangler.toml"),
        include_str!("../../../cloudflare/wrangler.toml"),
    )?;
    fs::write(
        root.join("package.json"),
        include_str!("../../../cloudflare/package.json"),
    )?;
    fs::write(
        root.join("package-lock.json"),
        include_str!("../../../cloudflare/package-lock.json"),
    )?;
    fs::write(
        root.join("tsconfig.json"),
        include_str!("../../../cloudflare/tsconfig.json"),
    )?;
    fs::write(
        root.join("README.md"),
        include_str!("../../../cloudflare/README.md"),
    )?;
    fs::write(
        source_dir.join("index.ts"),
        include_str!("../../../cloudflare/src/index.ts"),
    )?;
    Ok(root)
}

fn cloudflare_setup(paths: &AppPaths) -> Result<()> {
    paths.ensure()?;
    let template = ensure_cloudflare_template(paths)?;
    let mut config = AppConfig::load(paths)?;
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

    println!("Worker base URL (example: https://mcpnexus-relay.<account>.workers.dev).");
    println!("Leave empty to configure it later with mhd-mcp config edit.");
    print!("Worker URL: ");
    io::stdout().flush()?;
    let mut endpoint = String::new();
    io::stdin().read_line(&mut endpoint)?;
    let endpoint = endpoint.trim();
    if !endpoint.is_empty() {
        if !endpoint.starts_with("https://") {
            bail!("Worker URL must use HTTPS");
        }
        config.cloudflare.endpoint = Some(endpoint.trim_end_matches('/').to_owned());
    }
    config.save(paths)?;
    println!("Cloudflare template: {}", template.display());
    println!("Independent relay and MCP client credentials generated and stored locally.");
    println!(
        "Run mhd-mcp cloudflare deploy to deploy the Worker and upload both credential secrets."
    );
    Ok(())
}

fn cloudflare_client_token(paths: &AppPaths) -> Result<()> {
    let config = AppConfig::load(paths)?;
    let token = config
        .cloudflare
        .client_token
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            anyhow::anyhow!("run mhd-mcp cloudflare setup before requesting the client token")
        })?;
    println!("{token}");
    eprintln!(
        "Use this only as the Bearer token for trusted MCP clients. Never use or share the daemon relay token."
    );
    Ok(())
}

async fn cloudflare_status(paths: &AppPaths) -> Result<()> {
    let config = AppConfig::load(paths)?;
    let endpoint = config.cloudflare.endpoint.as_deref().ok_or_else(|| {
        anyhow::anyhow!("Worker URL is not configured; run mhd-mcp cloudflare setup")
    })?;
    let url = format!("{}/health", endpoint.trim_end_matches('/'));
    let output = tokio::process::Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "10",
            &url,
        ])
        .output()
        .await
        .context("curl is required to query Cloudflare relay status")?;
    if !output.status.success() {
        bail!(
            "Cloudflare health request failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    println!("{}", String::from_utf8_lossy(&output.stdout));
    Ok(())
}

fn upload_worker_secret(template: &Path, name: &str, value: &str) -> Result<()> {
    let mut child = Command::new("npx")
        .args(["wrangler", "secret", "put", name])
        .current_dir(template)
        .stdin(Stdio::piped())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .context("could not start Wrangler secret upload")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(value.as_bytes())?;
        stdin.write_all(b"\n")?;
    }
    let status = child.wait()?;
    if !status.success() {
        bail!("Wrangler could not upload {name}");
    }
    Ok(())
}

async fn cloudflare_deploy(paths: &AppPaths) -> Result<()> {
    paths.ensure()?;
    let template = ensure_cloudflare_template(paths)?;
    let config = AppConfig::load(paths)?;
    let relay_token = config
        .cloudflare
        .relay_token
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow::anyhow!("run mhd-mcp cloudflare setup before deployment"))?;
    let client_token = config
        .cloudflare
        .client_token
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow::anyhow!("run mhd-mcp cloudflare setup before deployment"))?;

    let install = tokio::process::Command::new("npm")
        .args(["ci", "--no-audit", "--no-fund"])
        .current_dir(&template)
        .status()
        .await
        .context("npm is required to install Cloudflare Worker tooling")?;
    if !install.success() {
        bail!("npm ci failed with {install}");
    }

    let deploy = tokio::process::Command::new("npx")
        .args(["wrangler", "deploy"])
        .current_dir(&template)
        .status()
        .await
        .context("Wrangler could not be started; ensure Cloudflare login is configured")?;
    if !deploy.success() {
        bail!("wrangler deploy failed with {deploy}");
    }

    upload_worker_secret(&template, "MCPNEXUS_RELAY_TOKEN", relay_token)?;
    upload_worker_secret(&template, "MCPNEXUS_CLIENT_TOKEN", client_token)?;

    println!("Cloudflare Worker deployed; separate daemon and MCP client secrets uploaded.");
    println!("Configure the Worker base URL with mhd-mcp config edit if it is not already set.");
    Ok(())
}

async fn cloudflare_health(paths: &AppPaths) -> Result<Value> {
    let config = AppConfig::load(paths)?;
    let Some(endpoint) = config.cloudflare.endpoint.as_deref() else {
        return Ok(json!({"configured":false,"error":"Worker URL is not configured"}));
    };
    let url = format!("{}/health", endpoint.trim_end_matches('/'));
    let output = tokio::process::Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "10",
            &url,
        ])
        .output()
        .await
        .context("curl is required to query Cloudflare relay status")?;
    if !output.status.success() {
        return Ok(
            json!({"configured":true,"reachable":false,"error":String::from_utf8_lossy(&output.stderr).trim()}),
        );
    }
    let health: Value = serde_json::from_slice(&output.stdout)
        .context("Cloudflare health endpoint returned invalid JSON")?;
    Ok(json!({"configured":true,"reachable":true,"endpoint":endpoint,"health":health}))
}

async fn mcp_status(paths: &AppPaths) -> Result<()> {
    let daemon = match request(&paths.socket_file, IpcAction::Status).await {
        Ok(response) if response.ok => response.data.unwrap_or(Value::Null),
        Ok(response) => json!({"service":"error","error":response.error}),
        Err(error) => json!({"service":"offline","error":error}),
    };
    let cloudflare = cloudflare_health(paths).await?;
    let result = json!({
        "mcp_endpoint":AppConfig::load(paths)?.cloudflare.endpoint,
        "daemon":daemon,
        "cloudflare":cloudflare,
        "transport":"Cloudflare Worker Streamable HTTP -> Durable Object -> local outbound WebSocket",
    });
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

async fn mcp_clients(paths: &AppPaths) -> Result<()> {
    let health = cloudflare_health(paths).await?;
    let result = json!({
        "transport_sessions":"stateless",
        "persistent_client_identity_tracking":false,
        "active_requests":health.pointer("/health/active_requests").cloned().unwrap_or(Value::Null),
        "relay":health,
        "note":"The current Streamable HTTP transport does not maintain named client sessions. Active in-flight requests are reported by the relay when available."
    });
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

async fn native_host(paths: &AppPaths) -> Result<()> {
    let stream = tokio::time::timeout(
        Duration::from_secs(5),
        UnixStream::connect(&paths.firefox_socket_file),
    )
    .await
    .context("timed out connecting to the MCPNexus daemon")?
    .context("MCPNexus daemon is not running")?;
    let (read, mut write) = stream.into_split();
    write.write_all(b"{\"type\":\"host_connected\"}\n").await?;

    let mut socket_reader = BufReader::new(read);
    let mut handshake = String::new();
    let handshake_bytes = tokio::time::timeout(
        Duration::from_secs(5),
        socket_reader.read_line(&mut handshake),
    )
    .await
    .context("timed out waiting for daemon handshake")??;
    if handshake_bytes == 0 {
        bail!("daemon closed the Firefox bridge during handshake");
    }
    let handshake: Value = serde_json::from_str(&handshake)?;
    if handshake["type"] != "daemon_connected" {
        bail!("daemon rejected the Firefox Native Messaging host");
    }

    let mut stdin = BufReader::new(tokio::io::stdin());
    let mut stdout = tokio::io::stdout();
    let mut socket_line = String::new();
    loop {
        tokio::select! {
            incoming = read_native_message(&mut stdin) => match incoming {
                Ok(Some(payload)) => {
                    let mut line = serde_json::to_vec(&payload)?;
                    line.push(b'\n');
                    write.write_all(&line).await?;
                }
                Ok(None) => break,
                Err(error) => return Err(error.into()),
            },
            incoming = socket_reader.read_line(&mut socket_line) => {
                let count = incoming?;
                if count == 0 {
                    break;
                }
                let frame: Value = serde_json::from_str(&socket_line)?;
                if frame["type"] == "request" {
                    write_native_message(&mut stdout, &frame).await?;
                } else if frame["type"] == "shutdown" {
                    break;
                }
                socket_line.clear();
            }
        }
    }
    Ok(())
}

async fn read_native_message<R>(reader: &mut R) -> io::Result<Option<Value>>
where
    R: AsyncRead + Unpin,
{
    let mut length = [0_u8; 4];
    if let Err(error) = reader.read_exact(&mut length).await {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            return Ok(None);
        }
        return Err(error);
    }
    let length = u32::from_le_bytes(length) as usize;
    if length == 0 || length > 1_048_576 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Native Messaging frame size is invalid",
        ));
    }
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes).await?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(io::Error::other)
}

async fn write_native_message<W>(writer: &mut W, value: &Value) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
{
    let bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    let length = u32::try_from(bytes.len()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Native Messaging frame too large",
        )
    })?;
    writer.write_all(&length.to_le_bytes()).await?;
    writer.write_all(&bytes).await
}

async fn security_command(paths: &AppPaths, command: SecurityCommands) -> Result<()> {
    match command {
        SecurityCommands::Status => {
            if print_response(paths, IpcAction::SecurityStatus)
                .await
                .is_ok()
            {
                return Ok(());
            }
            let config = AppConfig::load(paths)?;
            println!("Remote-control mode: {}", config.security.mode.as_str());
            Ok(())
        }
        SecurityCommands::Trust => {
            println!(
                "Trusted mode allows the remote MCP client to modify files, run local commands,                  manage services and control desktop/browser applications."
            );
            print!("Type TRUST to enable it: ");
            io::stdout().flush()?;
            let mut confirmation = String::new();
            io::stdin().read_line(&mut confirmation)?;
            if confirmation.trim() != "TRUST" {
                bail!("trusted mode was not enabled");
            }
            set_security_mode(paths, SecurityMode::Trusted).await
        }
        SecurityCommands::Restrict => set_security_mode(paths, SecurityMode::Restricted).await,
    }
}

async fn set_security_mode(paths: &AppPaths, mode: SecurityMode) -> Result<()> {
    match request(&paths.socket_file, IpcAction::SecuritySetMode { mode }).await {
        Ok(response) if response.ok => {
            println!(
                "{}",
                serde_json::to_string_pretty(&response.data.unwrap_or(Value::Null))?
            );
            Ok(())
        }
        Ok(response) => bail!(
            "{}",
            response
                .error
                .unwrap_or_else(|| "security policy update failed".into())
        ),
        Err(_) => {
            let mut config = AppConfig::load(paths)?;
            config.security.mode = mode;
            config.save(paths)?;
            println!(
                "Saved {} mode. It will take effect when the daemon starts.",
                mode.as_str()
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod native_host_tests {
    use super::*;

    #[tokio::test]
    async fn native_messaging_frames_round_trip() {
        let (mut writer, mut reader) = tokio::io::duplex(4096);
        let expected = json!({"type":"request","id":"abc","method":"tabs.list","params":{}});
        write_native_message(&mut writer, &expected).await.unwrap();
        let actual = read_native_message(&mut reader).await.unwrap().unwrap();
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn native_messaging_rejects_oversized_frames() {
        let (mut writer, mut reader) = tokio::io::duplex(8);
        writer.write_all(&u32::MAX.to_le_bytes()).await.unwrap();
        assert!(read_native_message(&mut reader).await.is_err());
    }
}
