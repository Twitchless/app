use serde::Serialize;
use serde_json::Value;
use crate::error::{AppError, AppResult};
const SEVENTV: &str = "https://7tv.io/v3";
const EMOTE_CDN: &str = "https://cdn.7tv.app/emote";
#[derive(Debug, Clone, Serialize)]
pub struct SeventvEmote {
    pub name: String,
    pub url: String,
    pub animated: bool,
}
fn emote_url(id: &str) -> String {
    format!("{EMOTE_CDN}/{id}/2x.webp")
}
fn parse_set(set: &Value, out: &mut Vec<SeventvEmote>) {
    let Some(emotes) = set["emotes"].as_array() else {
        return;
    };
    for e in emotes {
        let (Some(id), Some(name)) = (e["id"].as_str(), e["name"].as_str()) else {
            continue;
        };
        if e["data"]["lifecycle"].as_i64().unwrap_or(3) < 2 {
            continue;
        }
        out.push(SeventvEmote {
            name: name.to_string(),
            url: emote_url(id),
            animated: e["data"]["animated"].as_bool().unwrap_or(false),
        });
    }
}
async fn get_json(url: &str) -> AppResult<Value> {
    let resp = reqwest::get(url)
        .await
        .map_err(|e| AppError::Network(e.to_string()))?;
    resp.json()
        .await
        .map_err(|e| AppError::Network(e.to_string()))
}
pub async fn global_emotes() -> AppResult<Vec<SeventvEmote>> {
    let v = get_json(&format!("{SEVENTV}/emote-sets/global")).await?;
    let mut out = Vec::new();
    parse_set(&v, &mut out);
    Ok(out)
}
pub async fn channel_emotes(twitch_user_id: &str) -> AppResult<Vec<SeventvEmote>> {
    let resp = reqwest::get(&format!("{SEVENTV}/users/twitch/{twitch_user_id}"))
        .await
        .map_err(|e| AppError::Network(e.to_string()))?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let v: Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(e.to_string()))?;
    let mut out = Vec::new();
    parse_set(&v["emote_set"], &mut out);
    Ok(out)
}
