use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Mutex, mpsc, oneshot};
use uuid::Uuid;

#[derive(Clone, Default)]
pub struct FirefoxManager {
    state: Arc<Mutex<FirefoxState>>,
}

#[derive(Default)]
struct FirefoxState {
    connection_id: Option<String>,
    writer: Option<mpsc::Sender<String>>,
    extension_ready: bool,
    connected_at: Option<u64>,
    last_error: Option<String>,
    pending: HashMap<String, oneshot::Sender<Result<Value, String>>>,
}

impl FirefoxManager {
    pub async fn attach(&self, writer: mpsc::Sender<String>) -> String {
        let connection_id = Uuid::new_v4().to_string();
        let mut state = self.state.lock().await;
        if let Some(old_writer) = state.writer.take() {
            let _ = old_writer.try_send(json!({"type":"shutdown"}).to_string());
        }
        for (_, pending) in state.pending.drain() {
            let _ = pending.send(Err("Firefox Native Messaging host was replaced".into()));
        }
        state.connection_id = Some(connection_id.clone());
        state.writer = Some(writer);
        state.extension_ready = false;
        state.connected_at = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        );
        state.last_error = None;
        connection_id
    }

    pub async fn mark_ready(&self, connection_id: &str) -> bool {
        let mut state = self.state.lock().await;
        if state.connection_id.as_deref() != Some(connection_id) {
            return false;
        }
        state.extension_ready = true;
        state.last_error = None;
        true
    }

    pub async fn set_error(&self, connection_id: &str, error: String) {
        let mut state = self.state.lock().await;
        if state.connection_id.as_deref() == Some(connection_id) {
            state.last_error = Some(error);
        }
    }

    pub async fn resolve(&self, connection_id: &str, id: &str, payload: Value) {
        let mut state = self.state.lock().await;
        if state.connection_id.as_deref() != Some(connection_id) {
            return;
        }
        if let Some(pending) = state.pending.remove(id) {
            let result = if payload["ok"] == false {
                Err(payload["error"]
                    .as_str()
                    .unwrap_or("Firefox request failed")
                    .to_owned())
            } else {
                Ok(payload.get("result").cloned().unwrap_or(payload))
            };
            let _ = pending.send(result);
        }
    }

    pub async fn disconnect(&self, connection_id: &str, reason: String) -> bool {
        let mut state = self.state.lock().await;
        if state.connection_id.as_deref() != Some(connection_id) {
            return false;
        }
        state.connection_id = None;
        state.writer = None;
        state.extension_ready = false;
        state.last_error = Some(reason.clone());
        for (_, pending) in state.pending.drain() {
            let _ = pending.send(Err(reason.clone()));
        }
        true
    }

    pub async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = Uuid::new_v4().to_string();
        let (response_tx, response_rx) = oneshot::channel();
        let writer = {
            let mut state = self.state.lock().await;
            if !state.extension_ready {
                return Err("Firefox extension is not connected".into());
            }
            let writer = state
                .writer
                .clone()
                .ok_or_else(|| "Firefox Native Messaging host is not connected".to_owned())?;
            state.pending.insert(id.clone(), response_tx);
            writer
        };
        let frame = json!({
            "type":"request",
            "id":id,
            "method":method,
            "params":params
        })
        .to_string();
        if writer.send(frame).await.is_err() {
            self.state.lock().await.pending.remove(&id);
            return Err("Firefox Native Messaging host disconnected".into());
        }

        match tokio::time::timeout(Duration::from_secs(20), response_rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("Firefox request channel closed".into()),
            Err(_) => {
                self.state.lock().await.pending.remove(&id);
                Err("Firefox request timed out after 20 seconds".into())
            }
        }
    }

    pub async fn status(&self) -> Value {
        let state = self.state.lock().await;
        json!({
            "native_host_connected":state.writer.is_some(),
            "extension_ready":state.extension_ready,
            "connected_at":state.connected_at,
            "pending_requests":state.pending.len(),
            "last_error":state.last_error,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn request_is_correlated_to_the_native_host_response() {
        let manager = FirefoxManager::default();
        let (writer, mut outgoing) = mpsc::channel(8);
        let connection_id = manager.attach(writer).await;
        assert!(manager.mark_ready(&connection_id).await);

        let caller = {
            let manager = manager.clone();
            tokio::spawn(async move { manager.request("tabs.list", json!({})).await })
        };
        let frame: Value = serde_json::from_str(&outgoing.recv().await.unwrap()).unwrap();
        assert_eq!(frame["method"], "tabs.list");
        let request_id = frame["id"].as_str().unwrap();
        manager
            .resolve(
                &connection_id,
                request_id,
                json!({"ok":true,"result":[{"id":7,"url":"https://example.test"}]}),
            )
            .await;
        let result = caller.await.unwrap().unwrap();
        assert_eq!(result[0]["id"], 7);
    }

    #[tokio::test]
    async fn disconnected_extension_rejects_requests() {
        let manager = FirefoxManager::default();
        assert!(manager.request("tabs.list", json!({})).await.is_err());
    }
}
