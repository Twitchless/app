use base64::Engine;
use rand::RngCore;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use tokio::sync::Mutex;
use super::error::{AppError, AppResult};
use super::settings::{self, KEY_ACCESS, KEY_REFRESH};
pub const DEFAULT_CLIENT_ID: &str = "8tek8s5n21of20helozvw6ann8d2cm";
pub const WEB_CLIENT_ID: &str = "kimne78kx3ncx6brgo4mv6wki5h1ko";
const AUTH_URL: &str = "https://id.twitch.tv/oauth2/authorize";
const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
pub const SCOPES: &str = "user:read:follows user:read:emotes chat:read chat:edit";
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub logged_in: bool,
    pub user_id: String,
    pub user_login: String,
    pub avatar: Option<String>,
    pub expires_at: Option<u64>,
}
fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .unwrap_or_default()
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLoginStart {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
}
pub async fn device_start(client_id: &str) -> AppResult<DeviceLoginStart> {
    let resp = http()
        .post("https://id.twitch.tv/oauth2/device")
        .query(&[
            ("client_id", client_id),
            ("scopes", SCOPES),
        ])
        .send()
        .await?;
    let json: serde_json::Value = resp.json().await?;
    let user_code = json["user_code"]
        .as_str()
        .ok_or_else(|| AppError::Auth(format!("device flow start failed: {json}")))?
        .to_string();
    if let Some(dc) = json["device_code"].as_str() {
        *DEVICE_CODE.lock().await = Some(dc.to_string());
    }
    Ok(DeviceLoginStart {
        user_code,
        verification_uri: json["verification_uri"].as_str().unwrap_or("https://www.twitch.tv/activate").to_string(),
        expires_in: json["expires_in"].as_u64().unwrap_or(1800),
    })
}
pub async fn device_poll(client_id: &str) -> AppResult<serde_json::Value> {
    let device_code = {
        let guard = DEVICE_CODE.lock().await;
        guard.clone().ok_or_else(|| AppError::Auth("no device login in progress".into()))?
    };
    let mut interval: u64 = 5;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1800);
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
        if std::time::Instant::now() >= deadline {
            return Err(AppError::Auth("device login expired — start again".into()));
        }
        let resp = http()
            .post("https://id.twitch.tv/oauth2/token")
            .query(&[
                ("client_id", client_id),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", device_code.as_str()),
            ])
            .send()
            .await?;
        let json: serde_json::Value = resp.json().await?;
        if json.get("access_token").is_some() {
            let mut guard = DEVICE_CODE.lock().await;
            *guard = None;
            return Ok(json);
        }
        let msg = json.to_string().to_lowercase();
        if msg.contains("authorization_pending") {
            continue;
        }
        if msg.contains("slow_down") {
            interval = (interval + 5).min(30);
            continue;
        }
        let mut guard = DEVICE_CODE.lock().await;
        *guard = None;
        return Err(AppError::Auth(format!("device login failed: {json}")));
    }
}
static DEVICE_CODE: once_cell::sync::Lazy<Mutex<Option<String>>> =
    once_cell::sync::Lazy::new(|| Mutex::new(None));
pub fn configured_client_id() -> String {
    let from_settings = settings::load().twitch_client_id;
    if !from_settings.trim().is_empty() {
        return from_settings.trim().to_string();
    }
    std::env::var("TWITCH_CLIENT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| DEFAULT_CLIENT_ID.into())
}
pub fn session_client_id() -> String {
    match settings::load_secret(settings::KEY_SESSION_CLIENT_ID) {
        Ok(Some(id)) if !id.trim().is_empty() => id.trim().to_string(),
        _ => configured_client_id(),
    }
}
pub fn client_id_usable_for_login() -> bool {
    configured_client_id() != WEB_CLIENT_ID
}
pub fn has_stored_session() -> bool {
    matches!(settings::load_secret(KEY_ACCESS), Ok(Some(t)) if !t.is_empty())
        && !settings::load().token_user_id.is_empty()
}
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}
pub fn new_pkce() -> Pkce {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
    Pkce { verifier, challenge }
}
pub fn authorize_url(client_id: &str, redirect_port: u16, pkce: &Pkce) -> String {
    let redirect = format!("http://localhost:{redirect_port}/callback");
    url::Url::parse_with_params(
        AUTH_URL,
        &[
            ("response_type", "code"),
            ("client_id", client_id),
            ("redirect_uri", redirect.as_str()),
            ("scope", SCOPES),
            ("code_challenge", pkce.challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("force_verify", "true"),
        ],
    )
    .map(|u| u.to_string())
    .unwrap_or_default()
}
pub fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let url_w: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR::null(),
                PCWSTR::from_raw(url_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}
pub async fn wait_for_code(port: u16) -> AppResult<String> {
    static WAITER_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let my_gen = WAITER_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let code = tokio::task::spawn_blocking(move || -> AppResult<String> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
        let listener = {
            let mut last_err = None;
            let mut listener = None;
            for _ in 0..40 {
                if WAITER_GEN.load(std::sync::atomic::Ordering::SeqCst) != my_gen {
                    return Err(AppError::Auth("login cancelled".into()));
                }
                match TcpListener::bind(("127.0.0.1", port)) {
                    Ok(l) => {
                        listener = Some(l);
                        break;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
            }
            listener.ok_or_else(|| {
                AppError::Auth(format!(
                    "cannot bind port {port}: {}",
                    last_err.map(|e| e.to_string()).unwrap_or_default()
                ))
            })?
        };
        listener
            .set_nonblocking(true)
            .map_err(|e| AppError::Auth(e.to_string()))?;
        let (mut stream, _) = loop {
            if WAITER_GEN.load(std::sync::atomic::Ordering::SeqCst) != my_gen
                || std::time::Instant::now() >= deadline
            {
                return Err(AppError::Auth(
                    "login timed out — no redirect received within 5 minutes. If the browser \"does not match\" the redirect, register your own client ID (Settings → Twitch API).".into(),
                ));
            }
            match listener.accept() {
                Ok(pair) => break pair,
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) => return Err(AppError::Auth(e.to_string())),
            }
        };
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(30)));
        let mut buf = String::new();
        let mut reader = BufReader::new(stream.try_clone().map_err(|e| AppError::Auth(e.to_string()))?);
        let _ = reader.read_line(&mut buf);
        let _ = stream.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<html><body><h2>Login complete.</h2>You can close this window and return to Twitchless.</body></html>",
        );
        let _ = stream.flush();
        let target = buf.split_whitespace().nth(1).unwrap_or_default().to_string();
        let q = target.split('?').nth(1).unwrap_or_default().to_string();
        for pair in q.split('&') {
            let mut kv = pair.splitn(2, '=');
            let k = kv.next().unwrap_or_default();
            if k == "code" {
                let v = kv.next().unwrap_or_default().to_string();
                if !v.is_empty() {
                    return Ok(v);
                }
            }
            if k == "error" {
                return Err(AppError::Auth(format!(
                    "authorization failed: {}",
                    kv.next().unwrap_or_default()
                )));
            }
        }
        Err(AppError::Auth("no authorization code in redirect".into()))
    })
    .await
    .map_err(|e| AppError::Auth(format!("callback task: {e}")))??;
    Ok(code)
}
pub async fn exchange_code(
    client_id: &str,
    redirect_port: u16,
    code: &str,
    verifier: &str,
) -> AppResult<serde_json::Value> {
    let redirect = format!("http://localhost:{redirect_port}/callback");
    let secret = settings::load_secret(settings::KEY_CLIENT_SECRET)?.unwrap_or_default();
    let base = vec![
        ("client_id", client_id.to_string()),
        ("grant_type", "authorization_code".to_string()),
        ("code", code.to_string()),
        ("redirect_uri", redirect),
        ("code_verifier", verifier.to_string()),
    ];
    if !secret.trim().is_empty() {
        let mut with_secret = base.clone();
        with_secret.push(("client_secret", secret));
        let resp = http().post(TOKEN_URL).query(&with_secret).send().await?;
        let json: serde_json::Value = resp.json().await?;
        if json.get("access_token").is_some() {
            return Ok(json);
        }
        let msg = json.to_string().to_lowercase();
        if !(msg.contains("invalid client credentials") || msg.contains("invalid client secret")) {
            return Err(AppError::Auth(format!("token exchange failed: {json}")));
        }
        log::warn!("stored client secret rejected (belongs to another app?) — deleting it and retrying PKCE without it");
        let _ = settings::delete_secret(settings::KEY_CLIENT_SECRET);
    }
    let resp = http().post(TOKEN_URL).query(&base).send().await?;
    let json: serde_json::Value = resp.json().await?;
    if json.get("access_token").is_none() {
        let msg = json.to_string().to_lowercase();
        if msg.contains("invalid authorization code") || msg.contains("grant") {
            return Err(AppError::Auth(
                "the authorization code was already used by an earlier failed attempt — click Log in again for a fresh one".into(),
            ));
        }
        return Err(AppError::Auth(format!("token exchange failed: {json}")));
    }
    Ok(json)
}
pub async fn store_tokens(token_json: &serde_json::Value) -> AppResult<SessionInfo> {
    let access = token_json["access_token"]
        .as_str()
        .ok_or_else(|| AppError::Auth("missing access_token".into()))?;
    let refresh = token_json["refresh_token"].as_str().unwrap_or_default();
    let expires_in = token_json["expires_in"].as_u64().unwrap_or(3600);
    if !refresh.is_empty() && !store_refresh_verified(refresh) {
        return Err(AppError::Auth(
            "could not save the twitch refresh token to the system keychain".into(),
        ));
    }
    *REFRESH_OVERRIDE.lock().unwrap() = None;
    settings::store_secret(KEY_ACCESS, access)?;
    settings::store_secret(settings::KEY_SESSION_CLIENT_ID, configured_client_id().trim())?;
    reset_stale();
    let users = crate::helix::helix_get(access, "users", &[], true).await?;
    let (user_id, user_login, avatar) = users["data"][0]
        .as_object()
        .map(|u| {
            (
                u["id"].as_str().unwrap_or_default().to_string(),
                u["login"].as_str().unwrap_or_default().to_string(),
                u["profile_image_url"].as_str().map(|s| s.to_string()),
            )
        })
        .ok_or_else(|| AppError::Auth("token validation failed (/users empty)".into()))?;
    let mut st = settings::load();
    st.token_user_id = user_id.clone();
    st.token_user_login = user_login.clone();
    st.token_avatar = avatar.clone();
    st.token_expires_at =
        Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() + expires_in);
    settings::save(&st)?;
    LAST_REFRESH_SECS.store(now_secs(), std::sync::atomic::Ordering::SeqCst);
    *VALIDATE_CACHE.lock().unwrap() = None;
    aclog(&format!("signed in as {user_login}"));
    Ok(SessionInfo { logged_in: true, user_id, user_login, avatar, expires_at: st.token_expires_at })
}
pub fn access_token() -> AppResult<String> {
    settings::load_secret(KEY_ACCESS)?
        .filter(|t| !t.is_empty())
        .ok_or_else(|| AppError::Auth("not logged in".into()))
}
pub fn refresh_token() -> AppResult<String> {
    if let Some(t) = REFRESH_OVERRIDE.lock().unwrap().clone() {
        if !t.is_empty() {
            return Ok(t);
        }
    }
    settings::load_secret(KEY_REFRESH)?
        .filter(|t| !t.is_empty())
        .ok_or_else(|| AppError::Auth("no refresh token".into()))
}
fn store_refresh_verified(token: &str) -> bool {
    for attempt in 0..3u32 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(300 * u64::from(attempt)));
        }
        if settings::store_secret(KEY_REFRESH, token).is_ok()
            && settings::load_secret(KEY_REFRESH).ok().flatten().as_deref() == Some(token)
        {
            return true;
        }
    }
    false
}
async fn post_token<K: AsRef<str> + serde::Serialize, V: AsRef<str> + serde::Serialize>(query: &[(K, V)]) -> AppResult<serde_json::Value> {
    let mut last_err: Option<AppError> = None;
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
        }
        match http()
            .post(TOKEN_URL)
            .query(query)
            .send()
            .await
        {
            Ok(resp) => match resp.json::<serde_json::Value>().await {
                Ok(json) => return Ok(json),
                Err(e) => last_err = Some(AppError::Auth(format!("token endpoint: {e}"))),
            },
            Err(e) => last_err = Some(AppError::Network(format!("token endpoint: {e}"))),
        }
    }
    Err(last_err.unwrap_or_else(|| AppError::Network("token endpoint unreachable".into())))
}
pub async fn refresh_access() -> AppResult<SessionInfo> {
    let _guard = REFRESH_LOCK.lock().await;
    refresh_access_inner().await
}
async fn refresh_access_inner() -> AppResult<SessionInfo> {
    if dead_session_recent() {
        return Err(AppError::Auth(DEAD_SESSION_MSG.into()));
    }
    let last = LAST_REFRESH_SECS.load(std::sync::atomic::Ordering::SeqCst);
    if last > 0 {
        let elapsed = now_secs().saturating_sub(last);
        let s = settings::load();
        let access_ok = matches!(settings::load_secret(KEY_ACCESS), Ok(Some(t)) if !t.is_empty());
        let expires_soon = s.token_expires_at.map(|exp| now_secs() + 60 >= exp).unwrap_or(true);
        if elapsed < REFRESH_THROTTLE_SECS && access_ok && !s.token_user_id.is_empty() && !expires_soon {
            log::debug!("refresh throttled — token already rotated {elapsed}s ago");
            return Ok(session_from_settings());
        }
    }
    let mut client_id = session_client_id();
    let mut last_json = serde_json::Value::Null;
    for attempt in 0..3u32 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(1500 * u64::from(attempt))).await;
            if last_refresh_within(90) {
                log::info!("another refresh path already rotated the token — reusing it");
                return Ok(session_from_settings());
            }
        }
        let refresh = refresh_token()?;
        let secret = settings::load_secret(settings::KEY_CLIENT_SECRET)?.unwrap_or_default();
        let base = vec![
            ("client_id", client_id.clone()),
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", refresh),
        ];
        let json = if !secret.trim().is_empty() {
            let mut with_secret = base.clone();
            with_secret.push(("client_secret", secret));
            let json = post_token(&with_secret).await?;
            let msg = json.to_string().to_lowercase();
            if json.get("access_token").is_some() {
                json
            } else if msg.contains("invalid client credentials") || msg.contains("invalid client secret") {
                let _ = settings::delete_secret(settings::KEY_CLIENT_SECRET);
                post_token(&base).await?
            } else {
                json
            }
        } else {
            post_token(&base).await?
        };
        if json.get("access_token").is_some() {
            return persist_refreshed_token(json).map_err(AppError::Auth);
        }
        last_json = json;
        let msg = last_json.to_string().to_lowercase();
        let bad_client = msg.contains("invalid client") || msg.contains("invalid_client");
        if bad_client {
            let configured = configured_client_id();
            if !configured.trim().is_empty() && configured != client_id {
                log::warn!("refresh rejected for this client id — retrying with the one configured in settings");
                client_id = configured;
                continue;
            }
        }
        if !msg.contains("invalid_grant") && !bad_client {
            break;
        }
    }
    let summary: String = last_json.to_string().chars().take(300).collect();
    if is_dead_session(&summary) {
        SESSION_STALE.store(true, std::sync::atomic::Ordering::SeqCst);
        DEAD_SESSION_AT.store(now_secs(), std::sync::atomic::Ordering::SeqCst);
        aclog(&format!("twitch rejected the stored tokens — sign in again: {summary}"));
        return Err(AppError::Auth(DEAD_SESSION_MSG.into()));
    }
    aclog(&format!("refresh failed: {summary}"));
    Err(AppError::Auth(format!("refresh failed: {last_json}")))
}
fn is_dead_session(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("invalid_grant")
        || m.contains("invalid refresh token")
        || m.contains("invalid client")
}
const DEAD_SESSION_MSG: &str = "twitch rejected the stored tokens — sign in again to restore follows and chat";
const DEAD_SESSION_COOLDOWN_SECS: u64 = 60;
fn dead_session_recent() -> bool {
    let at = DEAD_SESSION_AT.load(std::sync::atomic::Ordering::SeqCst);
    at > 0 && now_secs().saturating_sub(at) < DEAD_SESSION_COOLDOWN_SECS
}
fn persist_refreshed_token(json: serde_json::Value) -> Result<SessionInfo, String> {
    let access = json["access_token"].as_str().unwrap_or_default().to_string();
    let new_refresh = json["refresh_token"].as_str().unwrap_or_default().to_string();
    let expires_in = json["expires_in"].as_u64().unwrap_or(3600);
    aclog(&format!("access token refreshed (valid {expires_in}s)"));
    if !new_refresh.is_empty() {
        if store_refresh_verified(&new_refresh) {
            *REFRESH_OVERRIDE.lock().unwrap() = None;
        } else {
            log::error!("keychain refused the rotated refresh token — keeping it in memory for this run");
            *REFRESH_OVERRIDE.lock().unwrap() = Some(new_refresh);
        }
    }
    settings::store_secret(KEY_ACCESS, &access).map_err(|e| e.to_string())?;
    LAST_REFRESH_SECS.store(now_secs(), std::sync::atomic::Ordering::SeqCst);
    reset_stale();
    let mut s = settings::load();
    s.token_expires_at = Some(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() + expires_in,
    );
    let info = SessionInfo {
        logged_in: true,
        user_id: s.token_user_id.clone(),
        user_login: s.token_user_login.clone(),
        avatar: s.token_avatar.clone(),
        expires_at: s.token_expires_at,
    };
    settings::save(&s).map_err(|e| e.to_string())?;
    Ok(info)
}
pub fn session_from_settings() -> SessionInfo {
    let s = settings::load();
    SessionInfo {
        logged_in: true,
        user_id: s.token_user_id.clone(),
        user_login: s.token_user_login.clone(),
        avatar: s.token_avatar.clone(),
        expires_at: s.token_expires_at,
    }
}
fn last_refresh_within(secs: u64) -> bool {
    let last = LAST_REFRESH_SECS.load(std::sync::atomic::Ordering::SeqCst);
    last > 0 && now_secs().saturating_sub(last) < secs
}
pub fn logout() -> AppResult<()> {
    *VALIDATE_CACHE.lock().unwrap() = None;
    *REFRESH_OVERRIDE.lock().unwrap() = None;
    reset_stale();
    settings::delete_secret(KEY_ACCESS)?;
    settings::delete_secret(KEY_REFRESH)?;
    let _ = settings::delete_secret(settings::KEY_SESSION_CLIENT_ID);
    let mut st = settings::load();
    st.token_user_id.clear();
    st.token_user_login.clear();
    st.token_expires_at = None;
    settings::save(&st)?;
    Ok(())
}
pub static REFRESH_LOCK: once_cell::sync::Lazy<Mutex<()>> = once_cell::sync::Lazy::new(|| Mutex::new(()));
static LAST_REFRESH_SECS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static REFRESH_OVERRIDE: once_cell::sync::Lazy<std::sync::Mutex<Option<String>>> =
    once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));
const REFRESH_THROTTLE_SECS: u64 = 30;
static SESSION_STALE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DEAD_SESSION_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn session_needs_reconnect() -> bool {
    SESSION_STALE.load(std::sync::atomic::Ordering::SeqCst)
}
fn reset_stale() {
    SESSION_STALE.store(false, std::sync::atomic::Ordering::SeqCst);
    DEAD_SESSION_AT.store(0, std::sync::atomic::Ordering::SeqCst);
}
fn aclog(msg: &str) {
    log::info!("auth: {msg}");
    let dir = settings::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("auth.log");
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    lines.push(format!("{} {}", now_secs(), msg));
    let start = lines.len().saturating_sub(200);
    let _ = std::fs::write(&path, lines[start..].join("\n") + "\n");
}
static VALIDATE_CACHE: once_cell::sync::Lazy<std::sync::Mutex<Option<(std::time::Instant, SessionInfo)>>> =
    once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn refresh_due() -> bool {
    let st = settings::load();
    if st.token_user_id.is_empty() {
        return false;
    }
    match st.token_expires_at {
        None => false,
        Some(exp) => now_secs() + 600 >= exp,
    }
}
pub async fn ensure_access() -> AppResult<String> {
    if refresh_due() {
        if let Err(e) = refresh_synchronized().await {
            let msg = e.to_string().to_lowercase();
            let st = settings::load();
            let still_valid = st.token_expires_at.map(|exp| now_secs() + 5 < exp).unwrap_or(false);
            if still_valid && !msg.contains("invalid_grant") {
                log::warn!("token refresh failed but current token is still valid — continuing with it: {e}");
                return access_token();
            }
            return Err(e);
        }
    }
    access_token()
}
pub async fn force_refresh() -> AppResult<String> {
    if last_refresh_within(REFRESH_THROTTLE_SECS) {
        return access_token();
    }
    {
        let _guard = REFRESH_LOCK.lock().await;
        if !last_refresh_within(REFRESH_THROTTLE_SECS) {
            refresh_access_inner().await?;
        }
    }
    access_token()
}
async fn refresh_synchronized() -> AppResult<String> {
    let _guard = REFRESH_LOCK.lock().await;
    if !refresh_due() {
        return access_token();
    }
    refresh_access_inner().await?;
    access_token()
}
pub async fn refresh_if_due() {
    if refresh_due() {
        let _ = refresh_synchronized().await;
    }
}
pub async fn validate_session() -> SessionInfo {
    {
        let guard = VALIDATE_CACHE.lock().unwrap();
        if let Some((at, info)) = guard.as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(60) {
                return info.clone();
            }
        }
    }
    let info = validate_session_probe().await;
    *VALIDATE_CACHE.lock().unwrap() = Some((std::time::Instant::now(), info.clone()));
    info
}
async fn validate_session_probe() -> SessionInfo {
    let anon = SessionInfo {
        logged_in: false,
        user_id: String::new(),
        user_login: String::new(),
        avatar: None,
        expires_at: None,
    };
    let has_login = matches!(settings::load_secret(KEY_ACCESS), Ok(Some(t)) if !t.is_empty());
    if !has_login {
        return anon;
    }
    if refresh_due() {
        let _ = refresh_synchronized().await;
    }
    let token = settings::load_secret(KEY_ACCESS).ok().flatten().unwrap_or_default();
    let join = tokio::task::spawn_blocking(move || -> Result<Result<(String, String, Option<String>), String>, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("runtime: {e}"))?;
        rt.block_on(async move {
            match crate::helix::helix_get(&token, "users", &[], false).await {
                Ok(v) => {
                    let u = &v["data"][0];
                    Ok(Ok((
                        u["id"].as_str().unwrap_or_default().to_string(),
                        u["login"].as_str().unwrap_or_default().to_string(),
                        u["profile_image_url"].as_str().map(|s| s.to_string()),
                    )))
                }
                Err(AppError::Auth(m)) if m.contains("401") => Ok(Err("401".into())),
                Err(e) => Err(e.to_string()),
            }
        })
    });
    let probe = match tokio::time::timeout(std::time::Duration::from_secs(8), join).await {
        Ok(res) => res.unwrap_or_else(|e| Err(format!("join: {e}"))),
        Err(_) => Err("probe timed out".to_string()),
    };
    match probe {
        Ok(Ok((id, login, avatar))) => {
            let mut s = settings::load();
            let mut dirty = false;
            if !id.is_empty() && (s.token_user_id != id || s.token_user_login != login) {
                s.token_user_id = id;
                s.token_user_login = login;
                dirty = true;
            }
            if s.token_avatar.as_deref() != avatar.as_deref() {
                s.token_avatar = avatar;
                dirty = true;
            }
            if dirty {
                aclog("restored the stored session identity from the account token");
                let _ = settings::save(&s);
            }
            SESSION_STALE.store(false, std::sync::atomic::Ordering::SeqCst);
            session_from_settings()
        }
        Ok(Err(_)) => {
            let can_refresh = matches!(settings::load_secret(KEY_REFRESH), Ok(Some(t)) if !t.is_empty());
            if can_refresh {
                match force_refresh().await {
                    Ok(_) => {
                        aclog("access token was stale at startup — refreshed instead of logging out");
                        session_from_settings()
                    }
                    Err(e) => {
                        let msg = e.to_string().to_lowercase();
                        if is_dead_session(&msg) {
                            aclog("twitch rejected the stored tokens — keeping the session and asking the user to sign in again");
                        } else {
                            aclog(&format!("startup probe got 401 and the refresh failed transiently — keeping session: {e}"));
                        }
                        SESSION_STALE.store(true, std::sync::atomic::Ordering::SeqCst);
                        session_from_settings()
                    }
                }
            } else {
                aclog("access token 401 with no refresh token stored — keeping the session, sign in again to renew");
                SESSION_STALE.store(true, std::sync::atomic::Ordering::SeqCst);
                session_from_settings()
            }
        }
        Err(_) => {
            aclog("startup session probe failed (offline?) — keeping the stored session");
            session_from_settings()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognises_the_dead_session_messages_twitch_sends() {
        assert!(is_dead_session(r#"{"message":"Invalid refresh token","status":400}"#));
        assert!(is_dead_session("invalid_grant"));
        assert!(is_dead_session("Invalid client credentials"));
    }
    #[test]
    fn leaves_transient_failures_alone() {
        assert!(!is_dead_session("token endpoint: connection reset by peer"));
        assert!(!is_dead_session("token endpoint unreachable"));
        assert!(!is_dead_session("refresh failed: {\"status\":429}"));
    }
}
