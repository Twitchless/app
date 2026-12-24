use serde_json::{json, Value};
use std::sync::{Arc, Mutex as StdMutex};
use tauri::{AppHandle, Emitter, Manager};
use crate::auth::{self, SessionInfo};
use crate::chat::ChatHandle;
use crate::error::{AppError, AppResult};
use crate::gql;
use crate::helix;
use crate::player::{
    list_qualities, mpv_info, resolve_clip, resolve_stream, resolve_vod, streamlink_info, MpvPlayer,
};
use crate::deps;
use crate::logging;
use crate::settings::{self, Settings};
use crate::seventv;
pub struct AppState {
    pub chat: StdMutex<Option<Arc<ChatHandle>>>,
    pub player: StdMutex<Option<Arc<MpvPlayer>>>,
    pub raids: StdMutex<Option<crate::eventsub::RaidWatcher>>,
    pub play_seq: std::sync::atomic::AtomicU64,
}
static STARTUP_ROUTE_READ: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
impl Default for AppState {
    fn default() -> Self {
        Self {
            chat: StdMutex::new(None),
            player: StdMutex::new(None),
            raids: StdMutex::new(None),
            play_seq: std::sync::atomic::AtomicU64::new(0),
        }
    }
}
fn client_id() -> String {
    auth::configured_client_id()
}
fn require_usable_client_id() -> AppResult<()> {
    if auth::client_id_usable_for_login() {
        Ok(())
    } else {
        Err(AppError::Auth(
            "no Twitch app configured: paste YOUR client ID from dev.twitch.tv/console in Settings → Twitch API first (the built-in ID cannot log in)".into(),
        ))
    }
}
#[tauri::command]
pub fn get_settings() -> Settings {
    settings::load()
}
#[tauri::command]
pub fn set_settings(new_settings: Settings) -> Settings {
    let merged = settings::merge(settings::load(), new_settings);
    let _ = settings::save(&merged);
    merged
}
const REDIRECT_PORT: u16 = 8777;
#[tauri::command]
pub async fn auth_login(app: AppHandle) -> AppResult<SessionInfo> {
    require_usable_client_id()?;
    let cid = client_id();
    let port = REDIRECT_PORT;
    let pkce = auth::new_pkce();
    let url = auth::authorize_url(&cid, port, &pkce);
    auth::open_browser(&url);
    let _ = app.emit("auth://browser-opened", json!({ "url": url }));
    let code = auth::wait_for_code(port).await?;
    let tokens = auth::exchange_code(&cid, port, &code, &pkce.verifier).await?;
    auth::store_tokens(&tokens).await
}
#[tauri::command]
pub fn auth_logout(app: AppHandle) -> AppResult<()> {
    if let Some(watcher) = app.state::<AppState>().raids.lock().unwrap().take() {
        watcher.watch(None);
    }
    auth::logout()
}
#[tauri::command]
pub async fn auth_device_start() -> AppResult<auth::DeviceLoginStart> {
    require_usable_client_id()?;
    let cid = client_id();
    auth::device_start(&cid).await
}
#[tauri::command]
pub async fn auth_device_poll() -> AppResult<SessionInfo> {
    let cid = client_id();
    let tokens = auth::device_poll(&cid).await?;
    auth::store_tokens(&tokens).await
}
#[tauri::command]
pub async fn auth_session() -> Value {
    let info = auth::validate_session().await;
    json!({
        "loggedIn": info.logged_in,
        "userId": info.user_id,
        "userLogin": info.user_login,
        "avatar": info.avatar,
        "expiresAt": info.expires_at,
        "needsReconnect": auth::session_needs_reconnect(),
    })
}
#[tauri::command]
pub async fn auth_refresh() -> AppResult<SessionInfo> {
    auth::refresh_access().await
}
#[tauri::command]
pub fn open_external(url: String) -> AppResult<()> {
    if !url.starts_with("https://") {
        return Err(AppError::Auth("only https URLs can be opened".into()));
    }
    auth::open_browser(&url);
    Ok(())
}
fn valid_stream_route(route: &str) -> bool {
    route.starts_with("/channel/")
        && route.len() <= 300
        && !route.chars().any(|c| c.is_control() || c.is_whitespace())
}
#[tauri::command]
pub fn startup_route() -> Option<String> {
    if STARTUP_ROUTE_READ.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--route" {
            let route = args.next()?;
            return valid_stream_route(&route).then_some(route);
        }
    }
    None
}
#[tauri::command]
pub fn open_new_instance(route: String) -> Result<(), String> {
    let route = route.trim();
    if !valid_stream_route(route) {
        return Err("invalid stream route".into());
    }
    let exe = std::env::current_exe().map_err(|e| format!("find app: {e}"))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--route").arg(route);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| format!("open new instance: {e}"))?;
    Ok(())
}
#[tauri::command]
pub fn auth_set_client_secret(secret: Option<String>) -> AppResult<()> {
    match secret {
        Some(s) if !s.trim().is_empty() => {
            settings::store_secret(settings::KEY_CLIENT_SECRET, s.trim())
        }
        _ => settings::delete_secret(settings::KEY_CLIENT_SECRET),
    }
}
#[tauri::command]
pub fn auth_has_client_secret() -> bool {
    settings::load_secret(settings::KEY_CLIENT_SECRET)
        .ok()
        .flatten()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}
#[tauri::command]
pub fn auth_set_web_token(token: Option<String>) -> AppResult<()> {
    let cleaned = token
        .as_deref()
        .map(str::trim)
        .map(|s| s.trim_matches('"'))
        .map(|s| s.strip_prefix("OAuth ").unwrap_or(s).trim())
        .filter(|s| !s.is_empty());
    match cleaned {
        Some(token) => settings::store_secret(settings::KEY_WEB_TOKEN, token),
        None => settings::delete_secret(settings::KEY_WEB_TOKEN),
    }
}
#[tauri::command]
pub fn auth_has_web_token() -> bool {
    settings::load_secret(settings::KEY_WEB_TOKEN)
        .ok()
        .flatten()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}
const CHANNEL_LOOKUP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(12);
const GQL_PHASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(9);
const GQL_PHASE_TIMEOUT_SIGNED_IN: std::time::Duration = std::time::Duration::from_millis(1500);
#[tauri::command]
pub async fn fetch_channel(login: String) -> AppResult<Value> {
    let started = std::time::Instant::now();
    if auth::has_stored_session() {
        let helix_login = login.clone();
        let helix_task = tauri::async_runtime::spawn(async move {
            helix::channel_fallback(&helix_login).await
        });
        let gql_result = tokio::time::timeout(GQL_PHASE_TIMEOUT_SIGNED_IN, gql::channel(&login)).await;
        if let Ok(Ok(channel)) = gql_result {
            helix_task.abort();
            log::info!("channel {login}: gql in {} ms", started.elapsed().as_millis());
            return Ok(channel);
        }
        match tokio::time::timeout(CHANNEL_LOOKUP_TIMEOUT, helix_task).await {
            Ok(Ok(Ok(channel))) => {
                log::info!("channel {login}: helix in {} ms", started.elapsed().as_millis());
                return Ok(channel);
            }
            Ok(Ok(Err(e))) => log::warn!("helix channel lookup failed ({e}) — retrying gql"),
            Ok(Err(e)) => return Err(AppError::Network(format!("channel lookup failed: {e}"))),
            Err(_) => {
                return Err(AppError::Network(
                    "channel lookup timed out — check the connection and try again".into(),
                ))
            }
        }
    }
    match tokio::time::timeout(GQL_PHASE_TIMEOUT, gql::channel(&login)).await {
        Ok(result) => {
            if result.is_ok() {
                log::info!("channel {login}: gql in {} ms", started.elapsed().as_millis());
            }
            result
        }
        Err(_) => Err(AppError::Network("gql: channel query timed out".into())),
    }
}
#[tauri::command]
pub async fn fetch_streams(limit: i64, cursor: Option<String>) -> AppResult<Value> {
    if super::auth::has_stored_session() {
        return helix::streams(limit, cursor.as_deref()).await;
    }
    gql::streams(limit, cursor.as_deref()).await
}
#[tauri::command]
pub async fn fetch_top_games(limit: i64, cursor: Option<String>) -> AppResult<Value> {
    if auth::has_stored_session() {
        match helix::top_games(limit, cursor.as_deref()).await {
            Ok(page) => return Ok(page),
            Err(e) if cursor.is_some() => return Err(e),
            Err(e) => log::warn!("helix top games failed ({e}) — falling back to gql"),
        }
        return gql::top_games(limit, None).await;
    }
    gql::top_games(limit, None).await
}
#[tauri::command]
pub async fn fetch_game_streams(game: String, limit: i64, cursor: Option<String>) -> AppResult<Value> {
    if super::auth::has_stored_session() {
        return helix::game_streams(&game, limit, cursor.as_deref()).await;
    }
    gql::game_streams(&game, limit, cursor.as_deref()).await
}
#[tauri::command]
pub async fn search_twitch(query: String) -> AppResult<Value> {
    if auth::has_stored_session() {
        let started = std::time::Instant::now();
        let lookup = tokio::time::timeout(
            std::time::Duration::from_secs(6),
            helix::search(&query, 20),
        )
        .await;
        match lookup {
            Ok(Ok(results)) => {
                log::info!(
                    "search {query}: helix in {} ms",
                    started.elapsed().as_millis()
                );
                return Ok(results);
            }
            Ok(Err(e)) => {
                log::warn!("helix search for {query} failed ({e}) — falling back to gql")
            }
            Err(_) => {
                log::warn!("helix search for {query} timed out — falling back to gql")
            }
        }
    }
    gql::search(&query).await
}
#[tauri::command]
pub async fn fetch_videos(
    login: String,
    limit: i64,
    cursor: Option<String>,
    channel_id: Option<String>,
) -> AppResult<Value> {
    if let Some(id) = channel_id.as_deref().filter(|id| !id.is_empty()) {
        if auth::has_stored_session() {
            match helix::videos(id, limit, cursor.as_deref()).await {
                Ok(videos) => return Ok(videos),
                Err(e) => log::warn!("helix videos for {login} failed ({e}) — falling back to gql"),
            }
        }
    }
    gql::videos(&login, limit, cursor.as_deref()).await
}
#[tauri::command]
pub async fn fetch_video(id: String) -> AppResult<Value> {
    gql::video(&id).await
}
#[tauri::command]
pub async fn fetch_clips(login: String, limit: i64, channel_id: Option<String>) -> AppResult<Value> {
    if let Some(id) = channel_id.as_deref().filter(|id| !id.is_empty()) {
        if auth::has_stored_session() {
            match helix::clips(id, limit, None).await {
                Ok(clips) => return Ok(clips),
                Err(e) => log::warn!("helix clips for {login} failed ({e}) — falling back to gql"),
            }
        }
    }
    gql::clips(&login, limit).await
}
#[tauri::command]
pub async fn fetch_clip(slug: String) -> AppResult<Value> {
    gql::clip(&slug).await
}
#[tauri::command]
pub async fn fetch_followed(_login: Option<String>, limit: i64, cursor: Option<String>) -> AppResult<Value> {
    helix::followed_helix(limit, cursor.as_deref()).await
}
#[tauri::command]
pub async fn fetch_viewer_emotes() -> AppResult<Value> {
    helix::viewer_emotes_helix().await
}
#[tauri::command]
pub async fn fetch_seventv_emotes(channel_id: String) -> AppResult<Value> {
    let (global, channel) = tokio::join!(
        seventv::global_emotes(),
        seventv::channel_emotes(&channel_id)
    );
    let mut emotes = channel?;
    let g = global?;
    emotes.extend(g);
    Ok(json!({ "emotes": emotes }))
}
#[tauri::command]
pub async fn fetch_bttv_ffz_emotes(channel_id: String) -> AppResult<Value> {
    let (bttv, ffz) = tokio::join!(
        crate::thirdparty::bttv_channel(&channel_id),
        crate::thirdparty::ffz_channel(&channel_id)
    );
    let mut emotes = bttv?;
    emotes.extend(ffz?);
    Ok(json!({ "emotes": emotes }))
}
#[tauri::command]
pub async fn fetch_users_by_ids(ids: Vec<String>) -> AppResult<Value> {
    gql::users_by_ids(&ids).await
}
#[tauri::command]
pub async fn fetch_self() -> AppResult<Value> {
    helix::self_helix().await
}
#[tauri::command]
pub async fn fetch_game_id(name: String) -> AppResult<Value> {
    gql::game_id(&name).await
}
#[tauri::command]
pub async fn fetch_user_card(login: String) -> AppResult<Value> {
    let last_error: AppError;
    let gql_result = tokio::time::timeout(std::time::Duration::from_secs(4), gql::user_card(&login)).await;
    match gql_result {
        Ok(Ok(card)) => return Ok(card),
        Ok(Err(e)) => {
            log::warn!("gql user card for {login} failed ({e}) — falling back to helix");
            last_error = e;
        }
        Err(_) => {
            log::warn!("gql user card for {login} timed out — falling back to helix");
            last_error = AppError::Network("gql: user card timed out".into());
        }
    }
    if auth::has_stored_session() {
        return helix::user_card(&login).await;
    }
    Err(last_error)
}
#[tauri::command]
pub async fn fetch_chat_badges(channel_id: String) -> AppResult<Vec<helix::HelixBadge>> {
    helix::chat_badges(&channel_id).await
}
#[tauri::command]
pub async fn fetch_chat_emotes(channel_id: String) -> AppResult<Vec<helix::HelixEmote>> {
    helix::chat_emotes(&channel_id).await
}
#[tauri::command]
pub async fn fetch_chat_count(login: String) -> AppResult<i64> {
    gql::chat_count(&login).await
}
#[tauri::command]
pub fn follow_channel(login: String) -> AppResult<()> {
    let mut st = settings::load();
    let login = login.to_lowercase();
    if !st.local_follows.iter().any(|l| l == &login) {
        st.local_follows.push(login);
        settings::save(&st)?;
    }
    Ok(())
}
#[tauri::command]
pub fn unfollow_channel(login: String) -> AppResult<()> {
    let mut st = settings::load();
    let login = login.to_lowercase();
    st.local_follows.retain(|l| l != &login);
    settings::save(&st)?;
    Ok(())
}
#[tauri::command]
pub fn check_following(login: String) -> bool {
    let login = login.to_lowercase();
    settings::load().local_follows.iter().any(|l| *l == login)
}
#[tauri::command]
pub async fn chat_connect(app: AppHandle) -> AppResult<Value> {
    if auth::has_stored_session() {
        if let Err(e) = auth::ensure_access().await {
            log::warn!("chat: could not refresh the login token: {e}");
        }
    }
    let (handle, mut rx) = crate::chat::connect().await?;
    let arc = Arc::new(handle);
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            if app2.emit("chat://event", &ev).is_err() {
                break;
            }
        }
    });
    *app.state::<AppState>().chat.lock().unwrap() = Some(arc.clone());
    let st = settings::load();
    Ok(json!({ "connected": true, "userLogin": st.token_user_login }))
}
#[tauri::command]
pub async fn raid_watch(app: AppHandle, broadcaster_id: Option<String>) -> AppResult<Value> {
    if broadcaster_id.is_none() {
        if let Some(watcher) = app.state::<AppState>().raids.lock().unwrap().take() {
            watcher.watch(None);
        }
        return Ok(json!({ "watching": null }));
    }
    let state = app.state::<AppState>();
    let mut guard = state.raids.lock().unwrap();
    let watcher = guard.get_or_insert_with(|| crate::eventsub::RaidWatcher::new(app.clone()));
    watcher.watch(broadcaster_id.clone());
    Ok(json!({ "watching": broadcaster_id }))
}
#[tauri::command]
pub async fn chat_disconnect(app: AppHandle) -> AppResult<()> {
    if let Some(chat) = app.state::<AppState>().chat.lock().unwrap().take() {
        let _ = chat;
    }
    Ok(())
}
#[tauri::command]
pub async fn chat_join(app: AppHandle, login: String) -> AppResult<()> {
    let chat = chat_handle(&app)?;
    chat.join(&login).await
}
#[tauri::command]
pub async fn chat_part(app: AppHandle, login: String) -> AppResult<()> {
    let chat = chat_handle(&app)?;
    chat.part(&login).await;
    Ok(())
}
#[tauri::command]
pub async fn chat_send(app: AppHandle, login: String, message: String) -> AppResult<()> {
    let chat = chat_handle(&app)?;
    chat.say(&login, &message).await
}
#[tauri::command]
pub async fn chat_whisper(app: AppHandle, login: String, message: String) -> AppResult<()> {
    let chat = chat_handle(&app)?;
    chat.whisper(&login, &message).await
}
fn chat_handle(app: &AppHandle) -> AppResult<Arc<ChatHandle>> {
    app.state::<AppState>()
        .chat
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| AppError::Chat("chat not connected".into()))
}
async fn mod_cmd(app: AppHandle, login: &str, cmd: &str) -> AppResult<()> {
    let chat = chat_handle(&app)?;
    chat.send_raw(&format!("PRIVMSG #{login} :{cmd}")).await
}
#[tauri::command]
pub async fn chat_delete_message(app: AppHandle, login: String, msg_id: String) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/delete {msg_id}")).await
}
#[tauri::command]
pub async fn chat_timeout_user(app: AppHandle, login: String, user: String, duration: u64, reason: Option<String>) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/timeout {user} {duration}{}", reason.map(|r| format!(" {r}")).unwrap_or_default())).await
}
#[tauri::command]
pub async fn chat_ban_user(app: AppHandle, login: String, user: String, reason: Option<String>) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/ban {user}{}", reason.map(|r| format!(" {r}")).unwrap_or_default())).await
}
#[tauri::command]
pub async fn chat_unban_user(app: AppHandle, login: String, user: String) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/unban {user}")).await
}
#[tauri::command]
pub async fn chat_clear_chat(app: AppHandle, login: String) -> AppResult<()> {
    mod_cmd(app, &login, "/clear").await
}
#[tauri::command]
pub async fn chat_mod_user(app: AppHandle, login: String, user: String) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/mod {user}")).await
}
#[tauri::command]
pub async fn chat_unmod_user(app: AppHandle, login: String, user: String) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/unmod {user}")).await
}
#[tauri::command]
pub async fn chat_vip_user(app: AppHandle, login: String, user: String) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/vip {user}")).await
}
#[tauri::command]
pub async fn chat_unvip_user(app: AppHandle, login: String, user: String) -> AppResult<()> {
    mod_cmd(app, &login, &format!("/unvip {user}")).await
}
#[tauri::command]
pub async fn player_init(app: AppHandle, window: tauri::WebviewWindow) -> AppResult<()> {
    let hwnd = window
        .hwnd()
        .map_err(|e| AppError::Player(format!("no native window: {e}")))?
        .0 as isize;
    let hw = settings::load().hw_accel;
    let app2 = app.clone();
    let result = std::sync::mpsc::channel();
    let app3 = app2.clone();
    app.run_on_main_thread(move || {
        let created = MpvPlayer::new(hwnd, hw, app3);
        let _ = result.0.send(created);
    })
    .map_err(|e| AppError::Player(e.to_string()))?;
    let player = result
        .1
        .recv()
        .map_err(|e| AppError::Player(e.to_string()))??;
    player.spawn_event_loop(app.clone());
    let st = settings::load();
    let vol = (st.volume * 100.0).round().to_string();
    let _ = player.set_property("volume", &vol);
    if st.muted {
        let _ = player.set_property("mute", "yes");
    }
    *app.state::<AppState>().player.lock().unwrap() = Some(Arc::new(player));
    Ok(())
}
#[tauri::command]
pub async fn player_play(app: AppHandle, channel: String, quality: Option<String>) -> AppResult<()> {
    let quality = quality.or_else(|| Some(settings::load().default_quality));
    let state0 = app.state::<AppState>();
    let my_seq = state0.play_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    drop(state0);
    let ch = channel.clone();
    let q = quality.clone();
    let resolve_started = std::time::Instant::now();
    let source = tauri::async_runtime::spawn_blocking(move || resolve_stream(&ch, q))
        .await
        .map_err(|e| AppError::Player(e.to_string()))??;
    log::info!(
        "player: resolved {channel} in {} ms",
        resolve_started.elapsed().as_millis()
    );
    let state = app.state::<AppState>();
    if state.play_seq.load(std::sync::atomic::Ordering::SeqCst) != my_seq {
        return Ok(());
    }
    let player = state
        .player
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| AppError::Player("player not initialized".into()))?;
    let fell_back = source.fell_back.clone();
    let (url, _, server) = source.into_parts();
    let effective_quality = fell_back.or(quality).unwrap_or_else(|| "best".to_string());
    player.show_surface();
    player.reassert_top();
    player.set_live_server(server);
    if let Err(e) = player.load(&url, true) {
        player.stop_live_server();
        return Err(e);
    }
    *player.current_channel.lock().unwrap() = Some(channel);
    *player.current_quality.lock().unwrap() = Some(effective_quality);
    let _ = player.set_property("pause", "no");
    Ok(())
}
#[tauri::command]
pub async fn player_play_vod(app: AppHandle, video_id: String, quality: Option<String>) -> AppResult<()> {
    let state0 = app.state::<AppState>();
    state0.play_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    drop(state0);
    let player0 = app
        .state::<AppState>()
        .player
        .lock()
        .unwrap()
        .clone();
    if let Some(p) = &player0 {
        let _ = p.command(&["stop"]);
        p.stop_live_server();
        *p.current_channel.lock().unwrap() = None;
        *p.current_quality.lock().unwrap() = None;
        p.clear_media();
    }
    let vid = video_id.clone();
    let q = quality.clone().or_else(|| Some(settings::load().default_quality));
    let (url, fell_back) = tauri::async_runtime::spawn_blocking(move || resolve_vod(&vid, q))
        .await
        .map_err(|e| AppError::Player(e.to_string()))??;
    let effective_quality = fell_back.map(|_| "best".to_string());
    let state = app.state::<AppState>();
    let player = state
        .player
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| AppError::Player("player not initialized".into()))?;
    player.show_surface();
    player.reassert_top();
    player.load(&url, false)?;
    *player.current_quality.lock().unwrap() = effective_quality;
    let _ = player.set_property("pause", "no");
    Ok(())
}
#[tauri::command]
pub async fn player_play_clip(app: AppHandle, slug: String) -> AppResult<()> {
    let state0 = app.state::<AppState>();
    state0.play_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    drop(state0);
    let player0 = app
        .state::<AppState>()
        .player
        .lock()
        .unwrap()
        .clone();
    if let Some(p) = &player0 {
        let _ = p.command(&["stop"]);
        p.stop_live_server();
        *p.current_channel.lock().unwrap() = None;
        *p.current_quality.lock().unwrap() = None;
        p.clear_media();
    }
    let slug2 = slug.clone();
    let (url, _) = tauri::async_runtime::spawn_blocking(move || resolve_clip(&slug2))
        .await
        .map_err(|e| AppError::Player(e.to_string()))??;
    let state = app.state::<AppState>();
    let player = state
        .player
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| AppError::Player("player not initialized".into()))?;
    player.show_surface();
    player.reassert_top();
    player.load(&url, false)?;
    *player.current_quality.lock().unwrap() = Some("best".to_string());
    let _ = player.set_property("pause", "no");
    Ok(())
}
#[tauri::command]
pub async fn player_stop(app: AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    state.play_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let player = state.player.lock().unwrap().clone();
    if let Some(p) = player {
        p.stop_live_server();
        p.command(&["stop"])?;
        p.hide_surface();
        p.clear_media();
        *p.current_channel.lock().unwrap() = None;
        *p.current_quality.lock().unwrap() = None;
    }
    Ok(())
}
#[tauri::command]
pub async fn player_toggle_pause(app: AppHandle) -> AppResult<bool> {
    let state = app.state::<AppState>();
    let player = state
        .player
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| AppError::Player("player not initialized".into()))?;
    let is_playing = player.playing.load(std::sync::atomic::Ordering::SeqCst);
    if is_playing {
        player.set_property("pause", "yes")?;
    } else {
        player.resume();
        let is_live = player.current_channel.lock().unwrap().is_some();
        if is_live {
            if let Some(dur) = player
                .get_property_string("duration")
                .and_then(|s| s.parse::<f64>().ok())
            {
                let target = (dur - 0.5).max(0.0);
                let _ = player.command(&["seek", &format!("{target}"), "absolute"]);
            }
        }
    }
    Ok(is_playing)
}
#[tauri::command]
pub async fn player_set_volume(app: AppHandle, volume: f64, persist: Option<bool>) -> AppResult<()> {
    let state = app.state::<AppState>();
    if let Some(p) = state.player.lock().unwrap().clone() {
        p.set_property("volume", &format!("{}", (volume * 100.0).round()))?;
        p.set_property("mute", if volume <= 0.0 { "yes" } else { "no" })?;
    }
    if persist.unwrap_or(true) {
        let mut st = settings::load();
        let v = volume.clamp(0.0, 1.0);
        if (st.volume - v).abs() > 1e-6 || st.muted != (v <= 0.0) {
            st.volume = v;
            st.muted = v <= 0.0;
            let _ = settings::save(&st);
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn player_seek(app: AppHandle, seconds: f64) -> AppResult<()> {
    let state = app.state::<AppState>();
    let player = state
        .player
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| AppError::Player("player not initialized".into()))?;
    player.command(&["seek", &format!("{seconds}"), "absolute"])?;
    Ok(())
}
#[tauri::command]
pub async fn player_get_qualities(channel: String) -> AppResult<Vec<String>> {
    let ch = channel;
    tauri::async_runtime::spawn_blocking(move || list_qualities(&ch))
        .await
        .map_err(|e| AppError::Player(e.to_string()))?
}
#[tauri::command]
pub async fn player_set_quality(app: AppHandle, channel: String, quality: String) -> AppResult<()> {
    let state0 = app.state::<AppState>();
    let my_seq = state0.play_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    drop(state0);
    let ch = channel.clone();
    let q = Some(quality.clone());
    let source = tauri::async_runtime::spawn_blocking(move || resolve_stream(&ch, q))
        .await
        .map_err(|e| AppError::Player(e.to_string()))??;
    let state = app.state::<AppState>();
    if state.play_seq.load(std::sync::atomic::Ordering::SeqCst) != my_seq {
        return Ok(());
    }
    if let Some(p) = state.player.lock().unwrap().clone() {
        let fell_back = source.fell_back.clone();
        let (url, _, server) = source.into_parts();
        let effective_quality = fell_back.unwrap_or(quality);
        p.show_surface();
        p.reassert_top();
        p.set_live_server(server);
        if let Err(e) = p.load(&url, true) {
            p.stop_live_server();
            return Err(e);
        }
        *p.current_quality.lock().unwrap() = Some(effective_quality);
        let _ = p.set_property("pause", "no");
    }
    Ok(())
}
#[tauri::command]
pub async fn player_set_bounds(
    app: AppHandle,
    window: tauri::WebviewWindow,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> AppResult<()> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let state = app.state::<AppState>();
    if let Some(p) = state.player.lock().unwrap().clone() {
        p.set_surface_bounds(
            (x * scale).round() as i32,
            (y * scale).round() as i32,
            (width * scale).round() as i32,
            (height * scale).round() as i32,
        );
        if p.has_media() {
            p.show_surface();
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn player_hide(app: AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    if let Some(p) = state.player.lock().unwrap().clone() {
        p.hide_surface();
    }
    Ok(())
}
#[tauri::command]
pub async fn player_show(app: AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    if let Some(p) = state.player.lock().unwrap().clone() {
        if p.has_media() {
            p.show_surface();
            p.reassert_top();
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn player_perf(app: AppHandle) -> AppResult<Value> {
    let state = app.state::<AppState>();
    let guard = state.player.lock().unwrap();
    let Some(p) = guard.as_ref() else {
        return Ok(json!({ "hasPerf": false }));
    };
    if !p.has_media() {
        return Ok(json!({ "hasPerf": false }));
    }
    let prop = |name: &str| p.get_property_string(name);
    let width = prop("width").and_then(|s| s.parse::<u32>().ok());
    let height = prop("height").and_then(|s| s.parse::<u32>().ok());
    let fps = prop("estimated-vf-fps").and_then(|s| s.parse::<f64>().ok());
    let source_fps = prop("container-fps").and_then(|s| s.parse::<f64>().ok());
    let display_fps = prop("display-fps").and_then(|s| s.parse::<f64>().ok());
    let codec_raw = prop("video-codec");
    let codec = codec_raw.as_ref().map(|c| {
        let l = c.to_ascii_lowercase();
        if l.contains("265") || l.contains("hevc") || l.contains("hvc1") {
            "H.265"
        } else if l.contains("264") || l.contains("avc") {
            "H.264"
        } else if l.contains("av1") {
            "AV1"
        } else {
            c.as_str()
        }
    });
    let delay_secs = prop("demuxer-cache-duration").and_then(|s| s.parse::<f64>().ok());
    let dropped = prop("frame-drop-count").and_then(|s| s.parse::<u64>().ok());
    let decoder_dropped = prop("decoder-frame-drop-count").and_then(|s| s.parse::<u64>().ok());
    let mistimed = prop("mistimed-frame-count").and_then(|s| s.parse::<u64>().ok());
    let bitrate_kbps = prop("video-bitrate")
        .and_then(|s| s.parse::<f64>().ok())
        .map(|bps| (bps / 1000.0).round());
    Ok(json!({
        "hasPerf": true,
        "width": width,
        "height": height,
        "fps": fps,
        "sourceFps": source_fps,
        "displayFps": display_fps,
        "codec": codec,
        "delaySecs": delay_secs,
        "droppedFrames": dropped,
        "decoderDroppedFrames": decoder_dropped,
        "mistimedFrames": mistimed,
        "videoBitrateKbps": bitrate_kbps,
    }))
}
#[tauri::command]
pub async fn runtime_versions(app: AppHandle) -> AppResult<Value> {
    let live = { app.state::<AppState>().player.lock().unwrap().clone() };
    let mpv = tauri::async_runtime::spawn_blocking(move || mpv_info(live.as_deref()))
        .await
        .map_err(|e| AppError::Player(e.to_string()))?;
    let streamlink = tauri::async_runtime::spawn_blocking(streamlink_info)
        .await
        .map_err(|e| AppError::Player(e.to_string()))?;
    Ok(json!({ "mpv": mpv, "streamlink": streamlink }))
}
#[tauri::command]
pub async fn dependency_specs() -> Value {
    deps::specs().await
}
#[tauri::command]
pub async fn install_dependency(app: AppHandle, which: String) -> AppResult<Value> {
    deps::install(&app, &which).await
}
#[tauri::command]
pub async fn check_dependency_updates(
    runtime: Option<deps::RuntimeVersions>,
    force: Option<bool>,
) -> AppResult<Value> {
    Ok(deps::check_updates(runtime.unwrap_or_default(), force.unwrap_or(false)).await)
}
#[tauri::command]
pub async fn install_dependency_update(app: AppHandle, which: String) -> AppResult<Value> {
    deps::install_latest(&app, &which).await
}
#[tauri::command]
pub fn log_frontend_error(message: String, detail: Option<String>) -> AppResult<()> {
    let count = logging::record_ui_error(&message, detail.as_deref());
    let repeats = if count > 1 { format!(" (x{count})") } else { String::new() };
    log::error!(
        "ui error{repeats}: {message}{}",
        detail.as_deref().map(|d| format!("\n{d}")).unwrap_or_default()
    );
    Ok(())
}
#[tauri::command]
pub fn ui_errors() -> Vec<logging::UiError> {
    logging::recent_ui_errors()
}
#[tauri::command]
pub async fn diagnostics(app: AppHandle) -> AppResult<String> {
    let session = auth::validate_session().await;
    let live = { app.state::<AppState>().player.lock().unwrap().clone() };
    let mpv = {
        let live2 = live.clone();
        tauri::async_runtime::spawn_blocking(move || crate::player::mpv_info(live2.as_deref()))
            .await
            .map_err(|e| AppError::Player(e.to_string()))?
    };
    let streamlink = tauri::async_runtime::spawn_blocking(crate::player::streamlink_info)
        .await
        .map_err(|e| AppError::Player(e.to_string()))?;
    let st = settings::load();
    let mut out = String::new();
    out.push_str(&format!("Twitchless {}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!(
        "Platform: {} {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push_str(&format!("Config: {}\n", settings::config_dir().to_string_lossy()));
    out.push_str(&format!("Log: {}\n", logging::log_path().to_string_lossy()));
    out.push_str(&format!(
        "Session: {} (needsReconnect={})\n",
        if session.logged_in {
            format!("logged in as {}", session.user_login)
        } else {
            "not logged in".to_string()
        },
        auth::session_needs_reconnect()
    ));
    out.push_str(&format!(
        "streamlink: {} [{}]\n",
        streamlink["version"].as_str().unwrap_or("unavailable"),
        streamlink["path"].as_str().unwrap_or("?")
    ));
    if let Some(err) = streamlink["error"].as_str() {
        out.push_str(&format!("streamlink error: {err}\n"));
    }
    out.push_str(&format!(
        "libmpv: {} [{}] ffmpeg {}\n",
        mpv["version"].as_str().unwrap_or("unavailable"),
        mpv["path"].as_str().unwrap_or("?"),
        mpv["ffmpeg"].as_str().unwrap_or("?")
    ));
    if let Some(err) = mpv["error"].as_str() {
        out.push_str(&format!("libmpv error: {err}\n"));
    }
    let player_line = match live.as_ref() {
        Some(p) => {
            let channel = p.current_channel.lock().unwrap().clone();
            let playing = p.playing.load(std::sync::atomic::Ordering::SeqCst);
            format!(
                "channel={} media={} playing={} quality={}",
                channel.unwrap_or_else(|| "none".into()),
                p.has_media(),
                playing,
                p.current_quality.lock().unwrap().clone().unwrap_or_else(|| "none".into())
            )
        }
        None => "not initialized".to_string(),
    };
    out.push_str(&format!("Player: {player_line}\n"));
    out.push_str(&format!(
        "Settings: quality={} hwaccel={} volume={} muted={} theme={} chat={}/{}/{}\n",
        st.default_quality,
        st.hw_accel,
        st.volume,
        st.muted,
        st.theme,
        st.chat_font_size,
        st.chat_timestamps,
        st.chat_compact
    ));
    out.push_str("\n--- ui errors (newest first) ---\n");
    let ui_errors = logging::recent_ui_errors();
    if ui_errors.is_empty() {
        out.push_str("(none this session)\n");
    }
    for err in ui_errors.iter().take(15) {
        let repeats = if err.count > 1 { format!(" ×{}", err.count) } else { String::new() };
        out.push_str(&format!("{} {}{}\n", err.at, err.message, repeats));
        if let Some(detail) = &err.detail {
            let clipped: String = detail.chars().take(300).collect();
            out.push_str(&format!("    {}\n", clipped.replace('\n', "\n    ")));
        }
    }
    out.push_str("\n--- app log (last 60) ---\n");
    out.push_str(&logging::tail_log(60));
    out.push_str("\n--- auth log (last 25) ---\n");
    out.push_str(&logging::tail(&settings::config_dir().join("auth.log"), 25));
    Ok(out)
}
#[tauri::command]
pub async fn player_state(app: AppHandle) -> AppResult<Value> {
    let state = app.state::<AppState>();
    let guard = state.player.lock().unwrap();
    match guard.as_ref() {
        Some(p) => {
            let pos = p.get_property_string("time-pos").and_then(|s| s.parse::<f64>().ok());
            let dur = p.get_property_string("duration").and_then(|s| s.parse::<f64>().ok());
            let channel = p.current_channel.lock().unwrap().clone();
            Ok(json!({
                "initialized": true,
                "channel": channel,
                "isVod": p.has_media.load(std::sync::atomic::Ordering::SeqCst) && channel.is_none(),
                "quality": p.current_quality.lock().unwrap().clone(),
                "playing": p.playing.load(std::sync::atomic::Ordering::SeqCst),
                "position": pos,
                "duration": dur,
            }))
        }
        None => Ok(json!({ "initialized": false })),
    }
}
