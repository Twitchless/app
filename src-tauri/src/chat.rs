use std::collections::HashMap;
use std::sync::Arc;
use serde_json::{json, Value};
use tokio::sync::{mpsc, Mutex};
use twitch_irc::login::StaticLoginCredentials;
use twitch_irc::message::{IRCMessage, ServerMessage};
use twitch_irc::transport::tcp::TCPTransport;
use twitch_irc::{ClientConfig, TwitchIRCClient};
use super::error::{AppError, AppResult};
use super::settings::KEY_ACCESS;
type TwClient = TwitchIRCClient<TCPTransport<twitch_irc::transport::tcp::TLS>, StaticLoginCredentials>;
pub struct ChatHandle {
    pub client: TwClient,
    pub write: Option<TwClient>,
    joined: Arc<Mutex<HashMap<String, ()>>>,
}
fn token_and_login() -> (Option<String>, String) {
    let token = super::settings::load_secret(KEY_ACCESS)
        .ok()
        .flatten()
        .filter(|t| !t.is_empty());
    let login = super::settings::load().token_user_login;
    (token, login)
}
impl ChatHandle {
    pub async fn join(&self, login: &str) -> AppResult<()> {
        let login = login.to_lowercase();
        {
            let joined = self.joined.lock().await;
            if joined.contains_key(&login) {
                return Ok(());
            }
        }
        self.client
            .join(login.clone())
            .map_err(|e| AppError::Chat(format!("join: {e}")))?;
        self.joined.lock().await.insert(login, ());
        Ok(())
    }
    pub async fn part(&self, login: &str) {
        let login = login.to_lowercase();
        self.client.part(login.clone());
        self.joined.lock().await.remove(&login);
    }
    pub async fn say(&self, login: &str, text: &str) -> AppResult<()> {
        let write = self
            .write
            .as_ref()
            .ok_or_else(|| AppError::Chat("not logged in — sending chat requires login".into()))?;
        write
            .say(login.to_lowercase(), text.to_string())
            .await
            .map_err(|e| AppError::Chat(e.to_string()))
    }
    pub async fn whisper(&self, login: &str, text: &str) -> AppResult<()> {
        self.say(login, &format!("/w {login} {text}")).await
    }
    pub async fn send_raw(&self, raw: &str) -> AppResult<()> {
        let msg = IRCMessage::parse(raw)
            .map_err(|e| AppError::Chat(format!("invalid IRC message: {e}")))?;
        self.client
            .send_message(msg)
            .await
            .map_err(|e| AppError::Chat(e.to_string()))
    }
}
pub async fn connect() -> AppResult<(ChatHandle, mpsc::UnboundedReceiver<Value>)> {
    let (token, login) = token_and_login();
    let (incoming, client) = TwitchIRCClient::new(ClientConfig::new_simple(
        StaticLoginCredentials::anonymous(),
    ));
    let write = token.map(|t| {
        let (w_incoming, w_client) = TwitchIRCClient::new(ClientConfig::new_simple(
            StaticLoginCredentials::new(login, Some(t)),
        ));
        tokio::spawn(async move {
            let mut w_incoming = w_incoming;
            while let Some(msg) = w_incoming.recv().await {
                let _ = msg;
            }
        });
        w_client
    });
    let (events_tx, events_rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut incoming = incoming;
        while let Some(msg) = incoming.recv().await {
            if let Some(ev) = translate(msg) {
                if events_tx.send(ev).is_err() {
                    break;
                }
            }
        }
    });
    let handle = ChatHandle {
        client,
        write,
        joined: Arc::new(Mutex::new(HashMap::new())),
    };
    Ok((handle, events_rx))
}
fn badges_to_json(badges: &[twitch_irc::message::Badge]) -> Value {
    Value::Array(
        badges
            .iter()
            .map(|b| json!({ "setId": b.name, "version": b.version }))
            .collect(),
    )
}
fn emotes_to_json(emotes: &[twitch_irc::message::Emote], text: &str) -> Value {
    Value::Array(
        emotes
            .iter()
            .map(|e| {
                let start = e.char_range.start;
                let end = e.char_range.end.min(text.len());
                json!({
                    "id": e.id,
                    "token": text.get(start..end).unwrap_or(&e.code),
                    "start": start,
                    "end": end,
                    "url": format!("https://static-cdn.jtvnw.net/emoticons/v2/{}/default/dark/2.0", e.id),
                })
            })
            .collect(),
    )
}
fn translate(msg: ServerMessage) -> Option<Value> {
    match msg {
        ServerMessage::Privmsg(pm) => {
            let text = pm.message_text.clone();
            Some(json!({
                "type": "message",
                "channel": pm.channel_login,
                "channelId": pm.channel_id,
                "user": pm.sender.login,
                "userId": pm.sender.id,
                "displayName": pm.sender.name,
                "color": pm.name_color.map(|c| c.to_string()),
                "badges": badges_to_json(&pm.badges),
                "emotes": emotes_to_json(&pm.emotes, &text),
                "text": text,
                "msgId": pm.message_id,
                "isAction": pm.is_action,
                "replyParentMsgId": pm.reply_parent.as_ref().map(|r| r.message_id.clone()),
                "replyParentUser": pm.reply_parent.as_ref().map(|r| r.reply_parent_user.login.clone()),
                "replyParentText": pm.reply_parent.as_ref().map(|r| r.message_text.clone()),
                "firstMsg": pm.source.tags.0.get("first-msg").map(|v| v == "1").unwrap_or(false),
                "highlighted": pm.source.tags.0.get("msg-id").map(|v| v == "highlighted-message").unwrap_or(false),
            }))
        }
        ServerMessage::UserNotice(un) => {
            let kind = un.event_id.clone();
            let text = un.message_text.clone().unwrap_or_default();
            let raid = match &un.event {
                twitch_irc::message::UserNoticeEvent::Raid {
                    viewer_count,
                    profile_image_url,
                } => Some(json!({
                    "viewerCount": viewer_count,
                    "profileImage": profile_image_url,
                    "incoming": !un.sender.login.eq_ignore_ascii_case(&un.channel_login),
                })),
                _ => None,
            };
            Some(json!({
                "type": "usernotice",
                "channel": un.channel_login,
                "user": un.sender.login,
                "displayName": un.sender.name,
                "color": un.name_color.map(|c| c.to_string()),
                "badges": badges_to_json(&un.badges),
                "systemMsg": un.system_message,
                "text": text,
                "msgId": un.message_id,
                "kind": kind,
                "raid": raid,
            }))
        }
        ServerMessage::ClearMsg(cm) => Some(json!({
            "type": "clearmsg",
            "channel": cm.channel_login,
            "msgId": cm.message_id,
            "user": cm.sender_login,
            "text": cm.message_text,
        })),
        ServerMessage::ClearChat(cc) => match &cc.action {
            twitch_irc::message::ClearChatAction::UserTimedOut {
                user_login,
                timeout_length,
                ..
            } => Some(json!({
                "type": "clearchat",
                "channel": cc.channel_login,
                "kind": "timeout",
                "user": user_login,
                "duration": timeout_length.as_secs(),
            })),
            twitch_irc::message::ClearChatAction::UserBanned { user_login, .. } => Some(json!({
                "type": "clearchat",
                "channel": cc.channel_login,
                "kind": "ban",
                "user": user_login,
            })),
            twitch_irc::message::ClearChatAction::ChatCleared => Some(json!({
                "type": "clearchat",
                "channel": cc.channel_login,
                "kind": "clear",
            })),
        },
        ServerMessage::Join(j) => Some(json!({ "type": "join", "channel": j.channel_login })),
        ServerMessage::Part(p) => Some(json!({ "type": "part", "channel": p.channel_login })),
        ServerMessage::Notice(n) => Some(json!({
            "type": "notice",
            "channel": n.channel_login,
            "text": n.message_text,
            "kind": n.message_id,
        })),
        ServerMessage::RoomState(rs) => Some(json!({
            "type": "roomstate",
            "channel": rs.channel_login,
            "emoteOnly": rs.emote_only,
            "followersOnly": rs.followers_only.is_some(),
            "r9k": rs.r9k,
        })),
        ServerMessage::Reconnect(_) => Some(json!({ "type": "notice", "text": "Reconnecting to chat…" })),
        _ => None,
    }
}
