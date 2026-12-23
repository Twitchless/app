use tauri::Emitter;
use std::ffi::{c_char, c_double, c_int, c_uint, c_ulonglong, c_void, CString};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use serde_json::json;
use serde_json::Value;
use super::error::{AppError, AppResult};
const MPV_FORMAT_DOUBLE: c_uint = 5;
const MPV_FORMAT_FLAG: c_uint = 3;
const MPV_EVENT_SHUTDOWN: u32 = 1;
const MPV_EVENT_START_FILE: u32 = 6;
const MPV_EVENT_END_FILE: u32 = 7;
const MPV_EVENT_PLAYBACK_RESTART: u32 = 21;
const MPV_EVENT_PROPERTY_CHANGE: u32 = 22;
type FnCreate = unsafe extern "C" fn() -> *mut c_void;
type FnInitialize = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnTerminateDestroy = unsafe extern "C" fn(*mut c_void);
type FnSetOptionString = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type FnSetPropertyString = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type FnGetPropertyString = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char;
type FnCommand = unsafe extern "C" fn(*mut c_void, *mut *mut c_char) -> c_int;
type FnObserveProperty = unsafe extern "C" fn(*mut c_void, c_ulonglong, *const c_char, c_uint) -> c_int;
type FnRequestLogMessages = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
type FnWaitEvent = unsafe extern "C" fn(*mut c_void, c_double) -> *mut mpv_event;
type FnErrorString = unsafe extern "C" fn(c_int) -> *const c_char;
type FnFree = unsafe extern "C" fn(*mut c_char);
#[repr(C)]
pub(crate) struct mpv_event {
    event_id: c_int,
    error: c_int,
    reply_userdata: c_ulonglong,
    data: *mut c_void,
}
#[repr(C)]
pub(crate) struct mpv_event_property {
    name: *const c_char,
    format: c_uint,
    data: *mut c_void,
}
#[repr(C)]
struct mpv_event_end_file {
    reason: c_int,
    error: c_int,
    playlist_entry_id: c_ulonglong,
    playlist_insert_id: c_ulonglong,
    playlist_insert_num_entries: c_int,
}
const MPV_END_FILE_REASON_ERROR: c_int = 4;
pub struct MpvLib {
    _lib: libloading::Library,
    pub path: String,
    pub create: FnCreate,
    pub initialize: FnInitialize,
    pub terminate_destroy: FnTerminateDestroy,
    pub set_option_string: FnSetOptionString,
    pub set_property_string: FnSetPropertyString,
    pub get_property_string: FnGetPropertyString,
    pub command: FnCommand,
    pub observe_property: FnObserveProperty,
    pub request_log_messages: FnRequestLogMessages,
    pub wait_event: FnWaitEvent,
    pub error_string: FnErrorString,
    pub free: FnFree,
}
unsafe impl Send for MpvLib {}
unsafe impl Sync for MpvLib {}
impl MpvLib {
    pub fn load() -> AppResult<Self> {
        let names: &[&str] = if cfg!(windows) {
            &["libmpv-2.dll", "mpv-2.dll", "libmpv.dll"]
        } else if cfg!(target_os = "macos") {
            &["libmpv.2.dylib", "libmpv.dylib"]
        } else {
            &["libmpv.so.2", "libmpv.so"]
        };
        let mut tried: Vec<String> = Vec::new();
        let mut candidates: Vec<String> = Vec::new();
        if let Ok(p) = std::env::var("MPV_LIBRARY") {
            candidates.push(p);
        }
        if let Ok(d) = std::env::var("LOCALAPPDATA") {
            candidates.push(format!("{d}\\twitchless\\libmpv-2.dll"));
            candidates.push(format!("{d}\\freebuff\\libmpv-2.dll"));
        }
        for n in names {
            candidates.push(n.to_string());
        }
        for cand in &candidates {
            tried.push(cand.clone());
            unsafe {
                if let Ok(lib) = libloading::Library::new(cand) {
                    let create: FnCreate = *lib.get(b"mpv_create\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let initialize: FnInitialize = *lib.get(b"mpv_initialize\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let terminate_destroy: FnTerminateDestroy = *lib.get(b"mpv_terminate_destroy\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let set_option_string: FnSetOptionString = *lib.get(b"mpv_set_option_string\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let set_property_string: FnSetPropertyString = *lib.get(b"mpv_set_property_string\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let get_property_string: FnGetPropertyString = *lib.get(b"mpv_get_property_string\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let command: FnCommand = *lib.get(b"mpv_command\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let observe_property: FnObserveProperty = *lib.get(b"mpv_observe_property\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let request_log_messages: FnRequestLogMessages = *lib.get(b"mpv_request_log_messages\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let wait_event: FnWaitEvent = *lib.get(b"mpv_wait_event\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let error_string: FnErrorString = *lib.get(b"mpv_error_string\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    let free: FnFree = *lib.get(b"mpv_free\0").map_err(|e| AppError::Player(format!("{cand}: {e}")))?;
                    return Ok(Self {
                        _lib: lib,
                        path: cand.clone(),
                        create,
                        initialize,
                        terminate_destroy,
                        set_option_string,
                        set_property_string,
                        get_property_string,
                        command,
                        observe_property,
                        request_log_messages,
                        wait_event,
                        error_string,
                        free,
                    });
                }
            }
        }
        Err(AppError::Player(format!(
            "libmpv not found. Tried: {}. Install mpv (e.g. `winget install mpv.mpv` and add its dir to PATH, or set MPV_LIBRARY).",
            tried.join(", ")
        )))
    }
}
const URL_TTL: std::time::Duration = std::time::Duration::from_secs(120);
const URL_CACHE_MAX: usize = 32;
fn url_cache() -> &'static Mutex<HashMap<String, (std::time::Instant, (String, Option<String>))>> {
    static CACHE: std::sync::OnceLock<Mutex<HashMap<String, (std::time::Instant, (String, Option<String>))>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}
fn cached_or(key: String, resolve: impl Fn() -> AppResult<(String, Option<String>)>) -> AppResult<(String, Option<String>)> {
    if let Ok(map) = url_cache().lock() {
        if let Some((t, (url, fell_back))) = map.get(&key) {
            if t.elapsed() < URL_TTL {
                return Ok((url.clone(), fell_back.clone()));
            }
        }
    }
    let (url, fell_back) = resolve()?;
    if let Ok(mut map) = url_cache().lock() {
        if map.len() >= URL_CACHE_MAX {
            map.clear();
        }
        map.insert(key, (std::time::Instant::now(), (url.clone(), fell_back.clone())));
    }
    Ok((url, fell_back))
}
fn find_streamlink() -> String {
    if let Some(p) = std::env::var("STREAMLINK_PATH").ok().filter(|p| !p.is_empty()) {
        return p;
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let cand = dir.join("streamlink\\bin\\streamlink.exe");
                if cand.exists() {
                    return cand.to_string_lossy().into_owned();
                }
            }
        }
        for cand in [
            std::env::var("LOCALAPPDATA")
                .map(|d| format!("{d}\\Programs\\Streamlink\\bin\\streamlink.exe"))
                .unwrap_or_default(),
            std::env::var("ProgramFiles")
                .map(|d| format!("{d}\\Streamlink\\bin\\streamlink.exe"))
                .unwrap_or_default(),
            "streamlink.exe".to_string(),
        ] {
            if std::path::Path::new(&cand).exists() {
                return cand;
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            for v in ["Python313", "Python312", "Python311", "Python310"] {
                let cand = format!("{appdata}\\Python\\{v}\\Scripts\\streamlink.exe");
                if std::path::Path::new(&cand).exists() {
                    return cand;
                }
            }
            let cand = format!("{appdata}\\Python\\Scripts\\streamlink.exe");
            if std::path::Path::new(&cand).exists() {
                return cand;
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        for cand in ["/usr/bin/streamlink", "/usr/local/bin/streamlink", "streamlink"] {
            if std::path::Path::new(cand).exists() {
                return cand.to_string();
            }
        }
    }
    "streamlink".to_string()
}
pub fn streamlink_info() -> Value {
    let exe = find_streamlink();
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg("--version");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut info = json!({ "name": "streamlink", "path": exe, "version": Value::Null, "error": Value::Null });
    match cmd.output() {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let version = stdout
                .lines()
                .map(|l| l.trim())
                .find(|l| !l.is_empty())
                .unwrap_or("unknown");
            let version = version.strip_prefix("streamlink ").unwrap_or(version).to_string();
            info["version"] = json!(version);
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            info["error"] = json!(if stderr.is_empty() {
                format!("exited with code {}", out.status.code().unwrap_or(-1))
            } else {
                stderr
            });
        }
        Err(e) => info["error"] = json!(e.to_string()),
    }
    info
}
fn clean_mpv_version(v: Option<String>) -> Option<String> {
    v.map(|s| s.strip_prefix("mpv ").unwrap_or(&s).to_string())
}
unsafe fn read_prop(lib: &MpvLib, handle: *mut c_void, name: &str) -> Option<String> {
    let n = CString::new(name).ok()?;
    let ptr = (lib.get_property_string)(handle, n.as_ptr());
    if ptr.is_null() {
        return None;
    }
    let s = std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
    (lib.free)(ptr);
    Some(s)
}
pub fn mpv_info(live: Option<&MpvPlayer>) -> Value {
    if let Some(p) = live {
        if let Some(version) = p.get_property_string("mpv-version") {
            return json!({
                "name": "mpv",
                "path": p.lib.path,
                "version": clean_mpv_version(Some(version)),
                "ffmpeg": p.get_property_string("ffmpeg-version"),
                "error": Value::Null,
            });
        }
    }
    let lib = match MpvLib::load() {
        Ok(l) => Arc::new(l),
        Err(e) => {
            return json!({
                "name": "mpv",
                "path": Value::Null,
                "version": Value::Null,
                "ffmpeg": Value::Null,
                "error": e.to_string(),
            })
        }
    };
    unsafe {
        let handle = (lib.create)();
        if handle.is_null() {
            return json!({
                "name": "mpv",
                "path": lib.path,
                "version": Value::Null,
                "ffmpeg": Value::Null,
                "error": "mpv_create failed",
            });
        }
        let (version, ffmpeg) = if (lib.initialize)(handle) == 0 {
            (
                clean_mpv_version(read_prop(&lib, handle, "mpv-version")),
                read_prop(&lib, handle, "ffmpeg-version"),
            )
        } else {
            (None, None)
        };
        (lib.terminate_destroy)(handle);
        json!({
            "name": "mpv",
            "path": lib.path,
            "version": version,
            "ffmpeg": ffmpeg,
            "error": Value::Null,
        })
    }
}
fn parse_streamlink_out(out: std::process::Output) -> AppResult<String> {
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.is_empty() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let hint = if stdout.trim().is_empty() {
                String::new()
            } else {
                format!(" — output: {}", stdout.trim().chars().take(200).collect::<String>())
            };
            return Err(AppError::Player(format!(
                "streamlink failed (exit code {}, no error output){hint} — press Retry",
                out.status.code().unwrap_or(0)
            )));
        }
        return Err(AppError::Player(format!("streamlink: {stderr}")));
    }
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if url.is_empty() {
        return Err(AppError::Player("streamlink returned no playable URL (offline?)".into()));
    }
    Ok(url)
}
fn map_quality(q: Option<String>) -> String {
    match q.as_deref().map(|s| s.trim()) {
        None | Some("") | Some("source") => "best".into(),
        Some("160p") => "160p30".into(),
        Some("360p") => "360p30".into(),
        Some("480p") => "480p30".into(),
        Some("720p") => "720p60".into(),
        Some("936p") => "936p60".into(),
        Some("1080p") => "1080p60".into(),
        Some("1440p") | Some("1440p60") => "best".into(),
        Some("audio") => "audio_only".into(),
        Some(other) => other.into(),
    }
}
fn quality_candidates(q: &str) -> Vec<String> {
    let list: &[&str] = match q {
        "160p" | "160p30" => &["160p30", "160p"],
        "360p" | "360p30" => &["360p30", "360p"],
        "480p" | "480p30" => &["480p30", "480p"],
        "720p" | "720p30" => &["720p30", "720p"],
        "720p60" => &["720p60", "720p"],
        "936p" | "936p60" => &["936p60", "936p"],
        "1080p" | "1080p60" => &["1080p60", "1080p"],
        "best" => &["best"],
        _ => &[],
    };
    if list.is_empty() {
        vec![q.to_string()]
    } else {
        list.iter().map(|s| s.to_string()).collect()
    }
}
fn is_missing_quality(e: &AppError) -> bool {
    e.to_string().contains("could not be found")
}
fn run_streamlink(args: &[&str]) -> AppResult<String> {
    let exe = find_streamlink();
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd
        .output()
        .map_err(|e| AppError::Player(format!("spawn streamlink: {e}")))?;
    parse_streamlink_out(out)
}
fn run_streamlink_quality(url: &str, quality: &str, plugin_args: &[&str]) -> AppResult<(String, Option<String>)> {
    let mut missing = false;
    for cand in quality_candidates(quality) {
        let mut args: Vec<&str> = plugin_args.to_vec();
        args.push("--stream-url");
        args.push(url);
        args.push(&cand);
        match run_streamlink(&args) {
            Ok(u) => return Ok((u, None)),
            Err(e) if is_missing_quality(&e) => missing = true,
            Err(e) => return Err(e),
        }
    }
    if missing && quality != "best" {
        let mut args: Vec<&str> = plugin_args.to_vec();
        args.push("--stream-url");
        args.push(url);
        args.push("best");
        run_streamlink(&args).map(|u| (u, Some("best".into())))
    } else {
        Err(AppError::Player(format!(
            "streamlink: quality '{quality}' could not be found"
        )))
    }
}
fn with_retry<T>(f: impl Fn() -> AppResult<T>) -> AppResult<T> {
    match f() {
        Ok(u) => Ok(u),
        Err(first) => {
            std::thread::sleep(std::time::Duration::from_millis(800));
            f().map_err(|_| first)
        }
    }
}
fn with_retry_live<T>(f: impl Fn() -> AppResult<T>) -> AppResult<T> {
    match f() {
        Ok(u) => Ok(u),
        Err(first) if is_missing_quality(&first) => Err(first),
        Err(first) => {
            std::thread::sleep(std::time::Duration::from_millis(800));
            f().map_err(|_| first)
        }
    }
}
static ADS_UNTIL: AtomicU64 = AtomicU64::new(0);
fn unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
fn note_server_line(line: &str) {
    if let Some(rest) = line.split("Detected advertisement break of ").nth(1) {
        let secs = rest
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(90);
        ADS_UNTIL.store(unix_secs() + secs + 30, Ordering::Relaxed);
    } else if line.contains("Waiting for pre-roll ads to finish") {
        ADS_UNTIL.store(unix_secs() + 600, Ordering::Relaxed);
    }
}
pub struct LiveSource {
    pub url: String,
    pub fell_back: Option<String>,
    child: Option<Child>,
}
impl LiveSource {
    pub fn into_parts(mut self) -> (String, Option<String>, Option<Child>) {
        let url = std::mem::take(&mut self.url);
        let fell_back = self.fell_back.take();
        (url, fell_back, self.child.take())
    }
}
impl Drop for LiveSource {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            kill_child(&mut child);
        }
    }
}
fn kill_child(child: &mut Child) {
    if let Ok(Some(_)) = child.try_wait() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let pid = child.id().to_string();
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", pid.as_str(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}
fn spawn_external_server(channel_url: &str, quality: &str, token: Option<&str>) -> AppResult<LiveSource> {
    let exe = find_streamlink();
    let mut cmd = std::process::Command::new(&exe);
    cmd.args([
        "--no-config",
        "--loglevel",
        "info",
        "--player-external-http",
        "--player-external-http-interface",
        "127.0.0.1",
        "--player-external-http-port",
        "0",
        "--hls-live-edge",
        "1",
        "--twitch-low-latency",
        "--twitch-supported-codecs=h264,h265,av1",
    ]);
    if let Some(token) = token {
        cmd.arg(format!("--twitch-api-header=Authorization=OAuth {token}"));
    }
    cmd.arg(channel_url).arg(quality);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::Player(format!("spawn streamlink: {e}")))?;
    let Some(stdout) = child.stdout.take() else {
        kill_child(&mut child);
        return Err(AppError::Player("streamlink: no output pipe".into()));
    };
    let Some(stderr) = child.stderr.take() else {
        kill_child(&mut child);
        return Err(AppError::Player("streamlink: no error pipe".into()));
    };
    let (tx, rx) = mpsc::channel::<String>();
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let lines_out = lines.clone();
    let stdout_thread = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            note_server_line(&line);
            if let Ok(mut all) = lines_out.lock() {
                all.push(line.clone());
                if all.len() > 20 {
                    all.remove(0);
                }
            }
            let _ = tx.send(line);
        }
    });
    let lines_err = lines.clone();
    let stderr_thread = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            note_server_line(&line);
            if let Ok(mut all) = lines_err.lock() {
                all.push(line);
                if all.len() > 20 {
                    all.remove(0);
                }
            }
        }
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
    let mut server_url = None;
    while std::time::Instant::now() < deadline {
        match rx.recv_timeout(std::time::Duration::from_millis(500)) {
            Ok(line) => {
                if let Some(found) = line
                    .split_whitespace()
                    .find(|w| w.starts_with("http://127.0.0.1:") || w.starts_with("http://localhost:"))
                {
                    server_url = Some(found.to_string());
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let Some(url) = server_url else {
        kill_child(&mut child);
        let _ = stdout_thread.join();
        let _ = stderr_thread.join();
        let detail = lines
            .lock()
            .ok()
            .map(|all| all.join(" "))
            .unwrap_or_default();
        let detail = match token {
            Some(token) => detail.replace(token, "<token>"),
            None => detail,
        };
        return Err(AppError::Player(if detail.is_empty() {
            "streamlink: the live stream server did not start".into()
        } else {
            format!("streamlink: {detail}")
        }));
    };
    log::info!("player: live stream server at {url}");
    Ok(LiveSource {
        url,
        fell_back: None,
        child: Some(child),
    })
}
fn is_auth_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("unauthorized")
        || lower.contains("invalid token")
        || (lower.contains("authorization") && lower.contains("invalid"))
}
fn web_token() -> Option<String> {
    crate::settings::load_secret(crate::settings::KEY_WEB_TOKEN)
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
fn spawn_live_quality(url: &str, quality: &str, token: Option<&str>) -> AppResult<LiveSource> {
    let mut missing = false;
    for cand in quality_candidates(quality) {
        match with_retry_live(|| spawn_external_server(url, &cand, token)) {
            Ok(source) => return Ok(source),
            Err(e) if is_missing_quality(&e) => missing = true,
            Err(e) => return Err(e),
        }
    }
    if missing && quality != "best" {
        spawn_external_server(url, "best", token).map(|mut source| {
            source.fell_back = Some("best".into());
            source
        })
    } else {
        Err(AppError::Player(format!(
            "streamlink: quality '{quality}' could not be found"
        )))
    }
}
pub fn resolve_stream(channel: &str, quality: Option<String>) -> AppResult<LiveSource> {
    let q = map_quality(quality);
    let url = format!("twitch.tv/{channel}");
    ADS_UNTIL.store(0, Ordering::Relaxed);
    let token = web_token();
    match spawn_live_quality(&url, &q, token.as_deref()) {
        Ok(source) => Ok(source),
        Err(e) if token.is_some() && is_auth_error(&e.to_string()) => {
            log::warn!("player: the saved website token was rejected - playing anonymously");
            spawn_live_quality(&url, &q, None)
        }
        Err(e) => Err(e),
    }
}
pub fn resolve_vod(video_id: &str, quality: Option<String>) -> AppResult<(String, Option<String>)> {
    let q = map_quality(quality);
    let url = format!("twitch.tv/videos/{video_id}");
    let key = format!("vod:{video_id}@{q}");
    cached_or(key, || {
        let (u, fell_back) = with_retry(|| {
            run_streamlink_quality(
                &url,
                &q,
                &["--twitch-supported-codecs=h264,h265"],
            )
        })?;
        let (u, fell_back) = if q == "best" && u.contains("/chunked/") && ts_probe_is_hevc(&u) {
            if let Some(alt) = best_non_source_variant(&url) {
                let (u2, _) = run_streamlink_quality(
                    &url,
                    &alt,
                    &["--twitch-supported-codecs=h264,h265"],
                )?;
                (u2, Some(alt))
            } else {
                (u, fell_back)
            }
        } else {
            (u, fell_back)
        };
        verify_hls(&u, "VOD is still processing on Twitch's end. Try again in a few minutes.")?;
        Ok((u, fell_back))
    })
}
pub fn resolve_clip(slug: &str) -> AppResult<(String, Option<String>)> {
    let key = format!("clip:{slug}");
    cached_or(key, || {
        let url = format!("https://clips.twitch.tv/{slug}");
        with_retry(|| {
            run_streamlink_quality(&url, "best", &["--twitch-supported-codecs=h264,h265"])
        })
    })
}
fn ts_probe_is_hevc(variant_url: &str) -> bool {
    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
    else {
        return false;
    };
    let body = match client
        .get(variant_url)
        .header("User-Agent", "Mozilla/5.0")
        .send()
    {
        Ok(r) if r.status().is_success() => match r.text() {
            Ok(t) => t,
            Err(_) => return false,
        },
        _ => return false,
    };
    let seg = match body
        .lines()
        .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
    {
        Some(s) => s.trim().to_string(),
        None => return false,
    };
    let seg_url = if seg.starts_with("http://") || seg.starts_with("https://") {
        seg
    } else {
        let upto = variant_url.rfind('/').map(|i| i + 1).unwrap_or(0);
        format!("{}{}", &variant_url[..upto], seg)
    };
    let mut resp = match client
        .get(&seg_url)
        .header("User-Agent", "Mozilla/5.0")
        .header("Range", "bytes=0-524287")
        .send()
    {
        Ok(r) if r.status().is_success() => r,
        _ => return false,
    };
    let mut data = Vec::new();
    if resp.copy_to(&mut data).is_err() && data.is_empty() {
        return false;
    }
    let mut start = None;
    for o in 0..188usize {
        if data.len() < o + 376 {
            break;
        }
        if data[o] == 0x47 && data[o + 188] == 0x47 {
            start = Some(o);
            break;
        }
    }
    let Some(start) = start else { return false };
    let mut i = start;
    while i + 188 <= data.len() {
        let pkt = &data[i..i + 188];
        i += 188;
        if pkt[0] != 0x47 {
            continue;
        }
        let pusi = pkt[1] & 0x40 != 0;
        if !pusi {
            continue;
        }
        let af_len = if pkt[3] & 0x20 != 0 {
            let l = pkt[4] as usize;
            if 5 + l > 188 {
                continue;
            }
            l
        } else {
            0
        };
        let p = 4 + af_len;
        if p >= 188 {
            continue;
        }
        let pointer = pkt[p] as usize;
        let q = p + 1 + pointer;
        if q >= 188 || pkt[q] != 0x02 {
            continue;
        }
        let section_len = (((pkt[q + 1] & 0x0f) as usize) << 8) | pkt[q + 2] as usize;
        let end = (q + 3 + section_len).min(188);
        if q + 12 > end {
            continue;
        }
        let prog_info_len = (((pkt[q + 10] & 0x0f) as usize) << 8) | pkt[q + 11] as usize;
        let mut es = q + 12 + prog_info_len;
        let es_end = end.saturating_sub(4);
        while es + 5 <= es_end {
            let stream_type = pkt[es];
            if stream_type == 0x24 {
                return true;
            }
            let es_pid_len = (((pkt[es + 3] & 0x0f) as usize) << 8) | pkt[es + 4] as usize;
            es += 5 + es_pid_len;
        }
        return false;
    }
    false
}
fn best_non_source_variant(vod_url: &str) -> Option<String> {
    let exe = find_streamlink();
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(["--json", vod_url]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    let json: Value = serde_json::from_slice(&out.stdout).ok()?;
    let mut best: Option<(u32, u32, String)> = None;
    if let Some(map) = json["streams"].as_object() {
        for k in map.keys() {
            if matches!(k.as_str(), "best" | "worst" | "audio" | "audio_only" | "chunked") {
                continue;
            }
            let name = k.trim_end_matches(|c: char| !c.is_ascii_digit());
            let (h, fps) = match name.split_once('p') {
                Some((res, fps)) => (
                    res.parse::<u32>().unwrap_or(0),
                    fps.trim_end_matches("0").parse::<u32>().unwrap_or(30),
                ),
                None => continue,
            };
            if h == 0 {
                continue;
            }
            if best.as_ref().is_none_or(|(bh, bf, _)| (h, fps) > (*bh, *bf)) {
                best = Some((h, fps, k.clone()));
            }
        }
    }
    best.map(|(_, _, name)| name)
}
fn verify_hls(url: &str, unavail_msg: &str) -> AppResult<()> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::Player(e.to_string()))?;
    let resp = client
        .get(url)
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .map_err(|e| AppError::Player(format!("playlist fetch failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Player(unavail_msg.into()));
    }
    let text = resp.text().map_err(|e| AppError::Player(e.to_string()))?;
    let seg = text
        .lines()
        .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
        .ok_or_else(|| AppError::Player(unavail_msg.to_string()))?;
    let seg_url = if seg.starts_with("http://") || seg.starts_with("https://") {
        seg.to_string()
    } else {
        let upto = url.rfind('/').map(|i| i + 1).unwrap_or(0);
        format!("{}{}", &url[..upto], seg)
    };
    let head = client
        .head(&seg_url)
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .map_err(|e| AppError::Player(format!("segment probe failed: {e}")))?;
    if !head.status().is_success() {
        return Err(AppError::Player(unavail_msg.into()));
    }
    Ok(())
}
fn list_qualities_with(channel: &str, token: Option<&str>) -> AppResult<Vec<String>> {
    let exe = find_streamlink();
    let mut cmd = std::process::Command::new(&exe);
    cmd.args([
        "--no-config",
        "--twitch-supported-codecs=h264,h265,av1",
        "--json",
    ]);
    if let Some(token) = token {
        cmd.arg(format!("--twitch-api-header=Authorization=OAuth {token}"));
    }
    cmd.arg(format!("twitch.tv/{channel}"));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd
        .output()
        .map_err(|e| AppError::Player(format!("spawn streamlink: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let mut detail = format!("{stderr} {stdout}").trim().to_string();
        if let Some(token) = token {
            detail = detail.replace(token, "<token>");
        }
        return Err(AppError::Player(format!("streamlink: {detail}")));
    }
    let json: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| AppError::Player(format!("streamlink json: {e}")))?;
    let mut out = Vec::new();
    if let Some(quality_map) = json["streams"].as_object() {
        for k in quality_map.keys() {
            if k == "best" || k == "worst" || k == "audio_only" {
                continue;
            }
            out.push(k.to_string());
        }
    }
    Ok(out)
}
pub fn list_qualities(channel: &str) -> AppResult<Vec<String>> {
    let token = web_token();
    match list_qualities_with(channel, token.as_deref()) {
        Ok(qualities) => Ok(qualities),
        Err(e) if token.is_some() && is_auth_error(&e.to_string()) => {
            log::warn!("player: the saved website token was rejected - reading qualities anonymously");
            list_qualities_with(channel, None)
        }
        Err(e) => Err(e),
    }
}
#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, HMENU};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CS_HREDRAW, CS_VREDRAW, WINDOW_EX_STYLE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN,
    };
    use windows::core::w;
    use std::sync::{Arc, Mutex};
    #[derive(Clone)]
    pub struct SurfaceWin {
        pub hwnd: isize,
        app: tauri::AppHandle,
        last_bounds: Arc<Mutex<Option<(i32, i32, i32, i32)>>>,
    }
    impl SurfaceWin {
        pub fn new(parent: isize, app: tauri::AppHandle) -> Result<Self, String> {
            let hwnd = unsafe { create_child_window(parent)? };
            Ok(Self {
                hwnd: hwnd.0 as isize,
                app,
                last_bounds: Arc::new(Mutex::new(None)),
            })
        }
        pub fn set_bounds(&self, x: i32, y: i32, w: i32, h: i32) {
            let next = (x, y, w.max(1), h.max(1));
            match self.last_bounds.lock() {
                Ok(g) if *g == Some(next) => return,
                Ok(mut g) => *g = Some(next),
                Err(_) => return,
            }
            let hwnd = self.hwnd;
            let _ = self.app.run_on_main_thread(move || unsafe {
                use windows::Win32::UI::WindowsAndMessaging::MoveWindow;
                let _ = MoveWindow(HWND(hwnd as _), x, y, w.max(1), h.max(1), true);
            });
        }
        pub fn hide(&self) {
            let hwnd = self.hwnd;
            let _ = self.app.run_on_main_thread(move || unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                let _ = ShowWindow(HWND(hwnd as _), SW_HIDE);
            });
        }
        pub fn show(&self) {
            let hwnd = self.hwnd;
            let _ = self.app.run_on_main_thread(move || unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNA};
                let _ = ShowWindow(HWND(hwnd as _), SW_SHOWNA);
            });
        }
        pub fn reassert_top(&self) {
            let hwnd = self.hwnd;
            let _ = self.app.run_on_main_thread(move || unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
                let _ = SetWindowPos(HWND(hwnd as _), HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            });
        }
        pub fn destroy(&self) {
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
                let _ = DestroyWindow(HWND(self.hwnd as _));
            }
        }
    }
    unsafe fn create_child_window(parent: isize) -> Result<HWND, String> {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, RegisterClassW};
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("TwitchlessPlayerSurface");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("TwitchlessVideo"),
            WS_CHILD | WS_CLIPCHILDREN,
            0,
            0,
            800,
            450,
            HWND(parent as _),
            HMENU(std::ptr::null_mut()),
            HINSTANCE(hinstance.0),
            None,
        )
        .map_err(|e| format!("CreateWindowExW failed: {e}"))?;
        if hwnd.0.is_null() {
            return Err("CreateWindowExW failed".into());
        }
        Ok(hwnd)
    }
    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        w: WPARAM,
        l: LPARAM,
    ) -> LRESULT {
        use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
        const WM_PAINT: u32 = 0x000F;
        const WM_ERASEBKGND: u32 = 0x0014;
        const WM_NCHITTEST: u32 = 0x0084;
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_NCHITTEST => LRESULT(-1),
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
#[cfg(not(windows))]
mod win {
    use std::sync::{Arc, Mutex};
    #[derive(Clone)]
    pub struct SurfaceWin {
        pub hwnd: isize,
        #[allow(dead_code)]
        last_bounds: Arc<Mutex<Option<(i32, i32, i32, i32)>>>,
    }
    unsafe impl Send for SurfaceWin {}
    unsafe impl Sync for SurfaceWin {}
    impl SurfaceWin {
        pub fn new(_parent: isize) -> Result<Self, String> {
            Ok(Self {
                hwnd: 0,
                last_bounds: Arc::new(Mutex::new(None)),
            })
        }
        pub fn set_bounds(&self, _x: i32, _y: i32, _w: i32, _h: i32) {}
        pub fn hide(&self) {}
        pub fn show(&self) {}
        pub fn reassert_top(&self) {}
        pub fn destroy(&self) {}
    }
}
pub struct MpvPlayer {
    lib: Arc<MpvLib>,
    handle: *mut c_void,
    surface: Option<win::SurfaceWin>,
    pub playing: Arc<AtomicBool>,
    pub has_media: Arc<AtomicBool>,
    pub current_channel: Arc<Mutex<Option<String>>>,
    pub current_quality: Mutex<Option<String>>,
    live_server: Mutex<Option<Child>>,
}
unsafe impl Send for MpvPlayer {}
unsafe impl Sync for MpvPlayer {}
impl MpvPlayer {
    pub fn new(parent_hwnd: isize, hw_accel: bool, app: tauri::AppHandle) -> AppResult<Self> {
        let lib = Arc::new(MpvLib::load()?);
        let surface = win::SurfaceWin::new(parent_hwnd, app).map_err(AppError::Player)?;
        unsafe {
            let handle = (lib.create)();
            if handle.is_null() {
                return Err(AppError::Player("mpv_create failed".into()));
            }
            if surface.hwnd != 0 {
                let wid = CString::new(format!("{}", surface.hwnd)).unwrap();
                (lib.set_option_string)(handle, c"wid".as_ptr(), wid.as_ptr());
            } else {
                (lib.set_option_string)(handle, c"force-window".as_ptr(), c"yes".as_ptr());
            }
            (lib.set_option_string)(handle, c"keep-open".as_ptr(), c"always".as_ptr());
            (lib.set_option_string)(handle, c"idle".as_ptr(), c"yes".as_ptr());
            (lib.set_option_string)(handle, c"hwdec".as_ptr(), if hw_accel { c"auto-safe" } else { c"no" }.as_ptr());
            (lib.set_option_string)(handle, c"cache".as_ptr(), c"yes".as_ptr());
            (lib.set_option_string)(handle, c"demuxer-max-bytes".as_ptr(), c"16MiB".as_ptr());
            (lib.set_option_string)(handle, c"demuxer-max-back-bytes".as_ptr(), c"0".as_ptr());
            (lib.set_option_string)(handle, c"hls-live-edge".as_ptr(), c"1".as_ptr());
            (lib.set_option_string)(handle, c"cache-pause-wait".as_ptr(), c"2".as_ptr());
            (lib.set_option_string)(handle, c"demuxer-readahead-secs".as_ptr(), c"10".as_ptr());
            (lib.set_option_string)(handle, c"network-timeout".as_ptr(), c"300".as_ptr());
            (lib.set_option_string)(handle, c"audio-exclusive".as_ptr(), c"no".as_ptr());
            (lib.set_option_string)(handle, c"volume".as_ptr(), c"80".as_ptr());
            let rc = (lib.initialize)(handle);
            if rc != 0 {
                (lib.terminate_destroy)(handle);
                return Err(AppError::Player(format!("mpv_initialize failed: {rc}")));
            }
            (lib.request_log_messages)(handle, c"warn".as_ptr());
            (lib.observe_property)(handle, 1, c"pause".as_ptr(), MPV_FORMAT_FLAG);
            (lib.observe_property)(handle, 2, c"time-pos".as_ptr(), MPV_FORMAT_DOUBLE);
            (lib.observe_property)(handle, 3, c"duration".as_ptr(), MPV_FORMAT_DOUBLE);
            (lib.observe_property)(handle, 4, c"volume".as_ptr(), MPV_FORMAT_DOUBLE);
            (lib.observe_property)(handle, 5, c"eof-reached".as_ptr(), MPV_FORMAT_FLAG);
            Ok(Self {
                lib,
                handle,
                surface: Some(surface),
                playing: Arc::new(AtomicBool::new(false)),
                has_media: Arc::new(AtomicBool::new(false)),
                current_channel: Arc::new(Mutex::new(None)),
                current_quality: Mutex::new(None),
                live_server: Mutex::new(None),
            })
        }
    }
    pub fn load(&self, url: &str, live: bool) -> AppResult<()> {
        if live {
            self.set_property("demuxer-max-bytes", "16MiB")?;
            self.set_property("demuxer-max-back-bytes", "0")?;
        } else {
            self.set_property("demuxer-max-bytes", "64MiB")?;
            self.set_property("demuxer-max-back-bytes", "24MiB")?;
        }
        let url_c = CString::new(url).map_err(|e| AppError::Player(e.to_string()))?;
        let cmd = c"loadfile";
        let mode = if live { c"replace" } else { c"replace" };
        let mut argv: [*mut c_char; 4] = [
            cmd.as_ptr() as *mut c_char,
            url_c.as_ptr() as *mut c_char,
            mode.as_ptr() as *mut c_char,
            std::ptr::null_mut(),
        ];
        unsafe {
            let rc = (self.lib.command)(self.handle, argv.as_mut_ptr());
            if rc < 0 {
                return Err(AppError::Player(format!("loadfile failed: {rc}")));
            }
        }
        self.playing.store(true, Ordering::SeqCst);
        self.has_media.store(true, Ordering::SeqCst);
        Ok(())
    }
    pub fn command(&self, args: &[&str]) -> AppResult<()> {
        let cargs: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s).map_err(|e| AppError::Player(e.to_string())))
            .collect::<Result<_, _>>()?;
        let mut argv: Vec<*mut c_char> = cargs.iter().map(|s| s.as_ptr() as *mut c_char).collect();
        argv.push(std::ptr::null_mut());
        unsafe {
            let rc = (self.lib.command)(self.handle, argv.as_mut_ptr());
            if rc < 0 {
                return Err(AppError::Player(format!("mpv command failed: {rc}")));
            }
        }
        Ok(())
    }
    pub fn set_property(&self, name: &str, value: &str) -> AppResult<()> {
        let n = CString::new(name).map_err(|e| AppError::Player(e.to_string()))?;
        let v = CString::new(value).map_err(|e| AppError::Player(e.to_string()))?;
        unsafe {
            let rc = (self.lib.set_property_string)(self.handle, n.as_ptr(), v.as_ptr());
            if rc < 0 {
                return Err(AppError::Player(format!("set {name} failed: {rc}")));
            }
        }
        Ok(())
    }
    pub fn get_property_string(&self, name: &str) -> Option<String> {
        unsafe { read_prop(&self.lib, self.handle, name) }
    }
    pub fn set_surface_bounds(&self, x: i32, y: i32, w: i32, h: i32) {
        if let Some(s) = &self.surface {
            s.set_bounds(x, y, w, h);
        }
    }
    pub fn show_surface(&self) {
        if let Some(s) = &self.surface {
            s.show();
        }
    }
    pub fn reassert_top(&self) {
        if let Some(s) = &self.surface {
            s.reassert_top();
        }
    }
    pub fn hide_surface(&self) {
        if let Some(s) = &self.surface {
            s.hide();
        }
    }
    pub fn resume(&self) {
        self.playing.store(true, Ordering::SeqCst);
        let _ = self.set_property("pause", "no");
    }
    pub fn set_live_server(&self, server: Option<Child>) {
        self.stop_live_server();
        if let Ok(mut slot) = self.live_server.lock() {
            *slot = server;
        } else if let Some(mut child) = server {
            kill_child(&mut child);
        }
        ADS_UNTIL.store(unix_secs() + 120, Ordering::Relaxed);
    }
    pub fn stop_live_server(&self) {
        if let Ok(mut slot) = self.live_server.lock() {
            if let Some(mut child) = slot.take() {
                kill_child(&mut child);
            }
        }
        ADS_UNTIL.store(0, Ordering::Relaxed);
    }
    pub fn has_media(&self) -> bool {
        self.has_media.load(Ordering::SeqCst)
    }
    pub fn clear_media(&self) {
        self.has_media.store(false, Ordering::SeqCst);
    }
    pub fn spawn_event_loop(&self, app: tauri::AppHandle) {
        let thread_handle = SendPtr(self.handle);
        let lib = self.lib.clone();
        let playing = self.playing.clone();
        let has_media = self.has_media.clone();
        let surface = self.surface.clone();
        let current_channel = self.current_channel.clone();
        std::thread::spawn(move || {
            mpv_event_thread(lib, thread_handle, playing, has_media, surface, current_channel, app);
        });
    }
    pub fn shutdown(&self) {
        self.stop_live_server();
        if let Some(s) = &self.surface {
            s.destroy();
        }
        unsafe {
            (self.lib.terminate_destroy)(self.handle);
        }
    }
}
struct SendPtr(*mut c_void);
unsafe impl Send for SendPtr {}
fn set_prop_raw(lib: &MpvLib, handle: *mut c_void, name: &str, value: &str) {
    if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
        unsafe {
            (lib.set_property_string)(handle, n.as_ptr(), v.as_ptr());
        }
    }
}
fn unpause_after(lib: Arc<MpvLib>, handle: *mut c_void, ms: u64) {
    let addr = handle as usize;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        set_prop_raw(&lib, addr as *mut c_void, "pause", "no");
    });
}
fn mpv_event_thread(
    lib: Arc<MpvLib>,
    handle: SendPtr,
    playing: Arc<AtomicBool>,
    has_media: Arc<AtomicBool>,
    surface: Option<win::SurfaceWin>,
    current_channel: Arc<Mutex<Option<String>>>,
    app: tauri::AppHandle,
) {
    let handle = handle.0;
    let mut last_pos_emit: f64 = f64::NAN;
    #[allow(unused_assignments)]
    let mut chase_pos: f64 = f64::NAN;
    let mut chase_dur: f64 = f64::NAN;
    let mut last_chase = std::time::Instant::now();
    let mut reeling = false;
    let mut last_progress = std::time::Instant::now();
    let mut stall_recoveries = 0u32;
    let mut stall_gave_up = false;
    let mut nudge_pending = true;
    unsafe {
        loop {
                let in_ad = ADS_UNTIL.load(Ordering::Relaxed) > unix_secs();
                if in_ad {
                    last_progress = std::time::Instant::now();
                }
                if !in_ad
                    && has_media.load(Ordering::SeqCst)
                    && playing.load(Ordering::SeqCst)
                    && last_progress.elapsed() >= std::time::Duration::from_secs(10)
                {
                    last_progress = std::time::Instant::now();
                    if stall_recoveries >= 4 {
                        if !stall_gave_up {
                            stall_gave_up = true;
                            let _ = app.emit(
                                "player://error",
                                json!({ "message": "stream stuck buffering — press Retry to re-resolve" }),
                            );
                        }
                    } else {
                        stall_recoveries += 1;
                        set_prop_raw(&lib, handle, "pause", "yes");
                        unpause_after(lib.clone(), handle, 1500);
                    }
                }
                let ev = (lib.wait_event)(handle, 0.5);
                if ev.is_null() {
                    continue;
                }
                let id = (*ev).event_id as u32;
                match id {
                    MPV_EVENT_START_FILE => {
                        last_progress = std::time::Instant::now();
                        nudge_pending = true;
                        if reeling {
                            reeling = false;
                            set_prop_raw(&lib, handle, "speed", "1.0");
                        }
                    }
                    MPV_EVENT_SHUTDOWN => {
                        if let Some(s) = &surface {
                            s.hide();
                        }
                        break;
                    }
                    MPV_EVENT_PROPERTY_CHANGE => {
                        let prop = (*ev).data as *mut mpv_event_property;
                        if !prop.is_null() && !(*prop).data.is_null() {
                            let _name = std::ffi::CStr::from_ptr((*prop).name)
                                .to_string_lossy()
                                .into_owned();
                            let reply = (*ev).reply_userdata;
                            match (reply, (*prop).format) {
                                (1, MPV_FORMAT_FLAG) => {
                                    let v = *((*prop).data as *mut c_int) != 0;
                                    playing.store(!v, Ordering::SeqCst);
                                    let _ = app.emit("player://state", json!({ "paused": v }));
                                }
                                (2, MPV_FORMAT_DOUBLE) => {
                                    let v = *((*prop).data as *mut f64);
                                    chase_pos = v;
                                    last_progress = std::time::Instant::now();
                                    if v > 0.0 && ADS_UNTIL.load(Ordering::Relaxed) != 0 {
                                        ADS_UNTIL.store(0, Ordering::Relaxed);
                                    }
                                    if !chase_dur.is_nan() && chase_dur > 4.0 && playing.load(Ordering::SeqCst) && current_channel.lock().unwrap().is_some() {
                                        let drift = chase_dur - chase_pos;
                                        if drift > 12.0 && last_chase.elapsed() >= std::time::Duration::from_secs(30) {
                                            let target = (chase_dur - 0.5).max(0.0);
                                            let target_c = CString::new(format!("{target}")).unwrap();
                                            let mut argv = [
                                                c"seek".as_ptr() as *mut c_char,
                                                target_c.as_ptr() as *mut c_char,
                                                c"absolute".as_ptr() as *mut c_char,
                                                std::ptr::null_mut(),
                                            ];
                                            (lib.command)(handle, argv.as_mut_ptr());
                                            last_chase = std::time::Instant::now();
                                            set_prop_raw(&lib, handle, "speed", "1.0");
                                        } else if drift > 3.0 && drift <= 12.0 {
                                            if !reeling {
                                                reeling = true;
                                                set_prop_raw(&lib, handle, "speed", "1.02");
                                            }
                                        } else if reeling {
                                            reeling = false;
                                            set_prop_raw(&lib, handle, "speed", "1.0");
                                        }
                                    }
                                    if last_pos_emit.is_nan() || (v - last_pos_emit).abs() >= 0.25 {
                                        last_pos_emit = v;
                                        let _ = app.emit("player://time", json!({ "position": v }));
                                    }
                                }
                                (3, MPV_FORMAT_DOUBLE) => {
                                    let v = *((*prop).data as *mut f64);
                                    chase_dur = v;
                                    let _ = app.emit("player://time", json!({ "duration": v }));
                                }
                                (4, MPV_FORMAT_DOUBLE) => {
                                    let v = *((*prop).data as *mut f64);
                                    let _ = app.emit("player://volume", json!({ "volume": v / 100.0 }));
                                }
                                (5, MPV_FORMAT_FLAG) => {
                                    let v = *((*prop).data as *mut c_int) != 0;
                                    if v {
                                        let _ = app.emit("player://state", json!({ "ended": true }));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    MPV_EVENT_PLAYBACK_RESTART => {
                        last_progress = std::time::Instant::now();
                        stall_recoveries = 0;
                        stall_gave_up = false;
                        if nudge_pending {
                            nudge_pending = false;
                            set_prop_raw(&lib, handle, "pause", "yes");
                            unpause_after(lib.clone(), handle, 700);
                            let lib2 = lib.clone();
                            let app2 = app.clone();
                            let handle_addr = handle as usize;
                            std::thread::spawn(move || {
                                std::thread::sleep(std::time::Duration::from_millis(4500));
                                let get_str = |name: &str| -> Option<String> {
                                    let n = CString::new(name).ok()?;
                                    let p = (lib2.get_property_string)(handle_addr as *mut c_void, n.as_ptr());
                                    if p.is_null() {
                                        None
                                    } else {
                                        let s = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
                                        (lib2.free)(p);
                                        Some(s)
                                    }
                                };
                                let has_video = get_str("video-params/w").is_some();
                                let has_position = get_str("time-pos").is_some();
                                if !has_video && has_position {
                                    let _ = app2.emit(
                                        "player://error",
                                        json!({ "message": "Video failed to render (audio only). Press Retry — or pick a different quality." }),
                                    );
                                }
                            });
                        }
                        let _ = app.emit("player://state", json!({ "buffering": false }));
                    }
                    MPV_EVENT_END_FILE => {
                        if reeling {
                            reeling = false;
                            set_prop_raw(&lib, handle, "speed", "1.0");
                        }
                        let (reason, error) = if (*ev).data.is_null() {
                            (0, 0)
                        } else {
                            let ef = (*ev).data as *mut mpv_event_end_file;
                            ((*ef).reason, (*ef).error)
                        };
                        last_progress = std::time::Instant::now();
                        has_media.store(false, Ordering::SeqCst);
                        if let Some(s) = &surface {
                            s.hide();
                        }
                        *current_channel.lock().unwrap() = None;
                        if reason == MPV_END_FILE_REASON_ERROR {
                            if let Ok(mut map) = url_cache().lock() {
                                map.clear();
                            }
                            let msg = if error < 0 {
                                let p = (lib.error_string)(error);
                                if p.is_null() {
                                    String::new()
                                } else {
                                    std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
                                }
                            } else {
                                String::new()
                            };
                            let _ = app.emit(
                                "player://error",
                                json!({ "message": format!("stream failed: {msg} — press Retry") }),
                            );
                        }
                        let _ = app.emit("player://state", json!({ "ended": true }));
                    }
                    _ => {}
                }
            }
    }
}
