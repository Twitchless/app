use rand::Rng;
use serde::Serialize;
use serde_json::{json, Value};
use super::error::{AppError, AppResult};
pub const GQL_URL: &str = "https://gql.twitch.tv/gql";
const CHATTERS_CLIENT_ID: &str = "kd1unb4b3q4t58fwlpcbzcbnm76a8fp";
const CHATTERS_QUERY: &str = "query GetChannelChattersCount($name: String!) { channel(name: $name) { chatters { count } } }";
static CHAT_COUNTS: once_cell::sync::Lazy<std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, i64)>>> =
    once_cell::sync::Lazy::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
use crate::auth::WEB_CLIENT_ID;
fn http() -> reqwest::Client {
    static CLIENT: once_cell::sync::Lazy<reqwest::Client> = once_cell::sync::Lazy::new(|| {
        reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(6))
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_default()
    });
    CLIENT.clone()
}
static DEVICE_ID: once_cell::sync::Lazy<std::sync::Mutex<Option<String>>> =
    once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));
fn new_device_id() -> String {
    let id: String = rand::thread_rng()
        .sample_iter(rand::distributions::Alphanumeric)
        .take(32)
        .map(char::from)
        .collect();
    let _ = crate::settings::store_secret(crate::settings::KEY_DEVICE_ID, &id);
    id
}
fn device_id() -> String {
    if let Some(id) = DEVICE_ID.lock().unwrap().clone() {
        return id;
    }
    let stored = crate::settings::load_secret(crate::settings::KEY_DEVICE_ID)
        .ok()
        .flatten()
        .filter(|id| !id.trim().is_empty());
    let id = stored.unwrap_or_else(new_device_id);
    *DEVICE_ID.lock().unwrap() = Some(id.clone());
    id
}
fn reset_device_id() -> String {
    let id = new_device_id();
    *DEVICE_ID.lock().unwrap() = Some(id.clone());
    id
}
fn session_id() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let b: [u8; 16] = rng.gen();
    let mut s = String::with_capacity(36);
    for (i, byte) in b.iter().enumerate() {
        if i == 4 || i == 6 || i == 8 || i == 10 {
            s.push('-');
        }
        s.push_str(&format!("{:02x}", byte));
    }
    s
}
fn user_token() -> Option<String> {
    None
}
#[derive(Serialize)]
struct GqlRequest<'a> {
    query: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    variables: Option<Value>,
}
fn integrity_flagged(json: &Value) -> bool {
    json.get("errors")
        .and_then(|e| e.as_array())
        .map(|arr| {
            arr.iter().any(|e| {
                e["message"].as_str().map(|m| m.contains("integrity")) == Some(true)
            })
        })
        .unwrap_or(false)
}
const GQL_ATTEMPTS: u32 = 2;
fn retry_delay(attempt: u32) -> std::time::Duration {
    std::time::Duration::from_millis(250 * u64::from(attempt.pow(2)))
}
async fn send_gql(
    client_id: &str,
    device: &str,
    token: Option<&str>,
    body: &str,
) -> Result<(u16, String), String> {
    #[cfg(target_os = "windows")]
    {
        let curl = std::env::var("SystemRoot")
            .ok()
            .map(|root| format!("{root}\\System32\\curl.exe"))
            .filter(|path| std::path::Path::new(path).exists())
            .unwrap_or_else(|| "curl.exe".to_string());
        let mut cmd = tokio::process::Command::new(curl);
        cmd.args([
            "-sS",
            "--max-time",
            "15",
            "-X",
            "POST",
            GQL_URL,
            "-w",
            "\n%{http_code}",
            "-H",
            &format!("Client-ID: {client_id}"),
            "-H",
            "Content-Type: application/json",
            "-H",
            &format!("X-Device-Id: {device}"),
            "-H",
            &format!("Client-Session-Id: {}", session_id()),
        ]);
        if let Some(token) = token {
            cmd.args(["-H", &format!("Authorization: OAuth {token}")]);
        }
        cmd.args(["--data-binary", body]);
        cmd.creation_flags(0x0800_0000);
        let out = cmd
            .output()
            .await
            .map_err(|e| format!("gql curl: {e}"))?;
        if !out.status.success() {
            let detail = String::from_utf8_lossy(&out.stderr);
            return Err(format!("gql curl: {}", detail.trim()));
        }
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let (resp, code) = stdout
            .rsplit_once('\n')
            .ok_or_else(|| "gql curl: missing status".to_string())?;
        let code = code.trim().parse::<u16>().unwrap_or(0);
        Ok((code, resp.to_string()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut req = http()
            .post(GQL_URL)
            .header("Client-ID", client_id)
            .header("X-Device-Id", device)
            .header("Client-Session-Id", session_id())
            .header("Content-Type", "application/json")
            .body(body.to_string());
        if let Some(token) = token {
            req = req.header("Authorization", format!("OAuth {token}"));
        }
        let resp = req.send().await.map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        Ok((status, text))
    }
}
async fn post(query: &str, variables: Option<Value>) -> AppResult<Value> {
    let token = user_token();
    let client_id = if token.is_some() {
        super::auth::configured_client_id()
    } else {
        WEB_CLIENT_ID.to_string()
    };
    let body = GqlRequest { query, variables };
    let body_str = serde_json::to_string(&body)
        .map_err(|e| AppError::Network(format!("gql: {e}")))?;
    let mut device = device_id();
    let mut device_refreshed = false;
    let mut attempt = 0;
    loop {
        attempt += 1;
        let (status, text) = match send_gql(&client_id, &device, token.as_deref(), &body_str).await {
            Ok(resp) => resp,
            Err(e) => {
                if attempt < GQL_ATTEMPTS {
                    log::warn!("gql: request failed ({e}) — retrying");
                    tokio::time::sleep(retry_delay(attempt)).await;
                    continue;
                }
                return Err(AppError::Network(format!("gql: {e}")));
            }
        };
        let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            let transient = status >= 500 || status == 429 || status == 408;
            if transient && attempt < GQL_ATTEMPTS {
                log::warn!("gql: HTTP {status} — retrying");
                tokio::time::sleep(retry_delay(attempt)).await;
                continue;
            }
            let detail: String = text.chars().take(300).collect();
            return Err(AppError::Network(format!("gql: HTTP {status} {detail}")));
        }
        if json.is_null() {
            if attempt < GQL_ATTEMPTS {
                log::warn!(
                    "gql: unreadable response ({} bytes) — retrying",
                    text.len()
                );
                tokio::time::sleep(retry_delay(attempt)).await;
                continue;
            }
            return Err(AppError::Network(
                "gql: Twitch returned an empty response — check the connection and try again".into(),
            ));
        }
        if integrity_flagged(&json) && !device_refreshed && attempt < GQL_ATTEMPTS {
            device_refreshed = true;
            device = reset_device_id();
            log::warn!("gql: integrity check rejected this client — retrying with a fresh device id");
            continue;
        }
        if let Some(errors) = json.get("errors").and_then(|e| e.as_array()) {
            let unauth = errors.iter().any(|e| {
                e["extensions"]["code"] == "Unauthenticated"
            });
            if unauth {
                return Err(AppError::Auth("gql: unauthenticated".into()));
            }
            let msg = errors
                .iter()
                .filter_map(|e| e["message"].as_str())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(AppError::Network(format!("gql errors: {msg}")));
        }
        let data = json.get("data").cloned().unwrap_or(Value::Null);
        if data.is_null() {
            if attempt < GQL_ATTEMPTS {
                log::warn!("gql: response carried no data — retrying");
                tokio::time::sleep(retry_delay(attempt)).await;
                continue;
            }
            return Err(AppError::Network(
                "gql: Twitch returned no data — check the connection and try again".into(),
            ));
        }
        let unusable = data
            .as_object()
            .map(|obj| obj.is_empty() || obj.values().all(Value::is_null))
            .unwrap_or(false);
        if unusable && attempt < GQL_ATTEMPTS {
            device = reset_device_id();
            log::warn!(
                "gql: Twitch ignored this device id (empty data) — retrying with a fresh one"
            );
            continue;
        }
        return Ok(data);
    }
}
async fn post_ops(ops: &[GqlRequest<'_>]) -> AppResult<Value> {
    let token = user_token();
    let client_id = if token.is_some() {
        super::auth::configured_client_id()
    } else {
        WEB_CLIENT_ID.to_string()
    };
    let body_str = serde_json::to_string(ops)
        .map_err(|e| AppError::Network(format!("gql batch: {e}")))?;
    let mut device = device_id();
    let mut attempt = 0;
    loop {
        attempt += 1;
        let (status, text) = match send_gql(&client_id, &device, token.as_deref(), &body_str).await {
            Ok(resp) => resp,
            Err(e) => {
                if attempt < GQL_ATTEMPTS {
                    log::warn!("gql batch: request failed ({e}) — retrying");
                    tokio::time::sleep(retry_delay(attempt)).await;
                    continue;
                }
                return Err(AppError::Network(format!("gql batch: {e}")));
            }
        };
        let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            return Err(AppError::Network(format!("gql batch: HTTP {status}")));
        }
        let unusable = json
            .as_array()
            .map(|arr| {
                !arr.is_empty()
                    && arr.iter().all(|res| {
                        res["data"]
                            .as_object()
                            .map(|obj| obj.is_empty() || obj.values().all(Value::is_null))
                            .unwrap_or(true)
                    })
            })
            .unwrap_or(false);
        if unusable && attempt < GQL_ATTEMPTS {
            device = reset_device_id();
            log::warn!(
                "gql batch: Twitch ignored this device id — retrying with a fresh one"
            );
            continue;
        }
        return Ok(json);
    }
}
pub async fn user_avatars_by_ids(
    ids: &[String],
) -> AppResult<std::collections::HashMap<String, String>> {
    let mut out = std::collections::HashMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    for chunk in ids.chunks(100) {
        let ops: Vec<GqlRequest> = chunk
            .iter()
            .map(|id| GqlRequest {
                query: "query U($id: ID!) { user(id: $id) { id profileImageURL(width: 150) } }",
                variables: Some(json!({ "id": id })),
            })
            .collect();
        let json = post_ops(&ops).await?;
        if let Some(arr) = json.as_array() {
            for res in arr {
                let u = &res["data"]["user"];
                if let (Some(id), Some(url)) = (u["id"].as_str(), u["profileImageURL"].as_str()) {
                    out.insert(id.to_string(), url.to_string());
                }
            }
        }
    }
    Ok(out)
}
pub async fn game_viewer_counts(names: &[String]) -> AppResult<Value> {
    if names.is_empty() {
        return Ok(json!({}));
    }
    let ops: Vec<GqlRequest> = names
        .iter()
        .map(|n| GqlRequest {
            query: "query GameViewers($name: String!) { game(name: $name) { id displayName viewersCount } }",
            variables: Some(json!({ "name": n })),
        })
        .collect();
    let json = post_ops(&ops).await?;
    let mut out = serde_json::Map::new();
    if let Some(arr) = json.as_array() {
        for res in arr {
            if let Some(g) = res["data"]["game"].as_object() {
                if let (Some(name), Some(count)) = (
                    g.get("displayName").and_then(|v| v.as_str()),
                    g.get("viewersCount").and_then(|v| v.as_i64()),
                ) {
                    out.insert(name.to_string(), json!(count));
                }
            }
        }
    }
    Ok(Value::Object(out))
}
const Q_CHANNEL: &str = r#"
query Channel($login: String!) {
  user(login: $login) {
    id login displayName description createdAt profileImageURL(width: 300) bannerImageURL
    followers { totalCount }
    roles { isPartner isAffiliate }
    primaryTeam { name displayName }
    channel { socialMedias { name url } schedule { segments { title startAt } } }
    panels { __typename ... on DefaultPanel { title linkURL description } }
    stream {
      id title viewersCount startedAt: createdAt
      game { id displayName }
      previewImageURL(width: 1280, height: 720)
    }
  }
}"#;
const Q_STREAMS: &str = r#"
query Streams($limit: Int!, $cursor: Cursor) {
  streams(first: $limit, after: $cursor) {
    edges { cursor node {
      id title viewersCount startedAt: createdAt
      previewImageURL(width: 320, height: 180)
      game { id displayName }
      broadcaster { id login displayName profileImageURL(width: 150) }
    } }
  }
}"#;
const Q_TOP_GAMES: &str = r#"
query TopGames($limit: Int!, $cursor: Cursor) {
  games(first: $limit, after: $cursor) {
    edges { cursor node { id displayName viewersCount boxArtURL } }
  }
}"#;
const Q_GAME_STREAMS: &str = r#"
query GameStreams($name: String!, $limit: Int!, $cursor: Cursor) {
  game(name: $name) {
    id displayName viewersCount
    streams(first: $limit, after: $cursor) {
      edges { cursor node {
        id title viewersCount startedAt: createdAt
        previewImageURL(width: 320, height: 180)
        game { id displayName }
        broadcaster { id login displayName profileImageURL(width: 150) }
      } }
    }
  }
}"#;
const Q_SEARCH: &str = r#"
query Search($query: String!) {
  searchFor(platform: "web", userQuery: $query) {
    channels { items { ... on User { id login displayName profileImageURL(width: 150) stream { id viewersCount } } } }
    games { items { ... on Game { id displayName boxArtURL } } }
  }
}"#;
const Q_VIDEOS: &str = r#"
query Videos($login: String!, $limit: Int!, $cursor: Cursor) {
  user(login: $login) {
    videos(first: $limit, after: $cursor, type: ARCHIVE) {
      edges { cursor node {
        id title lengthSeconds createdAt viewCount
        previewThumbnailURL(width: 320, height: 180)
        game { displayName }
      } }
    }
  }
}"#;
const Q_VIDEO: &str = r#"
query Video($id: ID!) {
  video(id: $id) {
    id title lengthSeconds createdAt viewCount
    previewThumbnailURL(width: 320, height: 180)
    game { displayName }
  }
}"#;
const Q_CLIPS: &str = r#"
query Clips($login: String!, $limit: Int!) {
  user(login: $login) {
    clips(first: $limit, criteria: {sort: TRENDING}) {
      edges { node {
        id slug title viewCount durationSeconds createdAt
        thumbnailURL(width: 320, height: 180)
        curator { displayName }
      } }
    }
  }
}"#;
const Q_CLIP: &str = r#"
query Clip($slug: ID!) {
  clip(slug: $slug) {
    id slug title viewCount durationSeconds createdAt
    thumbnailURL(width: 640, height: 360)
    curator { displayName }
    broadcaster { login displayName }
    game { name }
  }
}"#;
const Q_USERS_BY_IDS: &str = r#"
query UsersByIds($ids: [ID!]!) {
  users(ids: $ids) {
    id login displayName profileImageURL(width: 150)
    stream { id viewersCount game { displayName } }
  }
}"#;
const Q_GAME_ID: &str = r#"query GameId($name: String!) { game(name: $name) { id displayName boxArtURL } }"#;
const Q_USER_CARD: &str = r#"
query UserCard($login: String!) {
  user(login: $login) {
    id login displayName description
    profileImageURL(width: 150)
    followers { totalCount }
    createdAt
    stream { viewersCount game { displayName } }
  }
}"#;
fn node_stream(n: &Value) -> Option<Value> {
    let s = n.get("stream")?;
    if s.is_null() {
        return None;
    }
    Some(json!({
        "id": s["id"],
        "title": s["title"],
        "viewers": s["viewersCount"],
        "startedAt": s["startedAt"],
        "preview": s["previewImageURL"],
        "game": s["game"]["displayName"],
        "broadcasterLogin": n["login"],
        "broadcasterName": n["displayName"],
        "avatar": n["profileImageURL"],
    }))
}
fn stream_node(s: &Value, login_key: &str) -> Value {
    let b = &s["broadcaster"];
    json!({
        "id": s["id"],
        "title": s["title"],
        "viewers": s["viewersCount"],
        "startedAt": s["startedAt"],
        "preview": s["previewImageURL"],
        "game": s["game"]["displayName"],
        "broadcasterLogin": if login_key == "broadcaster" { b["login"].clone() } else { s["broadcaster"]["login"].clone() },
        "broadcasterName": b["displayName"],
        "avatar": b["profileImageURL"],
    })
}
fn panel_label(p: &Value, url: &str) -> String {
    if let Some(t) = p["title"].as_str() {
        let t = t.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    if let Some(d) = p["description"].as_str() {
        if let Some(start) = d.find('[') {
            if let Some(rel) = d[start..].find("](") {
                let raw = &d[start + 1..start + rel];
                let clean: String = raw.chars().filter(|c| !matches!(c, '*' | '_' | '`')).collect();
                let clean = clean.trim().to_lowercase();
                const GENERIC: [&str; 8] = ["click here", "click this", "here", "click", "link", "donate", "subscribe", "follow"];
                if !clean.is_empty() && !GENERIC.contains(&clean.as_str()) {
                    return raw.chars().filter(|c| !matches!(c, '*' | '_' | '`')).collect();
                }
            }
        }
    }
    url.split("//").nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or(url)
        .trim_start_matches("www.")
        .to_string()
}
fn is_external(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.starts_with("http://") && !lower[7..].split('/').next().unwrap_or("").ends_with("twitch.tv")
        || lower.starts_with("https://") && !lower[8..].split('/').next().unwrap_or("").ends_with("twitch.tv")
}
pub async fn channel(login: &str) -> AppResult<Value> {
    let mut data = post(Q_CHANNEL, Some(json!({ "login": login }))).await?;
    if data["user"].is_null() {
        log::warn!("gql: no channel data for '{login}' — retrying once");
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        data = post(Q_CHANNEL, Some(json!({ "login": login }))).await?;
    }
    let u = &data["user"];
    if u.is_null() {
        return Err(AppError::Network(format!("channel '{login}' not found")));
    }
    let stream = node_stream(u);
    let live = stream.is_some();
    let mut socials: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let norm = |s: &str| s.trim().trim_end_matches('/').to_lowercase();
    for p in u["panels"].as_array().cloned().unwrap_or_default() {
        let Some(url) = p["linkURL"].as_str().map(|s| s.to_string()) else { continue };
        if !is_external(&url) {
            continue;
        }
        let key = norm(&url);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        socials.push(json!({ "name": panel_label(&p, &url), "url": url }));
    }
    for s in u["channel"]["socialMedias"].as_array().cloned().unwrap_or_default() {
        let Some(url) = s["url"].as_str().map(|s| s.to_string()) else { continue };
        let key = norm(&url);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        socials.push(json!({ "name": s["name"].as_str().unwrap_or("link"), "url": url }));
    }
    Ok(json!({
        "id": u["id"], "login": u["login"], "displayName": u["displayName"],
        "description": u["description"], "createdAt": u["createdAt"],
        "avatar": u["profileImageURL"], "banner": u["bannerImageURL"],
        "followers": u["followers"]["totalCount"],
        "isPartner": u["roles"]["isPartner"],
        "isAffiliate": u["roles"]["isAffiliate"],
        "team": u["primaryTeam"],
        "socials": socials,
        "schedule": u["channel"]["schedule"],
        "live": live,
        "stream": stream,
    }))
}
pub async fn streams(limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let data = post(
        Q_STREAMS,
        Some(json!({ "limit": limit, "cursor": cursor })),
    )
    .await?;
    let edges = data["streams"]["edges"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = edges.iter().map(|e| stream_node(&e["node"], "broadcaster")).collect();
    let next = edges.last().and_then(|e| e["cursor"].as_str()).map(|c| json!(c));
    Ok(json!({ "items": items, "cursor": next }))
}
pub async fn top_games(limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let data = post(Q_TOP_GAMES, Some(json!({ "limit": limit, "cursor": cursor }))).await?;
    if data["games"].is_null() {
        return Err(AppError::Network(
            "gql: Twitch did not return categories — try again".into(),
        ));
    }
    let edges = data["games"]["edges"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = edges
        .iter()
        .map(|e| json!({
            "id": e["node"]["id"], "name": e["node"]["displayName"],
            "viewers": e["node"]["viewersCount"], "boxArt": e["node"]["boxArtURL"],
        }))
        .collect();
    let next = edges.last().and_then(|e| e["cursor"].as_str()).map(|c| json!(c));
    Ok(json!({ "items": items, "cursor": next }))
}
pub async fn game_streams(game: &str, limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let data = post(
        Q_GAME_STREAMS,
        Some(json!({ "name": game, "limit": limit, "cursor": cursor })),
    )
    .await?;
    let g = &data["game"];
    if g.is_null() {
        return Err(AppError::Network(format!("game '{game}' not found")));
    }
    let edges = g["streams"]["edges"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = edges.iter().map(|e| stream_node(&e["node"], "broadcaster")).collect();
    let next = edges.last().and_then(|e| e["cursor"].as_str()).map(|c| json!(c));
    Ok(json!({
        "game": { "id": g["id"], "name": g["displayName"], "viewers": g["viewersCount"], "boxArt": g["boxArtURL"] },
        "items": items, "cursor": next,
    }))
}
pub async fn search(query: &str) -> AppResult<Value> {
    let mut data = post(Q_SEARCH, Some(json!({ "query": query }))).await?;
    if data["searchFor"].is_null() {
        reset_device_id();
        log::warn!("gql: search was rejected for this device id — retrying with a fresh one");
        data = post(Q_SEARCH, Some(json!({ "query": query }))).await?;
    }
    if data["searchFor"].is_null() {
        return Err(AppError::Network(
            "gql: Twitch returned no search results — try again".into(),
        ));
    }
    let channels = data["searchFor"]["channels"]["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|u| {
            json!({
                "id": u["id"], "login": u["login"], "displayName": u["displayName"],
                "avatar": u["profileImageURL"],
                "live": !u["stream"].is_null(),
                "viewers": u["stream"]["viewersCount"],
            })
        })
        .collect::<Vec<_>>();
    let games = data["searchFor"]["games"]["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|g| json!({ "id": g["id"], "name": g["displayName"], "boxArt": g["boxArtURL"] }))
        .collect::<Vec<_>>();
    Ok(json!({ "channels": channels, "games": games }))
}
pub async fn videos(login: &str, limit: i64, cursor: Option<&str>) -> AppResult<Value> {
    let data = post(
        Q_VIDEOS,
        Some(json!({ "login": login, "limit": limit, "cursor": cursor })),
    )
    .await?;
    let edges = data["user"]["videos"]["edges"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = edges
        .iter()
        .map(|e| {
            let n = &e["node"];
            json!({
                "id": n["id"], "title": n["title"], "length": n["lengthSeconds"],
                "createdAt": n["createdAt"], "views": n["viewCount"],
                "preview": n["previewThumbnailURL"], "game": n["game"]["displayName"],
            })
        })
        .collect();
    let next = edges.last().and_then(|e| e["cursor"].as_str()).map(|c| json!(c));
    Ok(json!({ "items": items, "cursor": next }))
}
pub async fn video(id: &str) -> AppResult<Value> {
    let data = post(Q_VIDEO, Some(json!({ "id": id }))).await?;
    let v = &data["video"];
    if v.is_null() {
        return Err(AppError::Network(format!("video '{id}' not found")));
    }
    Ok(json!({
        "id": v["id"], "title": v["title"], "length": v["lengthSeconds"],
        "createdAt": v["createdAt"], "views": v["viewCount"],
        "preview": v["previewThumbnailURL"], "game": v["game"]["displayName"],
    }))
}
pub async fn clips(login: &str, limit: i64) -> AppResult<Value> {
    let data = post(Q_CLIPS, Some(json!({ "login": login.to_lowercase(), "limit": limit }))).await?;
    let edges = data["user"]["clips"]["edges"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = edges
        .iter()
        .map(|e| {
            let n = &e["node"];
            json!({
                "id": n["id"], "slug": n["slug"], "title": n["title"],
                "length": n["durationSeconds"], "createdAt": n["createdAt"],
                "views": n["viewCount"], "preview": n["thumbnailURL"],
                "curator": n["curator"]["displayName"],
            })
        })
        .collect();
    Ok(json!({ "items": items }))
}
pub async fn clip(slug: &str) -> AppResult<Value> {
    let data = post(Q_CLIP, Some(json!({ "slug": slug }))).await?;
    let c = &data["clip"];
    if c.is_null() {
        return Err(AppError::Network(format!("clip '{slug}' not found")));
    }
    Ok(json!({
        "id": c["id"], "slug": c["slug"], "title": c["title"],
        "length": c["durationSeconds"], "createdAt": c["createdAt"],
        "views": c["viewCount"], "preview": c["thumbnailURL"],
        "curator": c["curator"]["displayName"],
        "broadcasterLogin": c["broadcaster"]["login"],
        "broadcasterName": c["broadcaster"]["displayName"],
        "game": c["game"]["name"],
    }))
}
pub async fn users_by_ids(ids: &[String]) -> AppResult<Value> {
    let data = post(Q_USERS_BY_IDS, Some(json!({ "ids": ids }))).await?;
    let items: Vec<Value> = data["users"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|u| {
            json!({
                "id": u["id"], "login": u["login"], "displayName": u["displayName"],
                "avatar": u["profileImageURL"],
                "live": !u["stream"].is_null(),
                "viewers": u["stream"]["viewersCount"],
                "game": u["stream"]["game"]["displayName"],
            })
        })
        .collect();
    Ok(json!({ "items": items }))
}
pub async fn user_card(login: &str) -> AppResult<Value> {
    let data = post(Q_USER_CARD, Some(json!({ "login": login.to_lowercase() }))).await?;
    let u = &data["user"];
    if u.is_null() {
        return Err(AppError::Network(format!("user '{login}' not found")));
    }
    Ok(json!({
        "id": u["id"],
        "login": u["login"],
        "displayName": u["displayName"],
        "description": u["description"],
        "avatar": u["profileImageURL"],
        "followers": u["followers"]["totalCount"],
        "createdAt": u["createdAt"],
        "viewers": u["stream"]["viewersCount"],
        "game": u["stream"]["game"]["displayName"],
    }))
}
pub async fn game_id(name: &str) -> AppResult<Value> {
    let data = post(Q_GAME_ID, Some(json!({ "name": name }))).await?;
    Ok(json!({
        "id": data["game"]["id"],
        "name": data["game"]["displayName"],
        "boxArt": data["game"]["boxArtURL"],
    }))
}
fn chat_count_via_curl(login: &str) -> AppResult<i64> {
    let curl = if cfg!(target_os = "windows") {
        std::env::var("SystemRoot")
            .ok()
            .map(|root| format!("{root}\\System32\\curl.exe"))
            .filter(|path| std::path::Path::new(path).exists())
            .unwrap_or_else(|| "curl.exe".to_string())
    } else {
        "curl".to_string()
    };
    let body = json!({ "query": CHATTERS_QUERY, "variables": { "name": login } }).to_string();
    let mut cmd = std::process::Command::new(curl);
    cmd.args([
        "-sS",
        "--max-time",
        "10",
        "-X",
        "POST",
        GQL_URL,
        "-H",
        "Client-ID: kd1unb4b3q4t58fwlpcbzcbnm76a8fp",
        "-H",
        "Content-Type: application/json",
        "--data-binary",
        body.as_str(),
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd
        .output()
        .map_err(|e| AppError::Network(format!("gql chatters curl: {e}")))?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr);
        return Err(AppError::Network(format!("gql chatters curl: {}", detail.trim())));
    }
    let json: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| AppError::Network(format!("gql chatters curl: {e}")))?;
    let count = json["data"]["channel"]["chatters"]["count"]
        .as_i64()
        .ok_or_else(|| AppError::Network("gql chatters curl: no count".into()))?;
    Ok(count)
}
pub async fn chat_count(login: &str) -> AppResult<i64> {
    let login = login.to_lowercase();
    if let Ok(cache) = CHAT_COUNTS.lock() {
        if let Some((at, count)) = cache.get(&login) {
            if at.elapsed() < std::time::Duration::from_secs(30) {
                return Ok(*count);
            }
        }
    }
    if cfg!(target_os = "windows") {
        if let Ok(count) = chat_count_via_curl(&login) {
            if let Ok(mut cache) = CHAT_COUNTS.lock() {
                if cache.len() > 200 {
                    cache.clear();
                }
                cache.insert(login.clone(), (std::time::Instant::now(), count));
            }
            return Ok(count);
        }
    }
    let body = json!({ "query": CHATTERS_QUERY, "variables": { "name": &login } });
    let resp = http()
        .post(GQL_URL)
        .header("Client-ID", CHATTERS_CLIENT_ID)
        .json(&body)
        .send()
        .await?;
    let status = resp.status();
    let json: Value = resp.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(AppError::Network(format!("gql chatters: {status}")));
    }
    let count = json["data"]["channel"]["chatters"]["count"]
        .as_i64()
        .ok_or_else(|| AppError::Network("gql chatters: no count".into()))?;
    if let Ok(mut cache) = CHAT_COUNTS.lock() {
        if cache.len() > 200 {
            cache.clear();
        }
        cache.insert(login, (std::time::Instant::now(), count));
    }
    Ok(count)
}
