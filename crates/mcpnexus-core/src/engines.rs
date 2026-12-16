use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    path::Path,
    process::{Child, Command as StdCommand, Stdio},
    sync::{
        Arc, Mutex as StdMutex,
        atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::process::Command;

const MAX_TEXT_BYTES: u64 = 1_048_576;
const MAX_SEARCH_ENTRIES: usize = 5_000;
const MAX_COMMAND_OUTPUT_BYTES: usize = 1_048_576;

use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

const MAX_SESSION_BUFFER: usize = 1_048_576;
const MAX_TERMINAL_SESSIONS: usize = 8;
const MAX_TERMINAL_INPUT_BYTES: usize = 65_536;

struct TerminalSession {
    pid: u32,
    writer: StdMutex<File>,
    master: StdMutex<File>,
    output: Arc<StdMutex<VecDeque<u8>>>,
    dropped_output_bytes: Arc<AtomicU64>,
    exit_status: Arc<StdMutex<Option<i32>>>,
    running: Arc<AtomicBool>,
    rows: AtomicU16,
    cols: AtomicU16,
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
        let rows = bounded_terminal_dimension(args, "rows", 24, 5, 200)?;
        let cols = bounded_terminal_dimension(args, "cols", 100, 10, 500)?;

        let (master, slave) = open_pseudoterminal()?;
        set_pty_size(&master, rows, cols)
            .map_err(|error| format!("cannot set initial PTY size to {cols}x{rows}: {error}"))?;
        let slave_fd = slave.as_raw_fd();

        let mut command = StdCommand::new(program);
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
        command.stdin(Stdio::from(
            slave.try_clone().map_err(|error| error.to_string())?,
        ));
        command.stdout(Stdio::from(
            slave.try_clone().map_err(|error| error.to_string())?,
        ));
        command.stderr(Stdio::from(
            slave.try_clone().map_err(|error| error.to_string())?,
        ));

        unsafe {
            command.pre_exec(move || {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                if libc::ioctl(slave_fd, libc::TIOCSCTTY as libc::c_ulong, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }

        let child = command
            .spawn()
            .map_err(|error| format!("could not start PTY process {program}: {error}"))?;
        drop(slave);

        let pid = child.id();
        let writer = master.try_clone().map_err(|error| error.to_string())?;
        let reader = master.try_clone().map_err(|error| error.to_string())?;
        let output = Arc::new(StdMutex::new(VecDeque::new()));
        let dropped_output_bytes = Arc::new(AtomicU64::new(0));
        let exit_status = Arc::new(StdMutex::new(None));
        let running = Arc::new(AtomicBool::new(true));

        pump_pty_output(reader, output.clone(), dropped_output_bytes.clone());
        monitor_child(child, exit_status.clone(), running.clone());

        let id = Uuid::new_v4().to_string();
        let session = Arc::new(TerminalSession {
            pid,
            writer: StdMutex::new(writer),
            master: StdMutex::new(master),
            output,
            dropped_output_bytes,
            exit_status,
            running,
            rows: AtomicU16::new(rows),
            cols: AtomicU16::new(cols),
        });
        sessions.insert(id.clone(), session);
        Ok(json!({
            "session_id":id,
            "pid":pid,
            "state":"running",
            "pty":true,
            "rows":rows,
            "cols":cols,
        }))
    }

    pub async fn read(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let session = self.get(id).await?;
        let bytes: Vec<u8> = {
            let mut output = lock_std(&session.output);
            output.drain(..).collect()
        };
        let exit = *lock_std(&session.exit_status);
        let running = session.running.load(Ordering::Relaxed);
        let dropped_output_bytes = session.dropped_output_bytes.load(Ordering::Relaxed);
        Ok(json!({
            "session_id":id,
            "output":String::from_utf8_lossy(&bytes),
            "running":running,
            "exit_code":exit,
            "pty":true,
            "output_truncated":dropped_output_bytes > 0,
            "dropped_output_bytes":dropped_output_bytes,
        }))
    }

    pub async fn send_input(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let input = args
            .get("input")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing string argument: input".to_owned())?;
        let session = self.get(id).await?;
        if input.len() > MAX_TERMINAL_INPUT_BYTES {
            return Err(format!(
                "terminal input exceeds {MAX_TERMINAL_INPUT_BYTES} bytes"
            ));
        }
        if !session.running.load(Ordering::Relaxed) {
            return Err("terminal session is not running".to_owned());
        }
        let mut writer = lock_std(&session.writer);
        writer
            .write_all(input.as_bytes())
            .map_err(|error| format!("cannot write to PTY: {error}"))?;
        writer
            .flush()
            .map_err(|error| format!("cannot flush PTY input: {error}"))?;
        Ok(json!({"session_id":id,"sent_bytes":input.len()}))
    }

    pub async fn resize(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let rows = bounded_terminal_dimension(args, "rows", 24, 5, 200)?;
        let cols = bounded_terminal_dimension(args, "cols", 100, 10, 500)?;
        let session = self.get(id).await?;
        if !session.running.load(Ordering::Relaxed) {
            return Err("cannot resize a stopped PTY session".to_owned());
        }
        let master = lock_std(&session.master);
        set_pty_size(&master, rows, cols)
            .map_err(|error| format!("cannot resize PTY to {cols}x{rows}: {error}"))?;
        session.rows.store(rows, Ordering::Relaxed);
        session.cols.store(cols, Ordering::Relaxed);
        Ok(json!({"session_id":id,"rows":rows,"cols":cols,"resized":true}))
    }

    pub async fn stop(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let session = self.get(id).await?;
        let was_running = session.running.load(Ordering::Relaxed);
        terminate_session(&session).await?;
        Ok(json!({
            "session_id":id,
            "pid":session.pid,
            "signal":"SIGTERM",
            "stopped":was_running,
            "process_group_terminated":true
        }))
    }

    pub async fn list(&self) -> Value {
        let sessions = self.sessions.lock().await;
        let mut items = Vec::new();
        for (id, session) in sessions.iter() {
            let exit = *lock_std(&session.exit_status);
            let running = session.running.load(Ordering::Relaxed);
            items.push(json!({
                "session_id":id,
                "pid":session.pid,
                "running":running,
                "exit_code":exit,
                "pty":true,
                "output_truncated":session.dropped_output_bytes.load(Ordering::Relaxed) > 0,
                "dropped_output_bytes":session.dropped_output_bytes.load(Ordering::Relaxed),
                "rows":session.rows.load(Ordering::Relaxed),
                "cols":session.cols.load(Ordering::Relaxed),
            }));
        }
        json!({"sessions":items})
    }

    pub async fn close(&self, args: &Value) -> Result<Value, String> {
        let id = required_string(args, "session_id")?;
        let session = self.get(id).await?;
        // Keep the session registered until its entire process group is terminated.
        // If signalling fails, callers can still inspect or retry cleanup instead of
        // losing the only handle to a potentially live process group.
        terminate_session(&session).await?;
        let mut sessions = self.sessions.lock().await;
        if sessions
            .get(id)
            .is_some_and(|registered| Arc::ptr_eq(registered, &session))
        {
            sessions.remove(id);
        }
        Ok(json!({"session_id":id,"closed":true}))
    }

    pub async fn shutdown(&self) {
        let sessions = {
            let mut active = self.sessions.lock().await;
            std::mem::take(&mut *active)
        };
        for session in sessions.values() {
            let _ = signal_session_group(session, libc::SIGTERM);
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        for session in sessions.values() {
            let _ = signal_session_group(session, libc::SIGKILL);
        }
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

fn bounded_terminal_dimension(
    args: &Value,
    key: &str,
    default: u16,
    minimum: u16,
    maximum: u16,
) -> Result<u16, String> {
    let value = match args.get(key) {
        None => u64::from(default),
        Some(value) => value
            .as_u64()
            .ok_or_else(|| format!("{key} must be a positive integer"))?,
    };
    let value =
        u16::try_from(value).map_err(|_| format!("{key} is outside the supported range"))?;
    if !(minimum..=maximum).contains(&value) {
        return Err(format!("{key} must be between {minimum} and {maximum}"));
    }
    Ok(value)
}

unsafe extern "C" {
    fn posix_openpt(flags: libc::c_int) -> libc::c_int;
    fn grantpt(fd: libc::c_int) -> libc::c_int;
    fn unlockpt(fd: libc::c_int) -> libc::c_int;
    fn ptsname_r(fd: libc::c_int, buffer: *mut libc::c_char, length: libc::size_t) -> libc::c_int;
}

fn open_pseudoterminal() -> Result<(File, File), String> {
    let master_fd = unsafe { posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) };
    if master_fd < 0 {
        return Err(format!(
            "cannot open PTY master: {}",
            io::Error::last_os_error()
        ));
    }
    let master = unsafe { File::from_raw_fd(master_fd) };

    if unsafe { grantpt(master_fd) } != 0 {
        return Err(format!(
            "cannot grant PTY slave: {}",
            io::Error::last_os_error()
        ));
    }
    if unsafe { unlockpt(master_fd) } != 0 {
        return Err(format!(
            "cannot unlock PTY slave: {}",
            io::Error::last_os_error()
        ));
    }

    let mut slave_name = [0 as libc::c_char; 256];
    let name_result = unsafe { ptsname_r(master_fd, slave_name.as_mut_ptr(), slave_name.len()) };
    if name_result != 0 {
        return Err(format!(
            "cannot resolve PTY slave path: {}",
            io::Error::from_raw_os_error(name_result)
        ));
    }
    let slave_fd = unsafe {
        libc::open(
            slave_name.as_ptr(),
            libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC,
        )
    };
    if slave_fd < 0 {
        return Err(format!(
            "cannot open PTY slave: {}",
            io::Error::last_os_error()
        ));
    }
    let slave = unsafe { File::from_raw_fd(slave_fd) };
    Ok((master, slave))
}

fn set_pty_size(master: &File, rows: u16, cols: u16) -> io::Result<()> {
    let size = libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let result = unsafe { libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ, &size) };
    if result == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn lock_std<T>(mutex: &StdMutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn pump_pty_output(
    mut reader: File,
    output: Arc<StdMutex<VecDeque<u8>>>,
    dropped_output_bytes: Arc<AtomicU64>,
) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        loop {
            let count = match reader.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => count,
            };
            let mut buffer = lock_std(&output);
            buffer.extend(chunk[..count].iter().copied());
            let overflow = buffer.len().saturating_sub(MAX_SESSION_BUFFER);
            if overflow > 0 {
                buffer.drain(..overflow);
                dropped_output_bytes.fetch_add(overflow as u64, Ordering::Relaxed);
            }
        }
    });
}

fn monitor_child(child: Child, exit_status: Arc<StdMutex<Option<i32>>>, running: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let mut child = child;
        loop {
            let status = child.try_wait();
            match status {
                Ok(Some(status)) => {
                    *lock_std(&exit_status) = status.code();
                    running.store(false, Ordering::Relaxed);
                    break;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => {
                    running.store(false, Ordering::Relaxed);
                    break;
                }
            }
        }
    });
}

fn signal_session_group(session: &TerminalSession, signal: libc::c_int) -> Result<(), String> {
    let result = unsafe { libc::kill(-(session.pid as libc::pid_t), signal) };
    if result == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ESRCH) {
        Ok(())
    } else {
        Err(format!(
            "cannot signal terminal process group {}: {error}",
            session.pid
        ))
    }
}

async fn terminate_session(session: &TerminalSession) -> Result<(), String> {
    signal_session_group(session, libc::SIGTERM)?;
    for _ in 0..25 {
        if !session.running.load(Ordering::Relaxed) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    // A shell may exit while leaving descendants in the session process group.
    // Send SIGKILL after the grace period to avoid orphaning those descendants.
    signal_session_group(session, libc::SIGKILL)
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
        "terminal_resize" => terminals.resize(&args).await,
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

    #[test]
    fn terminal_dimensions_are_bounded() {
        assert_eq!(
            bounded_terminal_dimension(&json!({}), "rows", 24, 5, 200).unwrap(),
            24
        );
        assert!(bounded_terminal_dimension(&json!({"rows":4}), "rows", 24, 5, 200).is_err());
        assert!(bounded_terminal_dimension(&json!({"cols":501}), "cols", 100, 10, 500).is_err());
    }

    #[tokio::test]
    async fn interactive_terminal_uses_a_real_pty_and_supports_resize() {
        let manager = TerminalManager::default();
        let started = manager
            .start(&json!({
                "command":"/bin/sh",
                "args":["-c","if [ -t 0 ] && [ -t 1 ] && [ -t 2 ]; then printf 'PTY_READY\\n'; else printf 'NO_PTY\\n'; fi; IFS= read -r size_request; printf 'PTY_SIZE:'; stty size; IFS= read -r line; printf 'PTY_VALUE:%s\\n' \"$line\""]
            }))
            .await
            .unwrap();
        let session_id = started["session_id"].as_str().unwrap();
        assert!(started["pty"].as_bool().unwrap_or(false));

        let resized = manager
            .resize(&json!({"session_id":session_id,"rows":42,"cols":132}))
            .await
            .unwrap();
        assert_eq!(resized["rows"], 42);
        assert_eq!(resized["cols"], 132);

        let mut captured = String::new();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let result = manager
                    .read(&json!({"session_id":session_id}))
                    .await
                    .unwrap();
                captured.push_str(result["output"].as_str().unwrap_or_default());
                if captured.contains("PTY_READY") {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap();
        assert!(captured.contains("PTY_READY"));
        assert!(!captured.contains("NO_PTY"));

        manager
            .send_input(&json!({"session_id":session_id,"input":"resize\n"}))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let result = manager
                    .read(&json!({"session_id":session_id}))
                    .await
                    .unwrap();
                captured.push_str(result["output"].as_str().unwrap_or_default());
                if captured.contains("PTY_SIZE:42 132") {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap();
        assert!(captured.contains("PTY_SIZE:42 132"));

        manager
            .send_input(&json!({"session_id":session_id,"input":"hello-mcpnexus\n"}))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let result = manager
                    .read(&json!({"session_id":session_id}))
                    .await
                    .unwrap();
                captured.push_str(result["output"].as_str().unwrap_or_default());
                if captured.contains("PTY_VALUE:hello-mcpnexus") {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap();
        assert!(captured.contains("PTY_VALUE:hello-mcpnexus"));

        manager
            .close(&json!({"session_id":session_id}))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn pty_output_buffer_is_bounded_and_reports_dropped_bytes() {
        let manager = TerminalManager::default();
        let started = manager
            .start(&json!({
                "command":"/bin/sh",
                "args":["-c",r"head -c 2097152 /dev/zero | tr '\\000' x; printf 'END_MCPNEXUS'"]
            }))
            .await
            .unwrap();
        let session_id = started["session_id"].as_str().unwrap();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
        let mut captured = String::new();
        let mut max_read = 0usize;
        loop {
            let result = manager
                .read(&json!({"session_id":session_id}))
                .await
                .unwrap();
            let output = result["output"].as_str().unwrap_or_default();
            max_read = max_read.max(output.len());
            captured.push_str(output);
            if captured.ends_with("END_MCPNEXUS") {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "PTY output did not reach its final marker"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        let listed = manager.list().await;
        let session = listed["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["session_id"].as_str() == Some(session_id))
            .unwrap();
        assert!(max_read <= MAX_SESSION_BUFFER);
        assert!(session["output_truncated"].as_bool().unwrap_or(false));
        assert!(session["dropped_output_bytes"].as_u64().unwrap_or(0) > 0);
        assert!(captured.ends_with("END_MCPNEXUS"));

        manager
            .close(&json!({"session_id":session_id}))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn close_kills_descendants_even_after_the_leader_exits() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("orphan-survived");
        let script = format!(
            "(trap '' TERM; sleep 1; printf leaked > '{}') & wait",
            marker.display()
        );
        let manager = TerminalManager::default();
        let started = manager
            .start(&json!({"command":"/bin/sh","args":["-c",script]}))
            .await
            .unwrap();
        let session_id = started["session_id"].as_str().unwrap();

        manager
            .close(&json!({"session_id":session_id}))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1_200)).await;
        assert!(
            !marker.exists(),
            "a descendant outlived its terminal process group"
        );
        assert_eq!(
            manager.list().await["sessions"].as_array().unwrap().len(),
            0
        );
    }

    #[tokio::test]
    async fn shutdown_kills_all_managed_process_groups_and_clears_sessions() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("shutdown-orphan-survived");
        let script = format!(
            "(trap '' TERM; sleep 1; printf leaked > '{}') & wait",
            marker.display()
        );
        let manager = TerminalManager::default();
        for _ in 0..3 {
            manager
                .start(&json!({"command":"/bin/sh","args":["-c",script]}))
                .await
                .unwrap();
        }

        manager.shutdown().await;
        tokio::time::sleep(Duration::from_millis(1_200)).await;
        assert!(
            !marker.exists(),
            "a descendant survived terminal manager shutdown"
        );
        assert_eq!(
            manager.list().await["sessions"].as_array().unwrap().len(),
            0
        );
    }

    #[tokio::test]
    async fn repeated_terminal_lifecycles_leave_no_registered_sessions() {
        let manager = TerminalManager::default();
        for _ in 0..16 {
            let started = manager
                .start(&json!({"command":"/bin/sh","args":["-c","sleep 30"]}))
                .await
                .unwrap();
            manager
                .close(&json!({"session_id":started["session_id"]}))
                .await
                .unwrap();
        }
        assert_eq!(
            manager.list().await["sessions"].as_array().unwrap().len(),
            0
        );
    }
}
