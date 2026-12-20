use futures_util::StreamExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{Emitter, Manager};
use super::error::{AppError, AppResult};
const SL_VERSION: &str = "8.6.3-1";
const SL_URL: &str =
    "https://github.com/streamlink/windows-builds/releases/download/8.6.3-1/streamlink-8.6.3-1-py315-x86_64.zip";
const SL_SHA: &str = "3b1f1470d4b135080a8107ca2917379ca3ff5acadbcdc215568b79eea1450497";
const MPV_FALLBACK_VERSION: &str = "2026-12-07";
const MPV_FALLBACK_SIZE_MB: u64 = 32;
const SL_REPO: &str = "streamlink/windows-builds";
const MPV_REPO: &str = "zhongfly/mpv-winbuild";
const SL_VERSION_FILE: &str = ".tl-version";
const MPV_VERSION_FILE: &str = ".tl-mpv-version";
const SL_PENDING_FILE: &str = ".tl-streamlink-pending";
const MPV_PENDING_FILE: &str = ".tl-mpv-pending";
pub fn install_dir() -> AppResult<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .ok_or_else(|| AppError::Settings("cannot locate the install directory".into()))
}
pub fn bundled_streamlink() -> Option<PathBuf> {
    let p = install_dir().ok()?.join("streamlink").join("bin").join("streamlink.exe");
    p.exists().then_some(p)
}
pub fn bundled_mpv() -> Option<PathBuf> {
    let p = install_dir().ok()?.join("libmpv-2.dll");
    p.exists().then_some(p)
}
fn is_managed(which: &str) -> bool {
    match which {
        "streamlink" => bundled_streamlink().is_some(),
        "mpv" => bundled_mpv().is_some(),
        _ => false,
    }
}
fn read_trim(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
fn write_marker(path: &Path, value: &str) {
    let _ = std::fs::write(path, value);
}
fn marker_path(name: &str) -> Option<PathBuf> {
    Some(install_dir().ok()?.join(name))
}
fn streamlink_version_file() -> Option<PathBuf> {
    Some(install_dir().ok()?.join("streamlink").join(SL_VERSION_FILE))
}
fn installed_version(which: &str) -> Option<String> {
    match which {
        "streamlink" => {
            bundled_streamlink()?;
            streamlink_version_file().and_then(|p| read_trim(&p)).or_else(|| Some(SL_VERSION.to_string()))
        }
        "mpv" => {
            bundled_mpv()?;
            marker_path(MPV_VERSION_FILE)
                .and_then(|p| read_trim(&p))
                .or_else(|| Some(MPV_FALLBACK_VERSION.to_string()))
        }
        _ => None,
    }
}
fn staged_payload(which: &str) -> Option<PathBuf> {
    let dir = install_dir().ok()?;
    match which {
        "streamlink" => {
            let p = dir.join("streamlink.new");
            p.join("bin").join("streamlink.exe").exists().then_some(p)
        }
        "mpv" => {
            let p = dir.join("libmpv-2.dll.new");
            p.exists().then_some(p)
        }
        _ => None,
    }
}
fn staged_version(which: &str) -> Option<String> {
    if staged_payload(which).is_none() {
        return None;
    }
    let name = if which == "streamlink" { SL_PENDING_FILE } else { MPV_PENDING_FILE };
    marker_path(name).and_then(|p| read_trim(&p))
}
pub async fn specs() -> Value {
    json!({
        "streamlink": dep_spec("streamlink", SL_VERSION, 80).await,
        "mpv": dep_spec("mpv", MPV_FALLBACK_VERSION, MPV_FALLBACK_SIZE_MB).await,
    })
}
async fn dep_spec(which: &str, fallback_version: &str, fallback_size_mb: u64) -> Value {
    let lookup = tokio::time::timeout(Duration::from_secs(8), latest_release(which, false)).await;
    let (version, size_mb) = match lookup {
        Ok(Ok(release)) => (release.version, release.size_mb),
        Ok(Err(e)) => {
            log::warn!("deps: could not read the latest {which} release: {e}");
            (fallback_version.to_string(), fallback_size_mb)
        }
        Err(_) => {
            log::warn!("deps: the latest {which} release lookup timed out");
            (fallback_version.to_string(), fallback_size_mb)
        }
    };
    let bundled = match which {
        "streamlink" => bundled_streamlink(),
        _ => bundled_mpv(),
    }
    .map(|p| p.to_string_lossy().into_owned());
    json!({ "version": version, "bundled": bundled, "sizeMb": size_mb })
}
fn emit(app: &tauri::AppHandle, which: &str, step: &str, pct: f64) {
    let _ = app.emit(
        "deps://progress",
        json!({ "which": which, "step": step, "pct": (pct * 100.0).round() / 100.0 }),
    );
}
fn http() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(900))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))
}
async fn download(app: &tauri::AppHandle, which: &str, url: &str, sha: Option<&str>) -> AppResult<PathBuf> {
    let tmp = std::env::temp_dir().join(format!("twitchless-{which}-{}", std::process::id()));
    let client = http()?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("download failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "download failed: HTTP {} from {}",
            resp.status(),
            url
        )));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    let mut got: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| AppError::Network(format!("download interrupted: {e}")))?;
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
        got += chunk.len() as u64;
        let pct = if total > 0 { (got as f64 / total as f64) * 0.8 } else { 0.0 };
        emit(app, which, "download", pct);
    }
    tokio::io::AsyncWriteExt::flush(&mut file)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    drop(file);
    if let Some(sha) = sha {
        emit(app, which, "verify", 0.85);
        let bytes = tokio::fs::read(&tmp)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual = format!("{:x}", hasher.finalize());
        if actual != sha.to_ascii_lowercase() {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(AppError::Network(format!(
                "the downloaded file did not match its expected checksum (got {actual})"
            )));
        }
    } else {
        log::warn!("deps: {which} was downloaded without a published checksum");
    }
    Ok(tmp)
}
fn extract_zip(archive: &Path, dest: &Path) -> AppResult<()> {
    let file = std::fs::File::open(archive).map_err(|e| AppError::Io(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| AppError::Io(format!("bad zip archive: {e}")))?;
    std::fs::create_dir_all(dest).map_err(|e| AppError::Io(e.to_string()))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| AppError::Io(e.to_string()))?;
        let name = entry.name().to_string();
        let rel: PathBuf = match name.split_once('/') {
            Some((_, rest)) => PathBuf::from(rest),
            None => continue,
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out = dest.join(&rel);
        if name.ends_with('/') {
            std::fs::create_dir_all(&out).map_err(|e| AppError::Io(e.to_string()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
        }
        let mut sink = std::fs::File::create(&out).map_err(|e| AppError::Io(e.to_string()))?;
        std::io::copy(&mut entry, &mut sink).map_err(|e| AppError::Io(e.to_string()))?;
    }
    Ok(())
}
fn extract_mpv(app: &tauri::AppHandle, archive: &Path, dest: &Path) -> AppResult<()> {
    let sevenzip = app
        .path()
        .resolve("windows/7zr.exe", tauri::path::BaseDirectory::Resource)
        .ok()
        .filter(|p| p.exists())
        .or_else(|| {
            let mut dir = install_dir().ok()?;
            for _ in 0..4 {
                let cand = dir.join("windows").join("7zr.exe");
                if cand.exists() {
                    return Some(cand);
                }
                let cand2 = dir.join("7zr.exe");
                if cand2.exists() {
                    return Some(cand2);
                }
                if !dir.pop() {
                    break;
                }
            }
            None
        })
        .ok_or_else(|| {
            AppError::Io("7zr.exe is missing from the installation, so the video engine cannot be unpacked".into())
        })?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    let mut cmd = std::process::Command::new(sevenzip);
    cmd.arg("e")
        .arg("-y")
        .arg(archive)
        .arg("libmpv-2.dll")
        .arg(format!("-o{}", dest.to_string_lossy()));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| AppError::Io(e.to_string()))?;
    if !out.status.success() {
        return Err(AppError::Io(format!(
            "7zr failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}
#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub sha: Option<String>,
    pub size_mb: u64,
    pub release_url: String,
}
fn repo_for(which: &str) -> AppResult<&'static str> {
    match which {
        "streamlink" => Ok(SL_REPO),
        "mpv" => Ok(MPV_REPO),
        other => Err(AppError::Settings(format!("unknown dependency: {other}"))),
    }
}
fn asset_matches(which: &str, name: &str) -> bool {
    match which {
        "streamlink" => name.starts_with("streamlink-") && name.ends_with("x86_64.zip"),
        "mpv" => name
            .strip_prefix("mpv-dev-x86_64-")
            .map(|rest| rest.ends_with(".7z") && rest.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
            .unwrap_or(false),
        _ => false,
    }
}
fn version_groups(version: &str) -> Vec<String> {
    version
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect()
}
fn looks_like_date(groups: &[String]) -> bool {
    groups.len() >= 3
        && groups[0].len() == 4
        && groups[1].len() == 2
        && groups[2].len() == 2
        && groups[..3].iter().all(|g| g.chars().all(|c| c.is_ascii_digit()))
}
fn build_revision(version: &str) -> Option<(&str, u64)> {
    let (base, rev) = version.rsplit_once('-')?;
    let rev = rev.parse::<u64>().ok()?;
    let dotted = base.split('.').count() >= 2 && base.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    dotted.then_some((base, rev))
}
fn upstream_parts(version: &str) -> (&str, Option<u64>) {
    match build_revision(version) {
        Some((base, rev)) => (base, Some(rev)),
        None => (version, None),
    }
}
fn release_label(version: &str) -> String {
    match build_revision(version) {
        Some((base, rev)) => format!("{base} (windows build {rev})"),
        None => version.to_string(),
    }
}
pub fn version_is_newer(latest: &str, current: &str) -> bool {
    let (lbase, lrev) = upstream_parts(latest);
    let (cbase, crev) = upstream_parts(current);
    if lbase == cbase {
        return match (lrev, crev) {
            (Some(x), Some(y)) => x > y,
            _ => false,
        };
    }
    let (l, c) = (version_groups(lbase), version_groups(cbase));
    if l == c {
        return false;
    }
    if looks_like_date(&l) && looks_like_date(&c) {
        return l[..3].to_vec() > c[..3].to_vec();
    }
    for i in 0..l.len().max(c.len()) {
        let a = l.get(i).map(String::as_str).unwrap_or("");
        let b = c.get(i).map(String::as_str).unwrap_or("");
        if a == b {
            continue;
        }
        return match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(x), Ok(y)) => x > y,
            _ => a > b,
        };
    }
    false
}
const RELEASE_TTL: Duration = Duration::from_secs(600);
static RELEASE_CACHE: once_cell::sync::Lazy<std::sync::Mutex<Vec<(String, std::time::Instant, Release)>>> =
    once_cell::sync::Lazy::new(|| std::sync::Mutex::new(Vec::new()));
async fn latest_release(which: &str, force: bool) -> AppResult<Release> {
    if !force {
        if let Ok(cache) = RELEASE_CACHE.lock() {
            if let Some((_, _, release)) = cache.iter().find(|(w, at, _)| w == which && at.elapsed() < RELEASE_TTL) {
                return Ok(release.clone());
            }
        }
    }
    let release = fetch_latest_release(which).await?;
    if let Ok(mut cache) = RELEASE_CACHE.lock() {
        cache.retain(|(w, _, _)| w != which);
        cache.push((which.to_string(), std::time::Instant::now(), release.clone()));
    }
    Ok(release)
}
async fn fetch_latest_release(which: &str) -> AppResult<Release> {
    let repo = repo_for(which)?;
    let resp = http()?
        .get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("User-Agent", "twitchless-desktop")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| AppError::Network(format!("release check failed: {e}")))?;
    let status = resp.status();
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        let hint = body["message"].as_str().unwrap_or(status.as_str());
        return Err(AppError::Network(format!("github {repo}: {status} {hint}")));
    }
    let version = body["tag_name"]
        .as_str()
        .ok_or_else(|| AppError::Network(format!("github {repo}: release has no tag")))?
        .to_string();
    let empty: Vec<Value> = Vec::new();
    let assets = body["assets"].as_array().unwrap_or(&empty);
    let asset = assets
        .iter()
        .find(|a| a["name"].as_str().map(|n| asset_matches(which, n)).unwrap_or(false))
        .ok_or_else(|| AppError::Network(format!("{which}: no x86_64 download in release {version}")))?;
    Ok(Release {
        version,
        url: asset["browser_download_url"].as_str().unwrap_or_default().to_string(),
        sha: asset["digest"]
            .as_str()
            .and_then(|d| d.strip_prefix("sha256:"))
            .map(|s| s.to_ascii_lowercase()),
        size_mb: (asset["size"].as_u64().unwrap_or(0) / (1024 * 1024)).max(1),
        release_url: body["html_url"].as_str().unwrap_or_default().to_string(),
    })
}
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RuntimeVersions {
    pub streamlink: Option<String>,
    pub streamlink_path: Option<String>,
    pub mpv: Option<String>,
    pub mpv_path: Option<String>,
}
impl RuntimeVersions {
    fn version(&self, which: &str) -> Option<String> {
        match which {
            "streamlink" => self.streamlink.clone(),
            _ => self.mpv.clone(),
        }
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    }
    fn path(&self, which: &str) -> Option<String> {
        match which {
            "streamlink" => self.streamlink_path.clone(),
            _ => self.mpv_path.clone(),
        }
    }
    fn managed(&self, which: &str) -> bool {
        self.path(which).as_deref().map(path_is_managed).unwrap_or(false)
    }
}
fn runtime_version_is_comparable(which: &str) -> bool {
    which == "streamlink"
}
fn resolve_installed(recorded: Option<String>, runtime: Option<String>, comparable: bool) -> Option<String> {
    if recorded.is_some() {
        recorded
    } else if comparable {
        runtime
    } else {
        None
    }
}
fn path_is_managed(path: &str) -> bool {
    let Ok(dir) = install_dir() else { return false };
    let dir = dir.to_string_lossy().to_ascii_lowercase();
    let path = path.trim().to_ascii_lowercase();
    !dir.is_empty() && path.starts_with(dir.trim_end_matches(['/', '\\']))
}
pub async fn check_updates(runtime: RuntimeVersions, force: bool) -> Value {
    let mut out = json!({ "checkedAt": std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) });
    for which in ["streamlink", "mpv"] {
        let managed = is_managed(which) || runtime.managed(which);
        let installed = resolve_installed(
            installed_version(which),
            runtime.version(which),
            runtime_version_is_comparable(which),
        );
        let staged_payload_present = staged_payload(which).is_some();
        let mut entry = json!({
            "installed": installed,
            "installedFrom": if managed { None } else { runtime.path(which) },
            "managed": managed,
            "latest": Value::Null,
            "latestLabel": Value::Null,
            "updateAvailable": false,
            "staged": staged_payload_present,
            "stagedVersion": staged_version(which),
            "sizeMb": Value::Null,
            "releaseUrl": Value::Null,
            "error": Value::Null,
        });
        match latest_release(which, force).await {
            Ok(release) => {
                entry["latest"] = json!(release.version);
                entry["latestLabel"] = json!(release_label(&release.version));
                entry["sizeMb"] = json!(release.size_mb);
                entry["releaseUrl"] = json!(release.release_url);
                let newer = installed.as_deref().map(|i| version_is_newer(&release.version, i)).unwrap_or(false);
                entry["updateAvailable"] = json!(newer && !staged_payload_present);
            }
            Err(e) => {
                log::warn!("deps: update check for {which} failed: {e}");
                entry["error"] = json!(e.to_string());
            }
        }
        out[which] = entry;
    }
    out
}
fn pending_file(which: &str) -> &'static str {
    if which == "streamlink" {
        SL_PENDING_FILE
    } else {
        MPV_PENDING_FILE
    }
}
fn promote_pending(dir: &Path, which: &str, marker: &Path) {
    if let Some(version) = read_trim(&dir.join(pending_file(which))) {
        write_marker(marker, &version);
    }
    let _ = std::fs::remove_file(dir.join(pending_file(which)));
}
fn apply_streamlink_in(dir: &Path) -> bool {
    let staged = dir.join("streamlink.new");
    if !staged.join("bin").join("streamlink.exe").exists() {
        return false;
    }
    let target = dir.join("streamlink");
    let old = dir.join("streamlink.old");
    if target.exists() {
        let _ = std::fs::remove_dir_all(&old);
        if let Err(e) = std::fs::rename(&target, &old) {
            log::warn!("deps: streamlink is in use ({e}) — the update will be applied on the next start");
            return false;
        }
    }
    if let Err(e) = std::fs::rename(&staged, &target) {
        log::error!("deps: could not activate the staged streamlink: {e}");
        if !target.exists() {
            let _ = std::fs::rename(&old, &target);
        }
        return false;
    }
    let _ = std::fs::remove_dir_all(&old);
    promote_pending(dir, "streamlink", &target.join(SL_VERSION_FILE));
    log::info!("deps: streamlink updated to {}", read_trim(&target.join(SL_VERSION_FILE)).unwrap_or_default());
    true
}
fn apply_mpv_in(dir: &Path) -> bool {
    let staged = dir.join("libmpv-2.dll.new");
    if !staged.exists() {
        return false;
    }
    let target = dir.join("libmpv-2.dll");
    let old = dir.join("libmpv-2.dll.old");
    if target.exists() {
        let _ = std::fs::remove_file(&old);
        if let Err(e) = std::fs::rename(&target, &old) {
            log::warn!("deps: libmpv is in use ({e}) — the update will be applied on the next start");
            return false;
        }
    }
    if let Err(e) = std::fs::rename(&staged, &target) {
        log::error!("deps: could not activate the staged libmpv: {e}");
        if !target.exists() {
            let _ = std::fs::rename(&old, &target);
        }
        return false;
    }
    let _ = std::fs::remove_file(&old);
    promote_pending(dir, "mpv", &dir.join(MPV_VERSION_FILE));
    log::info!("deps: libmpv updated to {}", read_trim(&dir.join(MPV_VERSION_FILE)).unwrap_or_default());
    true
}
pub fn apply_one(which: &str) -> bool {
    let Ok(dir) = install_dir() else { return false };
    match which {
        "streamlink" => apply_streamlink_in(&dir),
        "mpv" => apply_mpv_in(&dir),
        _ => false,
    }
}
pub fn apply_pending() {
    for which in ["streamlink", "mpv"] {
        if apply_one(which) {
            log::info!("deps: applied the staged {which} update");
        }
    }
    if let Ok(dir) = install_dir() {
        let _ = std::fs::remove_dir_all(dir.join("streamlink.old"));
        let _ = std::fs::remove_file(dir.join("libmpv-2.dll.old"));
        let _ = std::fs::remove_dir_all(dir.join(".tl-mpv-extract"));
    }
}
pub async fn install(app: &tauri::AppHandle, which: &str) -> AppResult<Value> {
    install_latest(app, which).await
}
pub async fn install_latest(app: &tauri::AppHandle, which: &str) -> AppResult<Value> {
    match latest_release(which, true).await {
        Ok(release) => {
            install_release(app, which, &release.version, &release.url, release.sha.as_deref()).await
        }
        Err(e) if which == "streamlink" => {
            log::warn!("deps: streamlink release lookup failed, using the built-in link: {e}");
            install_release(app, which, SL_VERSION, SL_URL, Some(SL_SHA)).await
        }
        Err(e) => Err(e),
    }
}
async fn install_release(
    app: &tauri::AppHandle,
    which: &str,
    version: &str,
    url: &str,
    sha: Option<&str>,
) -> AppResult<Value> {
    let dir = install_dir()?;
    log::info!("deps: installing {which} {version}");
    let archive = download(app, which, url, sha).await?;
    emit(app, which, "extract", 0.9);
    let staged = match which {
        "streamlink" => {
            let staged = dir.join("streamlink.new");
            let _ = std::fs::remove_dir_all(&staged);
            extract_zip(&archive, &staged)?;
            if !staged.join("bin").join("streamlink.exe").exists() {
                let _ = std::fs::remove_dir_all(&staged);
                return Err(AppError::Io(
                    "streamlink was extracted but bin/streamlink.exe is missing".into(),
                ));
            }
            staged
        }
        "mpv" => {
            let unpack = dir.join(".tl-mpv-extract");
            let _ = std::fs::remove_dir_all(&unpack);
            extract_mpv(app, &archive, &unpack)?;
            let staged = dir.join("libmpv-2.dll.new");
            let _ = std::fs::remove_file(&staged);
            std::fs::rename(unpack.join("libmpv-2.dll"), &staged)
                .map_err(|e| AppError::Io(format!("staging libmpv-2.dll: {e}")))?;
            let _ = std::fs::remove_dir_all(&unpack);
            staged
        }
        other => return Err(AppError::Settings(format!("unknown dependency: {other}"))),
    };
    let _ = tokio::fs::remove_file(&archive).await;
    write_marker(&dir.join(pending_file(which)), version);
    let applied = apply_one(which);
    emit(app, which, "done", 1.0);
    let live = if which == "streamlink" {
        dir.join("streamlink").join("bin").join("streamlink.exe")
    } else {
        dir.join("libmpv-2.dll")
    };
    if applied {
        log::info!("deps: {which} updated to {version} ({})", staged.to_string_lossy());
    } else {
        log::info!("deps: {which} {version} staged — the swap happens on the next start");
    }
    Ok(json!({
        "ok": true,
        "which": which,
        "version": version,
        "path": live.to_string_lossy(),
        "applied": applied,
        "restartRequired": !applied,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_the_x86_64_zip_and_the_plain_mpv_build() {
        assert!(asset_matches("streamlink", "streamlink-8.6.1-1-py314-x86_64.zip"));
        assert!(!asset_matches("streamlink", "streamlink-8.6.1-1-py314-x86_64.exe"));
        assert!(asset_matches("mpv", "mpv-dev-x86_64-20260923-git-bdefd6cb42.7z"));
        assert!(!asset_matches("mpv", "mpv-dev-x86_64-v3-20260923-git-bdefd6cb42.7z"));
        assert!(!asset_matches("mpv", "mpv-dev-lgpl-x86_64-20260923-git-bdefd6cb42.7z"));
        assert!(!asset_matches("mpv", "mpv-dev-aarch64-20260923-git-bdefd6cb42.7z"));
        assert!(!asset_matches("mpv", "mpv-debug-x86_64-20260923-git-bdefd6cb42.7z"));
    }
    #[test]
    fn exposes_an_update_for_a_copy_the_app_does_not_own() {
        let runtime = RuntimeVersions {
            streamlink: Some("8.5.0".into()),
            streamlink_path: Some("/opt/streamlink/bin/streamlink".into()),
            mpv: None,
            mpv_path: None,
        };
        assert_eq!(runtime.version("streamlink").as_deref(), Some("8.5.0"));
        assert!(!runtime.managed("streamlink"));
        assert!(version_is_newer("8.6.1-1", "8.5.0"));
        assert_eq!(runtime.version("mpv"), None);
    }
    #[test]
    fn prefers_the_recorded_release_of_a_copy_we_installed() {
        assert_eq!(
            resolve_installed(Some("8.6.1-1".into()), Some("8.6.1".into()), true).as_deref(),
            Some("8.6.1-1")
        );
        assert_eq!(
            resolve_installed(None, Some("8.5.0".into()), true).as_deref(),
            Some("8.5.0")
        );
        assert_eq!(resolve_installed(None, Some("v0.40.0".into()), false), None);
    }
    #[test]
    fn treats_the_windows_build_revision_as_packaging_metadata() {
        assert!(!version_is_newer("8.6.1-1", "8.6.1"));
        assert!(!version_is_newer("8.6.1-2", "8.6.1"));
        assert!(version_is_newer("8.6.1-2", "8.6.1-1"));
        assert!(version_is_newer("8.6.2", "8.6.1-1"));
        assert!(version_is_newer("8.7.0-1", "8.6.1"));
        assert_eq!(release_label("8.6.1-1"), "8.6.1 (windows build 1)");
        assert_eq!(release_label("8.6.1"), "8.6.1");
        assert_eq!(build_revision("2026-09-13"), None);
        assert_eq!(build_revision("2026-09-23-bdefd6cb42"), None);
        assert!(!version_is_newer("2026-09-13", "2026-09-13"));
        assert!(version_is_newer("2026-09-23-bdefd6cb42", "2026-09-13"));
        assert_eq!(release_label("2026-09-23-bdefd6cb42"), "2026-09-23-bdefd6cb42");
    }
    #[test]
    fn compares_semantic_versions() {
        assert!(version_is_newer("8.7.0-1", "8.6.1-1"));
        assert!(version_is_newer("8.6.1-2", "8.6.1-1"));
        assert!(!version_is_newer("8.6.1-1", "8.6.1-1"));
        assert!(!version_is_newer("8.6.0-3", "8.6.1-1"));
        assert!(!version_is_newer("8.6.1", "8.6.1-1"));
    }
    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("twitchless-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }
    fn write(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).expect("parent");
        std::fs::write(path, body).expect("write");
    }
    fn body(path: &Path) -> String {
        std::fs::read_to_string(path).expect("read")
    }
    #[test]
    fn swaps_a_staged_streamlink_and_drops_the_old_copy() {
        let dir = scratch_dir("sl-swap");
        write(&dir.join("streamlink").join("bin").join("streamlink.exe"), "old");
        write(&dir.join("streamlink").join(SL_VERSION_FILE), "8.6.1-1");
        write(&dir.join("streamlink.new").join("bin").join("streamlink.exe"), "new");
        write(&dir.join(SL_PENDING_FILE), "8.7.0-1");
        assert!(apply_streamlink_in(&dir));
        assert_eq!(body(&dir.join("streamlink").join("bin").join("streamlink.exe")), "new");
        assert_eq!(read_trim(&dir.join("streamlink").join(SL_VERSION_FILE)).as_deref(), Some("8.7.0-1"));
        assert!(!dir.join("streamlink.old").exists());
        assert!(!dir.join("streamlink.new").exists());
        assert!(!dir.join(SL_PENDING_FILE).exists());
        assert!(!apply_streamlink_in(&dir), "nothing staged any more");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn swaps_a_staged_libmpv_and_drops_the_old_dll() {
        let dir = scratch_dir("mpv-swap");
        write(&dir.join("libmpv-2.dll"), "old");
        write(&dir.join("libmpv-2.dll.new"), "new");
        write(&dir.join(MPV_PENDING_FILE), "2026-09-23-bdefd6cb42");
        assert!(apply_mpv_in(&dir));
        assert_eq!(body(&dir.join("libmpv-2.dll")), "new");
        assert_eq!(read_trim(&dir.join(MPV_VERSION_FILE)).as_deref(), Some("2026-09-23-bdefd6cb42"));
        assert!(!dir.join("libmpv-2.dll.old").exists());
        assert!(!dir.join("libmpv-2.dll.new").exists());
        assert!(!apply_mpv_in(&dir), "nothing staged any more");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_staged_install_without_a_current_copy_is_activated() {
        let dir = scratch_dir("fresh-install");
        write(&dir.join("libmpv-2.dll.new"), "new");
        assert!(apply_mpv_in(&dir));
        assert_eq!(body(&dir.join("libmpv-2.dll")), "new");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[tokio::test]
    #[ignore = "hits the github api"]
    async fn resolves_the_latest_upstream_releases() {
        for which in ["streamlink", "mpv"] {
            let release = latest_release(which, true).await.expect("latest release");
            assert!(release.url.starts_with("https://github.com/"), "{which} url: {}", release.url);
            assert_eq!(release.sha.as_deref().map(str::len), Some(64), "{which} digest");
            println!("{which}: {} ({} MB) {}", release.version, release.size_mb, release.url);
        }
        println!("{}", check_updates(RuntimeVersions::default(), true).await);
        let hint = RuntimeVersions {
            streamlink: Some("8.5.0".into()),
            streamlink_path: Some("C:\\Users\\me\\AppData\\Roaming\\Python\\Python313\\Scripts\\streamlink.exe".into()),
            mpv: Some("v0.40.0".into()),
            mpv_path: Some("C:\\Program Files\\mpv\\libmpv-2.dll".into()),
        };
        let report = check_updates(hint, false).await;
        assert_eq!(report["streamlink"]["updateAvailable"], json!(true), "{report}");
        println!("{report}");
    }
    #[test]
    fn compares_dated_mpv_tags_by_day() {
        assert!(version_is_newer("2026-09-23-bdefd6cb42", "2026-09-13"));
        assert!(version_is_newer("2026-09-13-13a4bfbc1a", "2026-09-12"));
        assert!(!version_is_newer("2026-09-13-13a4bfbc1a", "2026-09-13"));
        assert!(!version_is_newer("2026-09-13", "2026-09-13-13a4bfbc1a"));
        assert!(!version_is_newer("2025-12-31", "2026-01-01"));
    }
}
