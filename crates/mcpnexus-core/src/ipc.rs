use crate::config::SecurityMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcRequest {
    pub id: String,
    pub action: IpcAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcAction {
    Status,
    Pause,
    Resume,
    Shutdown,
    Logs { lines: usize },
    ToolsList,
    ToolsInfo { name: String },
    ToolsSetEnabled { name: String, enabled: bool },
    SecurityStatus,
    SecuritySetMode { mode: SecurityMode },
    ToolCall { name: String, arguments: Value },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcResponse {
    pub id: String,
    pub ok: bool,
    pub data: Option<Value>,
    pub error: Option<String>,
}

impl IpcResponse {
    pub fn success(id: String, data: Value) -> Self {
        Self {
            id,
            ok: true,
            data: Some(data),
            error: None,
        }
    }
    pub fn failure(id: String, error: impl Into<String>) -> Self {
        Self {
            id,
            ok: false,
            data: None,
            error: Some(error.into()),
        }
    }
}

pub async fn request(socket: &std::path::Path, action: IpcAction) -> Result<IpcResponse, String> {
    let stream = UnixStream::connect(socket)
        .await
        .map_err(|e| format!("daemon is not reachable: {e}"))?;
    let (read, mut write) = stream.into_split();
    let id = Uuid::new_v4().to_string();
    let request = IpcRequest {
        id: id.clone(),
        action,
    };
    let mut payload = serde_json::to_vec(&request).map_err(|e| e.to_string())?;
    payload.push(b'\n');
    write.write_all(&payload).await.map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(read);
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .await
        .map_err(|e| e.to_string())?;
    if line.is_empty() {
        return Err("daemon closed IPC without a response".into());
    }
    let response: IpcResponse = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    if response.id != id {
        return Err("IPC correlation mismatch".into());
    }
    Ok(response)
}
