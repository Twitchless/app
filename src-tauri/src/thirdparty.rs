use serde::Serialize;
use serde_json::Value;
use crate::error::AppResult;
#[derive(Debug, Clone, Serialize)]
pub struct ThirdPartyEmote {
    pub name: String,
    pub url: String,
    pub animated: bool,
}
pub async fn bttv_channel(twitch_id: &str) -> AppResult<Vec<ThirdPartyEmote>> {
    let http = reqwest::Client::new();
    let mut out: Vec<ThirdPartyEmote> = Vec::new();
    if let Ok(json) = http
        .get("https://api.betterttv.net/3/cached/emotes/global")
        .send()
        .await
    {
        if let Ok(list) = json.json::<Value>().await {
            if let Some(arr) = list.as_array() {
                push_bttv(arr, &mut out);
            }
        }
    }
    let url = format!("https://api.betterttv.net/3/cached/users/twitch/{twitch_id}");
    if let Ok(json) = http.get(&url).send().await {
        if let Ok(v) = json.json::<Value>().await {
            if let Some(arr) = v["channelEmotes"].as_array() {
                push_bttv(arr, &mut out);
            }
            if let Some(arr) = v["sharedEmotes"].as_array() {
                push_bttv(arr, &mut out);
            }
        }
    }
    Ok(out)
}
fn push_bttv(arr: &[Value], out: &mut Vec<ThirdPartyEmote>) {
    for e in arr {
        let (Some(id), Some(code)) = (e["id"].as_str(), e["code"].as_str()) else {
            continue;
        };
        out.push(ThirdPartyEmote {
            name: code.to_string(),
            url: format!("https://cdn.betterttv.net/emote/{id}/2x"),
            animated: e["animated"].as_bool().unwrap_or(false),
        });
    }
}
pub async fn ffz_channel(twitch_id: &str) -> AppResult<Vec<ThirdPartyEmote>> {
    let http = reqwest::Client::new();
    let mut out: Vec<ThirdPartyEmote> = Vec::new();
    if let Ok(json) = http
        .get("https://api.frankerfacez.com/v1/set/global")
        .send()
        .await
    {
        if let Ok(v) = json.json::<Value>().await {
            if let Some(ids) = v["default_sets"].as_array() {
                for id in ids {
                    push_ffz_set(&v["sets"][id.as_str().unwrap_or_default()], &mut out);
                }
            }
        }
    }
    let url = format!("https://api.frankerfacez.com/v1/room/id/{twitch_id}");
    if let Ok(json) = http.get(&url).send().await {
        if let Ok(v) = json.json::<Value>().await {
            if let Some(set_id) = v["room"]["set"].as_i64() {
                push_ffz_set(&v["sets"][set_id.to_string()], &mut out);
            }
        }
    }
    Ok(out)
}
fn push_ffz_set(set: &Value, out: &mut Vec<ThirdPartyEmote>) {
    let Some(emotes) = set["emoticons"].as_array() else {
        return;
    };
    for e in emotes {
        let (Some(id), Some(name)) = (e["id"].as_i64(), e["name"].as_str()) else {
            continue;
        };
        if e["hidden"].as_bool().unwrap_or(false) {
            continue;
        }
        out.push(ThirdPartyEmote {
            name: name.to_string(),
            url: format!("https://cdn.frankerfacez.com/emoticon/{id}/4"),
            animated: false,
        });
    }
}
