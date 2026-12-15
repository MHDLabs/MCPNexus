use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{env, path::Path};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    process::Command,
};

const MAGIC: &[u8; 6] = b"i3-ipc";
const MAX_REPLY_BYTES: usize = 32 * 1024 * 1024;
const GET_TREE: u32 = 4;
const GET_VERSION: u32 = 7;
const RUN_COMMAND: u32 = 0;

fn socket_path() -> Result<String, String> {
    env::var("SWAYSOCK").map_err(|_| "SWAYSOCK is not set; no Sway IPC session is available".into())
}

async fn ipc(message_type: u32, payload: &str) -> Result<Value, String> {
    let socket = socket_path()?;
    let mut stream = UnixStream::connect(&socket)
        .await
        .map_err(|error| format!("cannot connect to Sway IPC socket {socket}: {error}"))?;
    stream.write_all(MAGIC).await.map_err(|e| e.to_string())?;
    stream
        .write_all(&(payload.len() as u32).to_le_bytes())
        .await
        .map_err(|e| e.to_string())?;
    stream
        .write_all(&message_type.to_le_bytes())
        .await
        .map_err(|e| e.to_string())?;
    stream
        .write_all(payload.as_bytes())
        .await
        .map_err(|e| e.to_string())?;

    let mut header = [0u8; 14];
    stream
        .read_exact(&mut header)
        .await
        .map_err(|e| e.to_string())?;
    if &header[..6] != MAGIC {
        return Err("invalid Sway IPC response magic".into());
    }
    let length = u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
    if length > MAX_REPLY_BYTES {
        return Err("Sway IPC response exceeds 32 MiB".into());
    }
    let response_type = u32::from_le_bytes(header[10..14].try_into().unwrap());
    if response_type != message_type {
        return Err("Sway IPC response type mismatch".into());
    }
    let mut bytes = vec![0u8; length];
    stream
        .read_exact(&mut bytes)
        .await
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("invalid Sway IPC JSON: {e}"))
}

async fn tree() -> Result<Value, String> {
    ipc(GET_TREE, "").await
}

async fn command(command: &str) -> Result<Value, String> {
    let response = ipc(RUN_COMMAND, command).await?;
    if response
        .as_array()
        .is_some_and(|items| items.iter().all(|item| item["success"] == true))
    {
        Ok(response)
    } else {
        Err(format!("Sway command failed: {response}"))
    }
}

pub async fn capabilities() -> Result<Value, String> {
    let socket = env::var("SWAYSOCK").ok();
    let version = if socket.is_some() {
        ipc(GET_VERSION, "").await.ok()
    } else {
        None
    };
    let sway_available = version.is_some();
    let wayland_available = env::var_os("WAYLAND_DISPLAY").is_some();
    let accessibility = crate::accessibility::status().await;
    let accessibility_available = accessibility["available"].as_bool().unwrap_or(false);
    let grim_available = binary_available("grim");
    let wtype_available = binary_available("wtype");
    let ydotool_available = binary_available("ydotool");
    let ydotool_socket = env::var_os("YDOTOOL_SOCKET")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp/.ydotool_socket"));
    let pointer_socket_available = ydotool_socket.exists();
    let ydotool_wheel_available = if ydotool_available {
        Command::new("ydotool")
            .args(["mousemove", "--help"])
            .output()
            .await
            .map(|output| {
                let help = format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                help.contains("--wheel")
            })
            .unwrap_or(false)
    } else {
        false
    };

    Ok(json!({
        "compositor": if sway_available { "sway-compatible" } else { "unavailable" },
        "sway_ipc": sway_available,
        "socket": socket,
        "version": version,
        "window_management": sway_available,
        "screenshot": wayland_available && grim_available,
        "keyboard_input": wayland_available && wtype_available,
        "pointer_input": wayland_available && ydotool_available && pointer_socket_available,
        "scroll_input": wayland_available && ydotool_wheel_available && pointer_socket_available,
        "helpers": {
            "grim": grim_available,
            "wtype": wtype_available,
            "ydotool": ydotool_available,
            "ydotool_wheel": ydotool_wheel_available,
            "ydotool_socket": pointer_socket_available
        },
        "wayland_display": wayland_available,
        "accessibility": accessibility_available,
        "accessibility_status": accessibility,
        "error": if sway_available { Value::Null } else { json!("Sway IPC is not available in the current session") },
        "limitations": [
            "Capabilities are detected from the current session and installed helpers.",
            "Helper availability does not guarantee input permissions or successful portal access.",
            "AT-SPI2 availability depends on the active accessibility bus and the interfaces exposed by each application."
        ]
    }))
}

fn binary_available(name: &str) -> bool {
    env::var_os("PATH").is_some_and(|paths| {
        env::split_paths(&paths).any(|directory| Path::new(&directory).join(name).is_file())
    })
}

pub async fn windows_list() -> Result<Value, String> {
    let root = tree().await?;
    let mut windows = Vec::new();
    collect_windows(&root, &mut windows);
    Ok(json!({"windows":windows}))
}

pub async fn window_info(args: &Value) -> Result<Value, String> {
    let id = args
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| "missing numeric argument: id".to_owned())?;
    let root = tree().await?;
    find_window(&root, id)
        .cloned()
        .ok_or_else(|| format!("window not found: {id}"))
}

pub async fn window_focus(args: &Value) -> Result<Value, String> {
    let id = args
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| "missing numeric argument: id".to_owned())?;
    let result = command(&format!("[con_id={id}] focus")).await?;
    Ok(json!({"id":id,"focused":true,"result":result}))
}

pub async fn window_resize(args: &Value) -> Result<Value, String> {
    let id = args
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| "missing numeric argument: id".to_owned())?;
    let width = args
        .get("width")
        .and_then(Value::as_u64)
        .filter(|value| (1..=16_384).contains(value))
        .ok_or_else(|| "width must be between 1 and 16384".to_owned())?;
    let height = args
        .get("height")
        .and_then(Value::as_u64)
        .filter(|value| (1..=16_384).contains(value))
        .ok_or_else(|| "height must be between 1 and 16384".to_owned())?;
    let result = command(&format!(
        "[con_id={id}] resize set width {width} px height {height} px"
    ))
    .await?;
    Ok(json!({"id":id,"width":width,"height":height,"result":result}))
}

pub async fn screenshot() -> Result<Value, String> {
    let output = Command::new("grim")
        .arg("-")
        .output()
        .await
        .map_err(|error| format!("grim screenshot helper is unavailable: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "grim failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    if output.stdout.len() > MAX_REPLY_BYTES {
        return Err("screenshot exceeds the 32 MiB image limit".into());
    }
    Ok(json!({
        "mime_type":"image/png",
        "data_base64":STANDARD.encode(&output.stdout),
        "size_bytes":output.stdout.len(),
    }))
}

pub async fn pointer_move(args: &Value) -> Result<Value, String> {
    let x = args
        .get("x")
        .and_then(Value::as_i64)
        .ok_or_else(|| "missing integer argument: x".to_owned())?;
    let y = args
        .get("y")
        .and_then(Value::as_i64)
        .ok_or_else(|| "missing integer argument: y".to_owned())?;
    let x =
        i32::try_from(x).map_err(|_| "x is outside the supported coordinate range".to_owned())?;
    let y =
        i32::try_from(y).map_err(|_| "y is outside the supported coordinate range".to_owned())?;
    let x_arg = x.to_string();
    let y_arg = y.to_string();
    helper(
        "ydotool",
        &["mousemove", "--absolute", "--", &x_arg, &y_arg],
    )
    .await?;
    Ok(json!({"x":x,"y":y,"moved":true}))
}

fn click_code(button: &str) -> Result<&'static str, String> {
    match button {
        "left" => Ok("0xC0"),
        "right" => Ok("0xC1"),
        "middle" => Ok("0xC2"),
        _ => Err("button must be left, right, or middle".into()),
    }
}

pub async fn click(args: &Value) -> Result<Value, String> {
    let button = args.get("button").and_then(Value::as_str).unwrap_or("left");
    let code = click_code(button)?;
    let count = args
        .get("count")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, 2);
    for _ in 0..count {
        helper("ydotool", &["click", code]).await?;
        if count == 2 {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }
    Ok(json!({"button":button,"count":count,"clicked":true}))
}

pub async fn scroll(args: &Value) -> Result<Value, String> {
    let vertical = args
        .get("vertical")
        .and_then(Value::as_i64)
        .ok_or_else(|| "missing integer argument: vertical".to_owned())?;
    let horizontal = args.get("horizontal").and_then(Value::as_i64).unwrap_or(0);
    let horizontal = i32::try_from(horizontal)
        .map_err(|_| "horizontal scroll is outside the supported range".to_owned())?
        .clamp(-1000, 1000);
    let vertical = i32::try_from(vertical)
        .map_err(|_| "vertical scroll is outside the supported range".to_owned())?
        .clamp(-1000, 1000);
    let horizontal_arg = horizontal.to_string();
    let vertical_arg = vertical.to_string();
    helper(
        "ydotool",
        &["mousemove", "--wheel", "--", &horizontal_arg, &vertical_arg],
    )
    .await?;
    Ok(json!({"horizontal":horizontal,"vertical":vertical,"scrolled":true}))
}

pub async fn type_text(args: &Value) -> Result<Value, String> {
    let text = args
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument: text".to_owned())?;
    if text.len() > 16_384 {
        return Err("text input exceeds 16 KiB".into());
    }
    helper("wtype", &["--", text]).await?;
    Ok(json!({"typed_bytes":text.len(),"typed":true}))
}

pub async fn hotkey(args: &Value) -> Result<Value, String> {
    let key = args
        .get("key")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "missing string argument: key".to_owned())?;
    let modifiers = args
        .get("modifiers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut command_args: Vec<String> = Vec::new();
    for modifier in &modifiers {
        let value = modifier
            .as_str()
            .ok_or_else(|| "modifiers must be strings".to_owned())?;
        if !["ctrl", "alt", "shift", "logo"].contains(&value) {
            return Err(format!("unsupported hotkey modifier: {value}"));
        }
        command_args.push("-M".into());
        command_args.push(value.into());
    }
    command_args.push("-P".into());
    command_args.push(key.into());
    for modifier in args
        .get("modifiers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(value) = modifier.as_str() {
            command_args.push("-m".into());
            command_args.push(value.into());
        }
    }
    let refs: Vec<&str> = command_args.iter().map(String::as_str).collect();
    helper("wtype", &refs).await?;
    Ok(json!({"key":key,"modifiers":modifiers,"sent":true}))
}

async fn helper(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .await
        .map_err(|error| format!("{program} is unavailable or could not start: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

fn collect_windows(node: &Value, windows: &mut Vec<Value>) {
    if node["type"] == "con" && (node["app_id"].is_string() || node["window"].is_number()) {
        windows.push(json!({
            "id":node["id"],
            "name":node["name"],
            "app_id":node["app_id"],
            "pid":node["pid"],
            "focused":node["focused"],
            "rect":node["rect"],
            "window_properties":node["window_properties"],
        }));
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                collect_windows(child, windows);
            }
        }
    }
}

fn find_window(node: &Value, id: u64) -> Option<&Value> {
    if node["id"].as_u64() == Some(id) {
        return Some(node);
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                if let Some(found) = find_window(child, id) {
                    return Some(found);
                }
            }
        }
    }
    None
}
