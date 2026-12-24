use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use super::error::{AppError, AppResult};
pub const HELIX: &str = "https://api.twitch.tv/helix";
const ENRICH_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(2500);
async fn enrich<T>(fut: impl std::future::Future<Output = AppResult<T>>) -> Option<T> {
    tokio::time::timeout(ENRICH_TIMEOUT, fut).await.ok()?.ok()
}
fn client() -> reqwest::Client {
    static CLIENT: once_cell::sync::Lazy<reqwest::Client> = once_cell::sync::Lazy::new(|| {
        reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_default()
    });
    CLIENT.clone()
}
static CLIENT_ID_OVERRIDE: once_cell::sync::Lazy<std::sync::Mutex<Option<String>>> =
    once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));
fn client_id() -> String {
    if let Some(id) = CLIENT_ID_OVERRIDE.lock().unwrap().clone() {
        return id;
    }
    super::auth::session_client_id()
}
fn alternate_client_id() -> Option<String> {
    let current = client_id();
    let candidates = [
        super::auth::configured_client_id(),
        super::auth::session_client_id(),
        super::auth::DEFAULT_CLIENT_ID.to_string(),
    ];
    candidates
        .into_iter()
        .find(|c| !c.trim().is_empty() && *c != current)
}
fn is_scope_401(msg: &str) -> bool {
    msg.to_ascii_lowercase().contains("missing scope")
}
fn note_401(path: &str, msg: &str) {
    static LAST: once_cell::sync::Lazy<std::sync::Mutex<(String, std::time::Instant)>> =
        once_cell::sync::Lazy::new(|| std::sync::Mutex::new((String::new(), std::time::Instant::now())));
    let mut guard = LAST.lock().unwrap();
    if guard.0 == path && guard.1.elapsed() < std::time::Duration::from_secs(15) {
        return;
    }
    *guard = (path.to_string(), std::time::Instant::now());
    let detail: String = msg.chars().take(200).collect();
    log::warn!(
        "helix {path}: 401 with client-id {} — {detail}",
        &client_id().chars().take(8).collect::<String>()
    );
}
async fn ensure_access_retry(path: &str, query: &[(&str, &str)]) -> AppResult<Value> {
    let token = super::auth::ensure_access().await?;
    match get_with_token(&token, path, query).await {
        Ok(v) => Ok(v),
        Err(AppError::Auth(msg)) if msg.contains("401") && is_scope_401(&msg) => {
            note_401(path, &msg);
            Err(AppError::Auth(msg))
        }
        Err(AppError::Auth(msg)) if msg.contains("401") => {
            note_401(path, &msg);
            let token = super::auth::force_refresh().await?;
            if let Ok(v) = get_with_token(&token, path, query).await {
                return Ok(v);
            }
            let Some(alt) = alternate_client_id() else {
                return get_with_token(&token, path, query).await;
            };
            match get_with_token_as(&token, path, query, &alt).await {
                Ok(v) => {
                    log::warn!("helix accepted client-id {} instead of the stored one — using it from now on", &alt.chars().take(8).collect::<String>());
                    *CLIENT_ID_OVERRIDE.lock().unwrap() = Some(alt);
                    Ok(v)
                }
                Err(e) => Err(e),
            }
        }
        Err(e) => Err(e),
    }
}
pub async fn helix_get(
    token: &str,
    path: &str,
    query: &[(&str, &str)],
    validate_only: bool,
) -> AppResult<Value> {
    if validate_only {
        let resp = client()
            .get(format!("{HELIX}/{path}"))
            .header("Client-Id", client_id())
            .header("Authorization", format!("Bearer {token}"))
            .query(query)
            .send()
            .await?;
        let status = resp.status();
        let json: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(AppError::Auth(format!("helix {path}: {status} {json}")));
        }
        return Ok(json);
    }
    match get_with_token(token, path, query).await {
        Ok(v) => Ok(v),
        Err(AppError::Auth(msg)) if msg.contains("401") && is_scope_401(&msg) => {
            note_401(path, &msg);
            Err(AppError::Auth(msg))
        }
        Err(AppError::Auth(msg)) if msg.contains("401") => {
            note_401(path, &msg);
            let token = super::auth::force_refresh().await?;
            get_with_token(&token, path, query).await
        }
        Err(e) => Err(e),
    }
}
async fn get_with_token(token: &str, path: &str, query: &[(&str, &str)]) -> AppResult<Value> {
    get_with_token_as(token, path, query, &client_id()).await
}
async fn get_with_token_as(
    token: &str,
    path: &str,
    query: &[(&str, &str)],
    client_id: &str,
) -> AppResult<Value> {
    let resp = client()
        .get(format!("{HELIX}/{path}"))
        .header("Client-Id", client_id)
        .header("Authorization", format!("Bearer {token}"))
        .query(query)
        .send()
        .await?;
    let status = resp.status();
    let json: Value = resp.json().await.unwrap_or(Value::Null);
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(AppError::Auth(format!("helix {path}: 401 {json}")));
    }
    if !status.is_success() {
        return Err(AppError::Network(format!("helix {path}: {status} {json}")));
    }
    Ok(json)
}
pub async fn get_auth(path: &str, query: &[(&str, &str)]) -> AppResult<Value> {
    ensure_access_retry(path, query).await
}
async fn send_as(
    token: &str,
    client_id: &str,
    method: reqwest::Method,
    path: &str,
    query: &[(&str, &str)],
    body: Option<&Value>,
) -> AppResult<(reqwest::StatusCode, Value)> {
    let mut req = client()
        .request(method, format!("{HELIX}/{path}"))
        .header("Client-Id", client_id)
        .header("Authorization", format!("Bearer {token}"))
        .query(query);
    if let Some(b) = body {
        req = req.json(b);
    }
    let resp = req.send().await?;
    let status = resp.status();
    let json: Value = resp.json().await.unwrap_or(Value::Null);
    Ok((status, json))
}
pub async fn eventsub_create(session_id: &str, from_broadcaster_id: &str) -> AppResult<String> {
    let body = json!({
        "type": "channel.raid",
        "version": "1",
        "condition": { "from_broadcaster_user_id": from_broadcaster_id },
        "transport": { "method": "websocket", "session_id": session_id },
    });
    let token = super::auth::ensure_access().await?;
    let mut result = send_as(
        &token,
        &client_id(),
        reqwest::Method::POST,
        "eventsub/subscriptions",
        &[],
        Some(&body),
    )
    .await?;
    if result.0 == reqwest::StatusCode::UNAUTHORIZED {
        note_401("eventsub/subscriptions", &result.1.to_string());
        let token = super::auth::force_refresh().await?;
        result = send_as(
            &token,
            &client_id(),
            reqwest::Method::POST,
            "eventsub/subscriptions",
            &[],
            Some(&body),
        )
        .await?;
    }
    let (status, value) = result;
    if !status.is_success() {
        return Err(AppError::Network(format!("helix eventsub/subscriptions: {status} {value}")));
    }
    value["data"][0]["id"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| AppError::Network(format!("helix eventsub/subscriptions returned no id: {value}")))
}
pub async fn eventsub_delete(subscription_id: &str) -> AppResult<()> {
    let token = super::auth::ensure_access().await?;
    let (status, value) = send_as(
        &token,
        &client_id(),
        reqwest::Method::DELETE,
        "eventsub/subscriptions",
        &[("id", subscription_id)],
        None,
    )
    .await?;
    if status.is_success() || status == reqwest::StatusCode::NOT_FOUND {
        return Ok(());
    }
    Err(AppError::Network(format!("helix eventsub/subscriptions delete: {status} {value}")))
}
fn hls_thumb(t: &Value) -> Value {
    t.as_str()
        .map(|s| s.replace("{width}", "440").replace("{height}", "248"))
        .unwrap_or_default()
        .into()
}
pub async fn followed_helix(limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let first = limit.clamp(1, 100).to_string();
    let user_id = super::settings::load().token_user_id;
    if user_id.is_empty() {
        return Err(AppError::Auth("login required (not logged in)".into()));
    }
    let mut q: Vec<(String, String)> = vec![("user_id".into(), user_id), ("first".into(), first)];
    if let Some(c) = cursor {
        if !c.is_empty() {
            q.push(("after".into(), c.to_string()));
        }
    }
    let qref: Vec<(&str, &str)> = q.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let json = get_auth("channels/followed", &qref).await?;
    let total = json["total"].as_i64().unwrap_or(0);
    let follows: Vec<(String, String)> = json["data"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| {
            let login = f["broadcaster_login"].as_str()?.to_string();
            let at = f["followed_at"].as_str().unwrap_or_default().to_string();
            Some((login, at))
        })
        .collect();
    let mut by_login: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
    let mut live: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
    for chunk in follows.chunks(100) {
        let q2: Vec<(&str, &str)> = chunk
            .iter()
            .map(|(login, _)| ("login", login.as_str()))
            .collect();
        let q3: Vec<(&str, &str)> = chunk
            .iter()
            .map(|(login, _)| ("user_login", login.as_str()))
            .collect();
        let (users, streams) = tokio::join!(
            get_auth("users", &q2),
            get_auth("streams", &q3)
        );
        let users = users?;
        if let Some(arr) = users["data"].as_array() {
            for u in arr {
                if let Some(login) = u["login"].as_str() {
                    by_login.insert(login.to_string(), u.clone());
                }
            }
        }
        let streams = streams?;
        if let Some(arr) = streams["data"].as_array() {
            for s in arr {
                if let Some(login) = s["user_login"].as_str() {
                    live.insert(login.to_string(), s.clone());
                }
            }
        }
    }
    let items: Vec<Value> = follows
        .iter()
        .map(|(login, at)| {
            let u = by_login.get(login).cloned().unwrap_or(Value::Null);
            let s = live.get(login);
            let stream = s.map(|s| {
                json!({
                    "id": s["id"], "title": s["title"], "viewers": s["viewer_count"],
                    "startedAt": s["started_at"], "preview": hls_thumb(&s["thumbnail_url"]),
                    "game": s["game_name"], "broadcasterLogin": login,
                    "broadcasterName": s["user_name"], "avatar": u["profile_image_url"],
                })
            });
            json!({
                "id": u["id"], "login": login, "displayName": u["display_name"],
                "avatar": u["profile_image_url"], "followedAt": at,
                "live": s.is_some(), "stream": stream.unwrap_or(Value::Null),
            })
        })
        .collect();
    let next = json["pagination"]["cursor"].as_str().map(|c| json!(c));
    Ok(json!({ "total": total, "items": items, "cursor": next }))
}
pub async fn user_card(login: &str) -> AppResult<Value> {
    let user_query = [("login", login)];
    let stream_query = [("user_login", login)];
    let (users, streams) = tokio::join!(
        get_auth("users", &user_query),
        get_auth("streams", &stream_query)
    );
    let users = users?;
    let streams = streams?;
    let u = &users["data"][0];
    if u.is_null() {
        return Err(AppError::Network(format!("user '{login}' not found")));
    }
    let live = streams["data"].as_array().and_then(|rows| rows.first());
    Ok(json!({
        "id": u["id"], "login": u["login"], "displayName": u["display_name"],
        "description": u["description"], "avatar": u["profile_image_url"],
        "followers": Value::Null, "createdAt": u["created_at"],
        "viewers": live.map(|s| json!(s["viewer_count"])).unwrap_or(Value::Null),
        "game": live.map(|s| json!(s["game_name"])).unwrap_or(Value::Null),
    }))
}
pub async fn self_helix() -> AppResult<Value> {
    let json = get_auth("users", &[]).await?;
    let u = &json["data"][0];
    if u.is_null() {
        return Err(AppError::Auth("not logged in".into()));
    }
    Ok(json!({
        "id": u["id"], "login": u["login"],
        "displayName": u["display_name"], "avatar": u["profile_image_url"],
    }))
}
pub async fn viewer_emotes_helix() -> AppResult<Value> {
    let user_id = super::settings::load().token_user_id;
    let json = get_auth("chat/emotes/user", &[("user_id", user_id.as_str())]).await?;
    let mut emotes: Vec<Value> = Vec::new();
    if let Some(sets) = json["data"].as_array() {
        for s in sets {
            let owner = format!("Twitch ({})", s["owner_id"].as_str().unwrap_or("global"));
            let template = s["template"].as_str().unwrap_or(
                "https://static-cdn.jtvnw.net/emoticons/v2/{{id}}/{{format}}/{{theme_mode}}/{{scale}}",
            );
            if let Some(list) = s["emotes"].as_array() {
                for e in list {
                    let url = template
                        .replace("{{id}}", e["id"].as_str().unwrap_or_default())
                        .replace("{{format}}", "static")
                        .replace("{{theme_mode}}", "dark")
                        .replace("{{scale}}", "3.0");
                    emotes.push(json!({
                        "id": e["id"], "token": e["name"], "owner": owner, "url": url,
                    }));
                }
            }
        }
    }
    Ok(json!({ "emotes": emotes }))
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelixBadge {
    #[serde(rename = "setID")]
    pub set_id: String,
    #[serde(rename = "version")]
    pub version: String,
    pub title: String,
    #[serde(rename = "image_url_1x")]
    pub image_url_1x: String,
    #[serde(rename = "image_url_2x")]
    pub image_url_2x: String,
    #[serde(rename = "image_url_4x")]
    pub image_url_4x: String,
}
#[derive(Debug, Deserialize)]
struct HelixBadgeSet {
    #[serde(rename = "set_id")]
    set_id: String,
    versions: Vec<HelixBadgeVersion>,
}
#[derive(Debug, Deserialize)]
struct HelixBadgeVersion {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(rename = "image_url_1x", default)]
    image_url_1x: String,
    #[serde(rename = "image_url_2x", default)]
    image_url_2x: String,
    #[serde(rename = "image_url_4x", default)]
    image_url_4x: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelixEmote {
    pub id: String,
    pub name: String,
    #[serde(rename = "emoteType", alias = "emote_type")]
    pub emote_type: Option<String>,
    #[serde(rename = "emoteSetId", alias = "emote_set_id")]
    pub emote_set_id: Option<String>,
}
pub async fn chat_badges(channel_id: &str) -> AppResult<Vec<HelixBadge>> {
    let token = super::auth::ensure_access().await?;
    let mut out = Vec::new();
    if !channel_id.trim().is_empty() {
        if let Ok(json) = get_with_token(&token, "chat/badges", &[("broadcaster_id", channel_id)]).await {
            flatten_badge_sets(&json, &mut out);
        }
    }
    if let Ok(json) = get_with_token(&token, "chat/badges/global", &[]).await {
        flatten_badge_sets(&json, &mut out);
    }
    Ok(out)
}
fn flatten_badge_sets(json: &Value, out: &mut Vec<HelixBadge>) {
    let Some(arr) = json["data"].as_array() else { return };
    for set in arr {
        let Ok(parsed) = serde_json::from_value::<HelixBadgeSet>(set.clone()) else {
            continue;
        };
        for v in parsed.versions {
            if v.image_url_1x.is_empty() {
                continue;
            }
            out.push(HelixBadge {
                set_id: parsed.set_id.clone(),
                version: v.id,
                title: v.title,
                image_url_1x: v.image_url_1x,
                image_url_2x: v.image_url_2x,
                image_url_4x: v.image_url_4x,
            });
        }
    }
}
pub async fn chat_emotes(channel_id: &str) -> AppResult<Vec<HelixEmote>> {
    let token = super::auth::ensure_access().await?;
    let mut out = Vec::new();
    let paths = [
        ("chat/emotes/global", Vec::new()),
        ("chat/emotes", vec![("broadcaster_id", channel_id)]),
        ("chat/emotes", vec![("emote_set_id", channel_id)]),
    ];
    for (path, query) in paths {
        let refs: Vec<(&str, &str)> = query.iter().map(|(a, b)| (*a, *b)).collect();
        if let Ok(json) = get_with_token(&token, path, &refs).await {
            if let Some(arr) = json["data"].as_array() {
                for e in arr {
                    if let Ok(emote) = serde_json::from_value::<HelixEmote>(e.clone()) {
                        out.push(emote);
                    }
                }
            }
        }
    }
    Ok(out)
}
pub async fn streams(limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let first = limit.clamp(1, 100).to_string();
    let mut q: Vec<(&str, &str)> = vec![("first", first.as_str())];
    if let Some(c) = cursor {
        if !c.is_empty() {
            q.push(("after", c));
        }
    }
    let json = get_auth("streams", &q).await?;
    let raw: Vec<Value> = json["data"].as_array().cloned().unwrap_or_default();
    let user_ids: Vec<String> = raw
        .iter()
        .filter_map(|s| s["user_id"].as_str().map(|s| s.to_string()))
        .collect();
    let avatars = enrich(super::gql::user_avatars_by_ids(&user_ids))
        .await
        .unwrap_or_default();
    let items: Vec<Value> = raw
        .iter()
        .map(|s| {
            let uid = s["user_id"].as_str().unwrap_or_default();
            json!({
                "id": s["id"], "title": s["title"], "viewers": s["viewer_count"],
                "startedAt": s["started_at"], "preview": hls_thumb(&s["thumbnail_url"]),
                "game": s["game_name"], "broadcasterLogin": s["user_login"],
                "broadcasterName": s["user_name"],
                "avatar": avatars.get(uid).cloned().map(|a| json!(a)).unwrap_or(Value::Null),
            })
        })
        .collect();
    let next = json["pagination"]["cursor"].as_str().map(|c| json!(c));
    Ok(json!({ "items": items, "cursor": next }))
}
pub async fn top_games(limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let first = limit.clamp(1, 100).to_string();
    let mut q: Vec<(&str, &str)> = vec![("first", first.as_str())];
    if let Some(c) = cursor {
        if !c.is_empty() {
            q.push(("after", c));
        }
    }
    let json = get_auth("games/top", &q).await?;
    let raw: Vec<Value> = json["data"].as_array().cloned().unwrap_or_default();
    let names: Vec<String> = raw
        .iter()
        .filter_map(|g| g["name"].as_str().map(|s| s.to_string()))
        .collect();
    let mut viewers = top_viewer_map().await;
    let missing: Vec<String> = names
        .iter()
        .filter(|n| !viewers.contains_key(*n))
        .cloned()
        .collect();
    if !missing.is_empty() {
        if let Some(extra) = enrich(super::gql::game_viewer_counts(&missing)).await {
            if let Some(obj) = extra.as_object() {
                for (k, v) in obj {
                    if let Some(count) = v.as_i64() {
                        viewers.insert(k.clone(), count);
                    }
                }
            }
        }
    }
    let items: Vec<Value> = raw
        .iter()
        .map(|g| {
            let name = g["name"].as_str().unwrap_or_default();
            json!({
                "id": g["id"],
                "name": g["name"],
                "viewers": viewers.get(name).map(|v| json!(v)).unwrap_or(Value::Null),
                "boxArt": box_art(&g["box_art_url"]),
            })
        })
        .collect();
    let next = json["pagination"]["cursor"].as_str().map(|c| json!(c));
    Ok(json!({ "items": items, "cursor": next }))
}
async fn top_viewer_map() -> std::collections::HashMap<String, i64> {
    static CACHE: once_cell::sync::Lazy<
        std::sync::Mutex<Option<(std::time::Instant, std::collections::HashMap<String, i64>)>>,
    > = once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));
    if let Ok(guard) = CACHE.lock() {
        if let Some((at, map)) = guard.as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(30) {
                return map.clone();
            }
        }
    }
    let mut map = std::collections::HashMap::new();
    if let Ok(page) = super::gql::top_games(100, None).await {
        if let Some(items) = page["items"].as_array() {
            for g in items {
                if let (Some(name), Some(count)) = (g["name"].as_str(), g["viewers"].as_i64()) {
                    map.insert(name.to_string(), count);
                }
            }
        }
    }
    if !map.is_empty() {
        if let Ok(mut guard) = CACHE.lock() {
            *guard = Some((std::time::Instant::now(), map.clone()));
        }
    }
    map
}
pub async fn game_streams(game: &str, limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let meta_json = get_auth("games", &[("name", game)]).await?;
    let gid = meta_json["data"][0]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    if gid.is_empty() {
        return Err(AppError::Network(format!("game '{game}' not found")));
    }
    let art = box_art(&meta_json["data"][0]["box_art_url"]);
    let total_viewers = enrich(super::gql::game_viewer_counts(std::slice::from_ref(
        &game.to_string(),
    )))
    .await
    .and_then(|m| m.get(game).cloned())
    .map(|v| json!(v))
    .unwrap_or(Value::Null);
    let first = limit.clamp(1, 100).to_string();
    let mut q: Vec<(&str, &str)> = vec![("game_id", gid.as_str()), ("first", first.as_str())];
    if let Some(c) = cursor {
        if !c.is_empty() {
            q.push(("after", c));
        }
    }
    let json = get_auth("streams", &q).await?;
    let raw: Vec<Value> = json["data"].as_array().cloned().unwrap_or_default();
    let user_ids: Vec<String> = raw
        .iter()
        .filter_map(|s| s["user_id"].as_str().map(|s| s.to_string()))
        .collect();
    let avatars = enrich(super::gql::user_avatars_by_ids(&user_ids))
        .await
        .unwrap_or_default();
    let items: Vec<Value> = raw
        .iter()
        .map(|s| {
            let uid = s["user_id"].as_str().unwrap_or_default();
            json!({
                "id": s["id"], "title": s["title"], "viewers": s["viewer_count"],
                "startedAt": s["started_at"], "preview": hls_thumb(&s["thumbnail_url"]),
                "game": s["game_name"], "broadcasterLogin": s["user_login"],
                "broadcasterName": s["user_name"],
                "avatar": avatars.get(uid).cloned().map(|a| json!(a)).unwrap_or(Value::Null),
            })
        })
        .collect();
    let next = json["pagination"]["cursor"].as_str().map(|c| json!(c));
    Ok(json!({
        "game": { "id": gid, "name": game, "viewers": total_viewers, "boxArt": art },
        "items": items, "cursor": next,
    }))
}
pub async fn search(query: &str, limit: i64) -> AppResult<Value> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(json!({ "channels": [], "games": [] }));
    }
    let channel_first = limit.clamp(1, 100).to_string();
    let game_first = (limit / 2).clamp(1, 50).to_string();
    let channel_query = [("query", query), ("first", channel_first.as_str())];
    let game_query = [("query", query), ("first", game_first.as_str())];
    let (channels_json, games_json) = tokio::join!(
        get_auth("search/channels", &channel_query),
        get_auth("search/categories", &game_query)
    );
    if channels_json.is_err() && games_json.is_err() {
        return Err(channels_json
            .err()
            .unwrap_or_else(|| AppError::Network("helix search failed".into())));
    }
    let raw: Vec<Value> = match channels_json {
        Ok(json) => json["data"].as_array().cloned().unwrap_or_default(),
        Err(e) => {
            log::warn!("helix search/channels for {query} failed ({e})");
            Vec::new()
        }
    };
    let game_raw: Vec<Value> = match games_json {
        Ok(json) => json["data"].as_array().cloned().unwrap_or_default(),
        Err(e) => {
            log::warn!("helix search/categories for {query} failed ({e})");
            Vec::new()
        }
    };
    let logins: Vec<&str> = raw
        .iter()
        .filter_map(|c| c["broadcaster_login"].as_str())
        .collect();
    let (users_json, streams_json) = if logins.is_empty() {
        (Value::Null, Value::Null)
    } else {
        let user_query: Vec<(&str, &str)> = logins.iter().map(|l| ("login", *l)).collect();
        let stream_query: Vec<(&str, &str)> =
            logins.iter().map(|l| ("user_login", *l)).collect();
        let (users, streams) = tokio::join!(
            get_auth("users", &user_query),
            get_auth("streams", &stream_query)
        );
        (
            users.unwrap_or(Value::Null),
            streams.unwrap_or(Value::Null),
        )
    };
    let mut avatars = std::collections::HashMap::new();
    if let Some(items) = users_json["data"].as_array() {
        for u in items {
            if let (Some(login), Some(avatar)) =
                (u["login"].as_str(), u["profile_image_url"].as_str())
            {
                avatars.insert(login.to_string(), avatar.to_string());
            }
        }
    }
    let mut viewers = std::collections::HashMap::new();
    if let Some(items) = streams_json["data"].as_array() {
        for s in items {
            if let (Some(login), Some(count)) =
                (s["user_login"].as_str(), s["viewer_count"].as_i64())
            {
                viewers.insert(login.to_string(), count);
            }
        }
    }
    let channels: Vec<Value> = raw
        .iter()
        .map(|c| {
            let login = c["broadcaster_login"].as_str().unwrap_or_default();
            let live = c["is_live"].as_bool().unwrap_or(false);
            json!({
                "id": c["id"], "login": c["broadcaster_login"],
                "displayName": c["display_name"],
                "avatar": avatars.get(login).map(|a| json!(a)).unwrap_or(Value::Null),
                "live": live,
                "viewers": if live {
                    viewers.get(login).map(|v| json!(v)).unwrap_or(Value::Null)
                } else {
                    Value::Null
                },
            })
        })
        .collect();
    let games: Vec<Value> = game_raw
        .into_iter()
        .map(|g| {
            json!({
                "id": g["id"], "name": g["name"],
                "boxArt": box_art(&g["box_art_url"]),
            })
        })
        .collect();
    Ok(json!({ "channels": channels, "games": games }))
}
pub async fn channel_fallback(login: &str) -> AppResult<Value> {
    let user_query = [("login", login)];
    let stream_query = [("user_login", login)];
    let (users, streams) = tokio::join!(
        get_auth("users", &user_query),
        get_auth("streams", &stream_query)
    );
    let users = users?;
    let streams = streams?;
    let u = &users["data"][0];
    if u.is_null() {
        return Err(AppError::Network(format!("channel '{login}' not found")));
    }
    let live_stream = streams["data"]
        .as_array()
        .and_then(|rows| rows.first())
        .cloned();
    let stream = live_stream.map(|s| {
        json!({
            "id": s["id"], "title": s["title"], "viewers": s["viewer_count"],
            "startedAt": s["started_at"], "preview": hls_thumb(&s["thumbnail_url"]),
            "game": s["game_name"],
            "broadcasterLogin": u["login"], "broadcasterName": u["display_name"],
            "avatar": u["profile_image_url"],
        })
    });
    let live = stream.is_some();
    let broadcaster_type = u["broadcaster_type"].as_str().unwrap_or_default();
    Ok(json!({
        "id": u["id"], "login": u["login"], "displayName": u["display_name"],
        "description": u["description"], "createdAt": u["created_at"],
        "avatar": u["profile_image_url"], "banner": Value::Null,
        "followers": 0,
        "isPartner": broadcaster_type == "partner",
        "isAffiliate": broadcaster_type == "affiliate",
        "team": Value::Null,
        "socials": Vec::<Value>::new(),
        "schedule": Value::Null,
        "live": live,
        "stream": stream.unwrap_or(Value::Null),
    }))
}
fn box_art(t: &Value) -> String {
    t.as_str()
        .map(|u| {
            u.replace("%{width}", "285")
                .replace("%{height}", "380")
                .replace("{width}", "285")
                .replace("{height}", "380")
                .replace("-52x72.", "-285x380.")
        })
        .unwrap_or_default()
}
fn sized_thumb(t: &Value) -> Value {
    t.as_str()
        .map(|s| {
            s.replace("%{width}", "440")
                .replace("%{height}", "248")
                .replace("{width}", "440")
                .replace("{height}", "248")
        })
        .unwrap_or_default()
        .into()
}
fn duration_secs(s: &str) -> i64 {
    let mut total = 0i64;
    let mut num = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            num.push(ch);
            continue;
        }
        let n = num.parse::<i64>().unwrap_or(0);
        total += match ch {
            'h' => n * 3600,
            'm' => n * 60,
            _ => n,
        };
        num.clear();
    }
    total
}
fn clip_slug(url: &Value) -> Value {
    url.as_str()
        .map(|u| u.trim_end_matches('/').rsplit('/').next().unwrap_or_default())
        .unwrap_or_default()
        .into()
}
pub async fn videos(user_id: &str, limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let first = limit.clamp(1, 100).to_string();
    let mut q: Vec<(&str, &str)> = vec![
        ("user_id", user_id),
        ("first", first.as_str()),
        ("type", "archive"),
    ];
    if let Some(c) = cursor {
        if !c.is_empty() {
            q.push(("after", c));
        }
    }
    let json = get_auth("videos", &q).await?;
    let raw: Vec<Value> = json["data"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = raw
        .iter()
        .map(|v| {
            json!({
                "id": v["id"], "title": v["title"],
                "length": duration_secs(v["duration"].as_str().unwrap_or_default()),
                "createdAt": v["created_at"], "views": v["view_count"],
                "preview": sized_thumb(&v["thumbnail_url"]),
                "game": Value::Null,
            })
        })
        .collect();
    let next = json["pagination"]["cursor"].as_str().map(|c| json!(c));
    Ok(json!({ "items": items, "cursor": next }))
}
pub async fn clips(broadcaster_id: &str, limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let first = limit.clamp(1, 100).to_string();
    let mut q: Vec<(&str, &str)> = vec![("broadcaster_id", broadcaster_id), ("first", first.as_str())];
    if let Some(c) = cursor {
        if !c.is_empty() {
            q.push(("after", c));
        }
    }
    let json = get_auth("clips", &q).await?;
    let raw: Vec<Value> = json["data"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = raw
        .iter()
        .map(|c| {
            json!({
                "id": c["id"], "slug": clip_slug(&c["url"]), "title": c["title"],
                "length": c["duration"].as_f64().unwrap_or(0.0).round() as i64,
                "createdAt": c["created_at"], "views": c["view_count"],
                "preview": sized_thumb(&c["thumbnail_url"]),
                "curator": c["creator_name"],
            })
        })
        .collect();
    let next = json["pagination"]["cursor"].as_str().map(|c| json!(c));
    Ok(json!({ "items": items, "cursor": next }))
}
