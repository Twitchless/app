use std::time::Duration;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
const WS_URL: &str = "wss://eventsub.wss.twitch.tv/ws";
const EVENT_NAME: &str = "raid://event";
enum Cmd {
    Watch(Option<String>),
}
pub struct RaidWatcher {
    tx: mpsc::UnboundedSender<Cmd>,
}
impl RaidWatcher {
    pub fn new(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        tauri::async_runtime::spawn(run(app, rx));
        Self { tx }
    }
    pub fn watch(&self, broadcaster_id: Option<String>) {
        let _ = self.tx.send(Cmd::Watch(broadcaster_id));
    }
}
fn command_target(cmd: Option<Cmd>, target: &mut Option<String>) -> bool {
    match cmd {
        Some(Cmd::Watch(id)) => {
            *target = id;
            true
        }
        None => false,
    }
}
async fn wait_before_retry(
    rx: &mut mpsc::UnboundedReceiver<Cmd>,
    target: &mut Option<String>,
    secs: u64,
) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    loop {
        tokio::select! {
            cmd = rx.recv() => {
                if !command_target(cmd, target) {
                    return false;
                }
            }
            _ = tokio::time::sleep_until(deadline) => return true,
        }
    }
}
async fn retire(subscription: &str) {
    if let Err(e) = crate::helix::eventsub_delete(subscription).await {
        log::warn!("eventsub: could not retire subscription {subscription}: {e}");
    }
}
async fn subscribe(session_id: &str, target: &Option<String>) -> Option<String> {
    let broadcaster = target.as_ref()?;
    match crate::helix::eventsub_create(session_id, broadcaster).await {
        Ok(subscription) => {
            log::info!("eventsub: watching raids out of {broadcaster}");
            Some(subscription)
        }
        Err(e) => {
            log::warn!("eventsub: could not watch raids out of {broadcaster}: {e}");
            None
        }
    }
}
fn emit_raid(app: &AppHandle, notification: &Value) {
    let event = &notification["payload"]["event"];
    let from = event["from_broadcaster_user_login"].as_str().unwrap_or_default();
    let to = event["to_broadcaster_user_login"].as_str().unwrap_or_default();
    if from.is_empty() || to.is_empty() {
        return;
    }
    let _ = app.emit(
        EVENT_NAME,
        json!({
            "type": "raid",
            "source": from,
            "sourceName": event["from_broadcaster_user_name"].as_str().unwrap_or(from),
            "target": to,
            "targetName": event["to_broadcaster_user_name"].as_str().unwrap_or(to),
            "viewers": event["viewers"].as_i64().unwrap_or(0),
        }),
    );
}
async fn run(app: AppHandle, mut rx: mpsc::UnboundedReceiver<Cmd>) {
    let mut target: Option<String> = None;
    let mut url = WS_URL.to_string();
    let mut backoff = 3u64;
    loop {
        while target.is_none() {
            if !command_target(rx.recv().await, &mut target) {
                return;
            }
        }
        let connected = tokio_tungstenite::connect_async(url.as_str()).await;
        let mut ws = match connected {
            Ok((ws, _)) => {
                backoff = 3;
                ws
            }
            Err(e) => {
                log::warn!("eventsub: connect failed ({e}); retrying in {backoff}s");
                url = WS_URL.to_string();
                if !wait_before_retry(&mut rx, &mut target, backoff).await {
                    return;
                }
                backoff = (backoff * 2).min(60);
                continue;
            }
        };
        let mut session: Option<String> = None;
        let mut subscription: Option<String> = None;
        let mut keepalive = 30u64;
        let mut deadline = tokio::time::Instant::now() + Duration::from_secs(keepalive);
        loop {
            tokio::select! {
                incoming = ws.next() => {
                    let Some(message) = incoming else { break };
                    match message {
                        Ok(Message::Text(text)) => {
                            deadline = tokio::time::Instant::now() + Duration::from_secs(keepalive);
                            let Ok(value) = serde_json::from_str::<Value>(text.as_str()) else { continue };
                            match value["metadata"]["message_type"].as_str().unwrap_or_default() {
                                "session_welcome" => {
                                    let id = value["payload"]["session"]["id"].as_str().unwrap_or_default().to_string();
                                    if id.is_empty() {
                                        continue;
                                    }
                                    let secs = value["payload"]["session"]["keepalive_timeout_seconds"]
                                        .as_u64()
                                        .unwrap_or(10)
                                        .clamp(5, 300);
                                    keepalive = secs * 3 + 10;
                                    deadline = tokio::time::Instant::now() + Duration::from_secs(keepalive);
                                    let previous = session.replace(id.clone());
                                    if previous.as_deref() != Some(id.as_str()) {
                                        if let Some(old) = subscription.take() {
                                            retire(&old).await;
                                        }
                                    }
                                    if subscription.is_none() {
                                        subscription = subscribe(&id, &target).await;
                                    }
                                }
                                "session_reconnect" => {
                                    if let Some(next) = value["payload"]["session"]["reconnect_url"].as_str() {
                                        url = next.to_string();
                                    }
                                    break;
                                }
                                "notification" => {
                                    if value["metadata"]["subscription_type"].as_str() == Some("channel.raid") {
                                        emit_raid(&app, &value);
                                    }
                                }
                                "revocation" => {
                                    subscription = None;
                                }
                                _ => {}
                            }
                        }
                        Ok(Message::Ping(payload)) => {
                            let _ = ws.send(Message::Pong(payload)).await;
                        }
                        Ok(Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(e) => {
                            log::warn!("eventsub: socket error: {e}");
                            break;
                        }
                    }
                }
                cmd = rx.recv() => {
                    match cmd {
                        None => return,
                        Some(Cmd::Watch(id)) => {
                            target = id;
                            if let Some(old) = subscription.take() {
                                retire(&old).await;
                            }
                            if let Some(session_id) = session.clone() {
                                subscription = subscribe(&session_id, &target).await;
                            }
                        }
                    }
                }
                _ = tokio::time::sleep_until(deadline) => {
                    log::warn!("eventsub: no keepalive for {keepalive}s; reconnecting");
                    break;
                }
            }
        }
        if let Some(old) = subscription.take() {
            retire(&old).await;
        }
        if target.is_none() {
            backoff = 3;
            continue;
        }
        log::info!("eventsub: session closed; reconnecting in {backoff}s");
        if !wait_before_retry(&mut rx, &mut target, backoff).await {
            return;
        }
        backoff = (backoff * 2).min(60);
    }
}
