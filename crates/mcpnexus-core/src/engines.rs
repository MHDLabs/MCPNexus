use serde_json::{Value, json};
use std::{fs, path::Path, process::Stdio, time::Duration};
use tokio::process::Command;

const MAX_TEXT_BYTES: u64 = 1_048_576;
const MAX_SEARCH_ENTRIES: usize = 5_000;
const MAX_COMMAND_OUTPUT_BYTES: usize = 1_048_576;

use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::{ChildStdin, Command as TokioCommand},
    sync::Mutex as AsyncMutex,
};
use uuid::Uuid;

const MAX_SESSION_BUFFER: usize = 1_048_576;
const MAX_TERMINAL_SESSIONS: usize = 8;

struct TerminalSession {
    pid: u32,
    stdin: AsyncMutex<Option<ChildStdin>>,
    output: Arc<AsyncMutex<VecDeque<u8>>>,
    exit_status: Arc<AsyncMutex<Option<i32>>>,
    running: Arc<AtomicBool>,
}

#[derive(Clone, Default)]
pub struct TerminalManager {
    sessions: Arc<AsyncMutex<HashMap<String, Arc<TerminalSession>>>>,
}

impl TerminalManager {
    pub async fn start(&self, args: &Value) -> Result<Value, String> {
        let mut sessions = self.sessions.lock().await;
        if sessions.len() >= MAX_TERMINAL_SESSIONS {
            return Err(format!(
                "terminal session limit reached ({MAX_TERMINAL_SESSIONS}); close an existing session first"
            ));
        }
        let program = required_string(args, "command")?;
        let arguments = args
            .get("args")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut command = TokioCommand::new(program);
        for argument in arguments {
            command.arg(
                argument
                    .as_str()
                    .ok_or_else(|| "all command args must be strings".to_owned())?,
            );
        }
        if let Some(cwd) = args.get("cwd").and_then(Value::as_str) {
            command.current_dir(cwd);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("could not start {program}: {error}"))?;
        let pid = child
            .id()
            .ok_or_else(|| "started process did not expose a PID".to_owned())?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "terminal stdin is unavailable".to_owned())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "terminal stdout is unavailable".to_owned())?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "terminal stderr is unavailable".to_owned())?;
        let output = Arc::new(AsyncMutex::new(VecDeque::new()));
        let exit_status = Arc::new(AsyncMutex::new(None));
        let running = Arc::new(AtomicBool::new(true));

        tokio::spawn(pump_output(stdout, output.clone(), b"[stdout] "));
        tokio::spawn(pump_output(stderr, output.clone(), b"[stderr] "));
        let exit_state = exit_status.clone();
        let running_state = running.clone();
        tokio::spawn(async move {
            let status = child.wait().await.ok().and_then(|status| status.code());
            *exit_state.lock().await = status;
            running_state.store(false, Ordering::Relaxed);
        });

        let id = Uuid::new_v4().to_string();
        let session = Arc::new(TerminalSession {
            pid,
            stdin: AsyncMutex::new(Some(stdin)),
            output,
            exit_status,
            running,
        });
        sessions.insert(id.clone(), session);
        Ok(json!({"session_id":id,"pid":pid,"state":"running"}))
    }

    pub async fn read(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let session = self.get(id).await?;
        let mut output = session.output.lock().await;
        let bytes: Vec<u8> = output.drain(..).collect();
        drop(output);
        let exit = *session.exit_status.lock().await;
        let running = session.running.load(Ordering::Relaxed);
        Ok(json!({
            "session_id":id,
            "output":String::from_utf8_lossy(&bytes),
            "running":running,
            "exit_code":exit,
        }))
    }

    pub async fn send_input(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let input = args
            .get("input")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing string argument: input".to_owned())?;
        let session = self.get(id).await?;
        let mut stdin = session.stdin.lock().await;
        let writer = stdin
            .as_mut()
            .ok_or_else(|| "terminal input is closed".to_owned())?;
        writer
            .write_all(input.as_bytes())
            .await
            .map_err(|error| error.to_string())?;
        writer.flush().await.map_err(|error| error.to_string())?;
        Ok(json!({"session_id":id,"sent_bytes":input.len()}))
    }

    pub async fn stop(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let session = self.get(id).await?;
        if !session.running.load(Ordering::Relaxed) {
            return Ok(json!({"session_id":id,"stopped":false,"state":"exited"}));
        }
        let result = unsafe { libc::kill(session.pid as libc::pid_t, libc::SIGTERM) };
        if result != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(json!({"session_id":id,"pid":session.pid,"signal":"SIGTERM","stopped":true}))
    }

    pub async fn list(&self) -> Value {
        let sessions = self.sessions.lock().await;
        let mut items = Vec::new();
        for (id, session) in sessions.iter() {
            let exit = *session.exit_status.lock().await;
            let running = session.running.load(Ordering::Relaxed);
            items.push(json!({
                "session_id":id,
                "pid":session.pid,
                "running":running,
                "exit_code":exit,
            }));
        }
        json!({"sessions":items})
    }

    pub async fn close(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let session = self
            .sessions
            .lock()
            .await
            .remove(id)
            .ok_or_else(|| format!("unknown terminal session: {id}"))?;
        if session.running.load(Ordering::Relaxed) {
            let _ = unsafe { libc::kill(session.pid as libc::pid_t, libc::SIGTERM) };
        }
        Ok(json!({"session_id":id,"closed":true}))
    }

    async fn get(&self, id: &str) -> Result<Arc<TerminalSession>, String> {
        self.sessions
            .lock()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| format!("unknown terminal session: {id}"))
    }
}

async fn pump_output<R>(mut reader: R, output: Arc<AsyncMutex<VecDeque<u8>>>, prefix: &'static [u8])
where
    R: AsyncRead + Unpin,
{
    let mut chunk = [0u8; 4096];
    loop {
        let count = match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(count) => count,
        };
        let mut buffer = output.lock().await;
        buffer.extend(prefix.iter().copied());
        buffer.extend(chunk[..count].iter().copied());
        buffer.push_back(b'\n');
        while buffer.len() > MAX_SESSION_BUFFER {
            buffer.pop_front();
        }
    }
}

pub async fn execute(
    name: &str,
    args: Value,
    terminals: &TerminalManager,
    firefox: &crate::firefox::FirefoxManager,
) -> Result<Value, String> {
    match name {
        "system_info" => system_info().await,
        "system_resource_usage" => resource_usage().await,
        "system_list_services" => list_services().await,
        "system_service_action" => service_action(&args).await,
        "files_list" => files_list(&args).await,
        "files_read" => files_read(&args).await,
        "files_write" => files_write(&args).await,
        "files_search" => files_search(&args).await,
        "files_delete" => files_delete(&args).await,
        "process_list" => process_list(),
        "process_get_info" => process_info(&args),
        "process_kill" => process_kill(&args),
        "terminal_execute_command" => execute_command(&args).await,
        "terminal_start" => terminals.start(&args).await,
        "terminal_read" => terminals.read(&args).await,
        "terminal_send_input" => terminals.send_input(&args).await,
        "terminal_stop" => terminals.stop(&args).await,
        "terminal_list" => Ok(terminals.list().await),
        "terminal_close" => terminals.close(&args).await,
        "desktop_capabilities" => crate::sway::capabilities().await,
        "desktop_screenshot" => crate::sway::screenshot().await,
        "desktop_windows_list" => crate::sway::windows_list().await,
        "desktop_window_info" => crate::sway::window_info(&args).await,
        "desktop_window_focus" => crate::sway::window_focus(&args).await,
        "desktop_window_resize" => crate::sway::window_resize(&args).await,
        "desktop_pointer_move" => crate::sway::pointer_move(&args).await,
        "desktop_click" => crate::sway::click(&args).await,
        "desktop_scroll" => crate::sway::scroll(&args).await,
        "desktop_type_text" => crate::sway::type_text(&args).await,
        "desktop_hotkey" => crate::sway::hotkey(&args).await,
        "accessibility_status" => Ok(crate::accessibility::status().await),
        "accessibility_tree" => crate::accessibility::tree(&args).await,
        "accessibility_element_info" => crate::accessibility::info(&args).await,
        "accessibility_action" => crate::accessibility::action(&args).await,
        "accessibility_focus" => crate::accessibility::focus(&args).await,
        "accessibility_read_text" => crate::accessibility::read_text(&args).await,
        "accessibility_set_text" => crate::accessibility::set_text(&args).await,
        "firefox_status" => Ok(firefox.status().await),
        "firefox_tabs_list" => firefox.request("tabs.list", args).await,
        "firefox_tab_activate" => firefox.request("tabs.activate", args).await,
        "firefox_tab_navigate" => firefox.request("tabs.navigate", args).await,
        "firefox_tab_close" => firefox.request("tabs.close", args).await,
        "firefox_page_read" => firefox.request("page.read", args).await,
        "firefox_element_click" => firefox.request("element.click", args).await,
        "firefox_form_fill" => firefox.request("form.fill", args).await,
        _ => Err(format!("tool has no execution handler: {name}")),
    }
}

fn required_string<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("missing or invalid string argument: {key}"))
}

async fn system_info() -> Result<Value, String> {
    let os_release = tokio::fs::read_to_string("/etc/os-release")
        .await
        .unwrap_or_default();
    let kernel = tokio::fs::read_to_string("/proc/sys/kernel/osrelease")
        .await
        .unwrap_or_default();
    let hostname = tokio::fs::read_to_string("/etc/hostname")
        .await
        .unwrap_or_default();
    let pretty_name = os_release
        .lines()
        .find(|line| line.starts_with("PRETTY_NAME="))
        .map(|line| {
            line.trim_start_matches("PRETTY_NAME=")
                .trim_matches('"')
                .to_owned()
        });
    Ok(json!({
        "os": std::env::consts::OS,
        "architecture": std::env::consts::ARCH,
        "distribution": pretty_name,
        "kernel": kernel.trim(),
        "hostname": hostname.trim(),
    }))
}

async fn resource_usage() -> Result<Value, String> {
    let first = tokio::fs::read_to_string("/proc/stat")
        .await
        .map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(150)).await;
    let second = tokio::fs::read_to_string("/proc/stat")
        .await
        .map_err(|e| e.to_string())?;
    let cpu_percent = cpu_usage(&first, &second);
    let memory = tokio::fs::read_to_string("/proc/meminfo")
        .await
        .map_err(|e| e.to_string())?;
    let mut total_kb = 0u64;
    let mut available_kb = 0u64;
    for line in memory.lines() {
        if let Some(value) = line.strip_prefix("MemTotal:") {
            total_kb = value
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        } else if let Some(value) = line.strip_prefix("MemAvailable:") {
            available_kb = value
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    let load = tokio::fs::read_to_string("/proc/loadavg")
        .await
        .unwrap_or_default();
    Ok(json!({
        "cpu_usage_percent": cpu_percent,
        "memory_total_bytes": total_kb * 1024,
        "memory_available_bytes": available_kb * 1024,
        "memory_used_bytes": total_kb.saturating_sub(available_kb) * 1024,
        "load_average": load.split_whitespace().take(3).collect::<Vec<_>>(),
        "sample_interval_ms": 150,
    }))
}

fn cpu_usage(before: &str, after: &str) -> Option<f64> {
    fn counters(input: &str) -> Option<(u64, u64)> {
        let line = input.lines().find(|line| line.starts_with("cpu "))?;
        let values: Vec<u64> = line
            .split_whitespace()
            .skip(1)
            .filter_map(|v| v.parse().ok())
            .collect();
        if values.len() < 4 {
            return None;
        }
        let idle = values[3] + values.get(4).copied().unwrap_or(0);
        Some((values.iter().take(8).sum(), idle))
    }
    let (total_a, idle_a) = counters(before)?;
    let (total_b, idle_b) = counters(after)?;
    let total = total_b.checked_sub(total_a)?;
    let idle = idle_b.checked_sub(idle_a)?;
    if total == 0 {
        None
    } else {
        Some(((total - idle) as f64 / total as f64) * 100.0)
    }
}

async fn files_list(args: &Value) -> Result<Value, String> {
    let path = required_string(args, "path")?;
    let mut dir = tokio::fs::read_dir(path)
        .await
        .map_err(|e| format!("cannot list {path}: {e}"))?;
    let mut entries = Vec::new();
    while let Some(entry) = dir.next_entry().await.map_err(|e| e.to_string())? {
        let metadata = entry.metadata().await.map_err(|e| e.to_string())?;
        entries.push(json!({
            "name": entry.file_name().to_string_lossy(),
            "path": entry.path(),
            "kind": if metadata.is_dir() { "directory" } else if metadata.is_file() { "file" } else { "other" },
            "size_bytes": metadata.len(),
        }));
        if entries.len() >= 2_000 {
            break;
        }
    }
    entries.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(json!({"path":path,"entries":entries,"truncated":entries.len() >= 2_000}))
}

async fn files_read(args: &Value) -> Result<Value, String> {
    let path = required_string(args, "path")?;
    let metadata = tokio::fs::metadata(path).await.map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("path is not a regular file".into());
    }
    if metadata.len() > MAX_TEXT_BYTES {
        return Err("file exceeds the 1 MiB text-read limit".into());
    }
    let content = tokio::fs::read_to_string(path)
        .await
        .map_err(|e| format!("cannot read UTF-8 text file: {e}"))?;
    Ok(json!({"path":path,"content":content,"size_bytes":metadata.len()}))
}

async fn files_write(args: &Value) -> Result<Value, String> {
    let path = required_string(args, "path")?;
    let content = args
        .get("content")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: content".to_owned())?;
    if content.len() as u64 > MAX_TEXT_BYTES {
        return Err("content exceeds the 1 MiB write limit".into());
    }
    tokio::fs::write(path, content)
        .await
        .map_err(|e| format!("cannot write {path}: {e}"))?;
    Ok(json!({"path":path,"written_bytes":content.len()}))
}

async fn files_search(args: &Value) -> Result<Value, String> {
    let root = required_string(args, "path")?;
    let query = required_string(args, "query")?.to_lowercase();
    let root_path = Path::new(root).to_path_buf();
    let query_owned = query.clone();
    let results = tokio::task::spawn_blocking(move || {
        let mut stack = vec![root_path];
        let mut matches = Vec::new();
        let mut visited = 0usize;
        while let Some(directory) = stack.pop() {
            let Ok(entries) = fs::read_dir(directory) else {
                continue;
            };
            for entry in entries.flatten() {
                visited += 1;
                if visited > MAX_SEARCH_ENTRIES {
                    return (matches, true);
                }
                let path = entry.path();
                let file_name = entry.file_name().to_string_lossy().to_lowercase();
                if file_name.contains(&query_owned) {
                    matches.push(path.clone());
                }
                if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                    stack.push(path);
                }
            }
        }
        (matches, false)
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(
        json!({"matches":results.0,"visited_entries_limit":results.1,"max_entries":MAX_SEARCH_ENTRIES}),
    )
}

async fn files_delete(args: &Value) -> Result<Value, String> {
    let path = required_string(args, "path")?;
    let metadata = tokio::fs::symlink_metadata(path)
        .await
        .map_err(|e| e.to_string())?;
    if metadata.is_dir() {
        return Err("refusing to delete a directory with files_delete".into());
    }
    tokio::fs::remove_file(path)
        .await
        .map_err(|e| format!("cannot delete {path}: {e}"))?;
    Ok(json!({"path":path,"deleted":true}))
}

async fn execute_command(args: &Value) -> Result<Value, String> {
    let program = required_string(args, "command")?;
    let arguments = args
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut command = Command::new(program);
    for argument in arguments {
        let value = argument
            .as_str()
            .ok_or_else(|| "all command args must be strings".to_owned())?;
        command.arg(value);
    }
    if let Some(cwd) = args.get("cwd").and_then(Value::as_str) {
        command.current_dir(cwd);
    }
    let timeout_ms = args
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(30_000)
        .clamp(100, 120_000);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let started = std::time::Instant::now();
    let output = tokio::time::timeout(Duration::from_millis(timeout_ms), command.output())
        .await
        .map_err(|_| format!("command timed out after {timeout_ms} ms"))?
        .map_err(|e| format!("could not execute {program}: {e}"))?;
    let stdout_truncated = output.stdout.len() > MAX_COMMAND_OUTPUT_BYTES;
    let stderr_truncated = output.stderr.len() > MAX_COMMAND_OUTPUT_BYTES;
    let stdout = String::from_utf8_lossy(
        &output.stdout[..output.stdout.len().min(MAX_COMMAND_OUTPUT_BYTES)],
    );
    let stderr = String::from_utf8_lossy(
        &output.stderr[..output.stderr.len().min(MAX_COMMAND_OUTPUT_BYTES)],
    );
    Ok(json!({
        "command":program,
        "exit_code":output.status.code(),
        "success":output.status.success(),
        "stdout":stdout,
        "stderr":stderr,
        "stdout_truncated":stdout_truncated,
        "stderr_truncated":stderr_truncated,
        "max_output_bytes_per_stream":MAX_COMMAND_OUTPUT_BYTES,
        "duration_ms":started.elapsed().as_millis(),
    }))
}

fn process_list() -> Result<Value, String> {
    let entries = fs::read_dir("/proc").map_err(|e| e.to_string())?;
    let mut processes = Vec::new();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if let Ok(process) = read_process(pid) {
            processes.push(process);
        }
        if processes.len() >= 1_000 {
            break;
        }
    }
    processes.sort_by_key(|item| item["pid"].as_u64().unwrap_or(0));
    Ok(json!({"processes":processes,"truncated":processes.len() >= 1_000}))
}

fn process_info(args: &Value) -> Result<Value, String> {
    let pid = args
        .get("pid")
        .and_then(Value::as_u64)
        .ok_or_else(|| "missing numeric argument: pid".to_owned())?;
    let pid = u32::try_from(pid).map_err(|_| "PID is out of range".to_owned())?;
    read_process(pid)
}

fn read_process(pid: u32) -> Result<Value, String> {
    let base = format!("/proc/{pid}");
    let name = fs::read_to_string(format!("{base}/comm")).map_err(|e| e.to_string())?;
    let status = fs::read_to_string(format!("{base}/status")).unwrap_or_default();
    let cmdline = fs::read(format!("{base}/cmdline")).unwrap_or_default();
    let command = String::from_utf8_lossy(&cmdline)
        .replace('\0', " ")
        .trim()
        .to_owned();
    let memory_kb = status.lines().find_map(|line| {
        line.strip_prefix("VmRSS:")
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.parse::<u64>().ok())
    });
    Ok(
        json!({"pid":pid,"name":name.trim(),"command":command,"resident_memory_bytes":memory_kb.map(|v|v*1024)}),
    )
}

fn process_kill(args: &Value) -> Result<Value, String> {
    let pid = args
        .get("pid")
        .and_then(Value::as_i64)
        .ok_or_else(|| "missing numeric argument: pid".to_owned())?;
    let pid = i32::try_from(pid).map_err(|_| "PID is outside the Linux pid_t range".to_owned())?;
    if pid <= 1 || pid == std::process::id() as i32 {
        return Err("refusing to terminate PID 1 or the MCPNexus process".into());
    }
    let result = unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
    if result != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(json!({"pid":pid,"signal":"SIGTERM","requested":true}))
}

async fn list_services() -> Result<Value, String> {
    let user = systemctl_output(&[
        "--user",
        "list-units",
        "--type=service",
        "--all",
        "--no-legend",
        "--no-pager",
    ])
    .await;
    let system = systemctl_output(&[
        "list-units",
        "--type=service",
        "--all",
        "--no-legend",
        "--no-pager",
    ])
    .await;
    Ok(json!({"user_services":user,"system_services":system}))
}

async fn systemctl_output(args: &[&str]) -> Value {
    match Command::new("systemctl").args(args).output().await {
        Ok(output) if output.status.success() => {
            json!({"available":true,"output":String::from_utf8_lossy(&output.stdout)})
        }
        Ok(output) => json!({"available":false,"error":String::from_utf8_lossy(&output.stderr)}),
        Err(error) => json!({"available":false,"error":error.to_string()}),
    }
}

async fn service_action(args: &Value) -> Result<Value, String> {
    let action = required_string(args, "action")?;
    let service = required_string(args, "service")?;
    if !["start", "stop", "restart"].contains(&action) {
        return Err("action must be start, stop, or restart".into());
    }
    let mut command = Command::new("systemctl");
    match args.get("scope").and_then(Value::as_str).unwrap_or("user") {
        "user" => {
            command.arg("--user");
        }
        "system" => {}
        _ => return Err("scope must be user or system".into()),
    }
    let output = command
        .arg(action)
        .arg(service)
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() {
            format!("systemctl {action} {service} failed")
        } else {
            stderr
        });
    }
    Ok(json!({
        "service":service,"action":action,"success":true,
        "stdout":String::from_utf8_lossy(&output.stdout),
        "stderr":String::from_utf8_lossy(&output.stderr),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_usage_uses_delta_between_samples() {
        let before = "cpu  100 0 50 850 0 0 0 0 0 0";
        let after = "cpu  150 0 70 880 0 0 0 0 0 0";
        assert_eq!(cpu_usage(before, after), Some(70.0));
    }

    #[test]
    fn cpu_usage_does_not_double_count_guest_time() {
        let before = "cpu 100 0 50 850 0 0 0 0 10 5";
        let after = "cpu 150 0 70 880 0 0 0 0 60 15";
        assert_eq!(cpu_usage(before, after), Some(70.0));
    }

    #[test]
    fn cpu_usage_rejects_invalid_samples() {
        assert_eq!(cpu_usage("bad", "bad"), None);
    }

    #[test]
    fn process_kill_rejects_pid_overflow() {
        assert!(process_kill(&json!({"pid":i64::MAX})).is_err());
    }

    #[tokio::test]
    async fn service_action_rejects_unknown_scope() {
        assert!(
            service_action(
                &json!({"service":"example.service","action":"start","scope":"invalid"})
            )
            .await
            .is_err()
        );
    }

    #[tokio::test]
    async fn filesystem_write_read_delete_round_trip() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("note.txt");
        let path = path.to_string_lossy().to_string();

        files_write(&json!({"path":path,"content":"mcpnexus test"}))
            .await
            .unwrap();
        let result = files_read(&json!({"path":path})).await.unwrap();
        assert_eq!(result["content"], "mcpnexus test");
        files_delete(&json!({"path":path})).await.unwrap();
        assert!(!Path::new(&path).exists());
    }

    #[tokio::test]
    async fn one_shot_terminal_returns_command_output() {
        let result = execute_command(&json!({
            "command":"printf",
            "args":["%s","mcpnexus"]
        }))
        .await
        .unwrap();
        assert_eq!(result["success"], true);
        assert_eq!(result["stdout"], "mcpnexus");
    }

    #[tokio::test]
    async fn terminal_manager_enforces_a_bounded_session_count() {
        let manager = TerminalManager::default();
        let mut session_ids = Vec::new();
        for _ in 0..MAX_TERMINAL_SESSIONS {
            let started = manager.start(&json!({"command":"cat"})).await.unwrap();
            session_ids.push(started["session_id"].as_str().unwrap().to_owned());
        }
        let overflow = manager.start(&json!({"command":"cat"})).await.unwrap_err();
        assert!(overflow.contains("terminal session limit reached"));
        for session_id in session_ids {
            manager
                .close(&json!({"session_id":session_id}))
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn interactive_terminal_accepts_input_and_buffers_output() {
        let manager = TerminalManager::default();
        let started = manager.start(&json!({"command":"cat"})).await.unwrap();
        let session_id = started["session_id"].as_str().unwrap();

        manager
            .send_input(&json!({"session_id":session_id,"input":"hello-mcpnexus\n"}))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;

        let result = manager
            .read(&json!({"session_id":session_id}))
            .await
            .unwrap();
        assert!(
            result["output"]
                .as_str()
                .unwrap()
                .contains("hello-mcpnexus")
        );
        manager
            .close(&json!({"session_id":session_id}))
            .await
            .unwrap();
    }
}
