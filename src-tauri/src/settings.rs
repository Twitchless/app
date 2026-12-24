use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use super::error::{AppError, AppResult};
pub const SERVICE: &str = "twitchless";
pub const SERVICE_LEGACY: &str = "freebuff";
pub const KEY_ACCESS: &str = "twitch-access";
pub const KEY_REFRESH: &str = "twitch-refresh";
pub const KEY_CLIENT_SECRET: &str = "twitch-client-secret";
pub const KEY_SESSION_CLIENT_ID: &str = "session-client-id";
pub const KEY_DEVICE_ID: &str = "gql-device-id";
pub const KEY_WEB_TOKEN: &str = "twitch-web-token";
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    #[serde(alias = "default_quality")]
    pub default_quality: String,
    #[serde(alias = "hw_accel")]
    pub hw_accel: bool,
    pub volume: f64,
    pub muted: bool,
    #[serde(alias = "chat_collapsed")]
    pub chat_collapsed: bool,
    #[serde(alias = "chat_filter_regex")]
    pub chat_filter_regex: String,
    #[serde(alias = "hide_offline")]
    pub hide_offline: bool,
    #[serde(alias = "token_user_id")]
    pub token_user_id: String,
    #[serde(alias = "token_user_login")]
    pub token_user_login: String,
    #[serde(alias = "token_avatar")]
    pub token_avatar: Option<String>,
    #[serde(alias = "token_expires_at")]
    pub token_expires_at: Option<u64>,
    #[serde(alias = "twitch_client_id")]
    pub twitch_client_id: String,
    pub local_follows: Vec<String>,
    #[serde(alias = "chat_font_size")]
    pub chat_font_size: String,
    #[serde(alias = "chat_timestamps")]
    pub chat_timestamps: bool,
    #[serde(alias = "chat_compact")]
    pub chat_compact: bool,
    #[serde(alias = "chat_moderation_style")]
    pub chat_moderation_style: String,
    #[serde(alias = "chat_profanity_filter")]
    pub chat_profanity_filter: bool,
    #[serde(alias = "chat_width")]
    pub chat_width: u32,
    #[serde(alias = "following_sort")]
    pub following_sort: String,
    #[serde(alias = "category_sort")]
    pub category_sort: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            default_quality: "source".into(),
            hw_accel: true,
            volume: 0.8,
            muted: false,
            chat_collapsed: false,
            chat_filter_regex: String::new(),
            hide_offline: false,
            token_user_id: String::new(),
            token_user_login: String::new(),
            token_avatar: None,
            token_expires_at: None,
            twitch_client_id: String::new(),
            local_follows: Vec::new(),
            chat_font_size: "md".into(),
            chat_timestamps: false,
            chat_compact: false,
            chat_moderation_style: "strike".into(),
            chat_profanity_filter: false,
            chat_width: 340,
            following_sort: "viewers-desc".into(),
            category_sort: "viewers-desc".into(),
        }
    }
}
const BACKEND_OWNED: &[&str] = &[
    "tokenUserId",
    "tokenUserLogin",
    "tokenExpiresAt",
    "tokenAvatar",
    "localFollows",
];
pub fn merge(stored: Settings, incoming: Settings) -> Settings {
    let Ok(serde_json::Value::Object(mut base)) = serde_json::to_value(&stored) else {
        return stored;
    };
    if let Ok(serde_json::Value::Object(patch)) = serde_json::to_value(&incoming) {
        for (key, value) in patch {
            if BACKEND_OWNED.contains(&key.as_str()) {
                continue;
            }
            base.insert(key, value);
        }
    }
    serde_json::from_value(serde_json::Value::Object(base)).unwrap_or(stored)
}
pub fn config_dir() -> PathBuf {
    if let Some(dir) = dirs_custom() {
        return dir;
    }
    PathBuf::from(".")
}
fn dirs_custom() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return Some(PathBuf::from(appdata).join("twitchless"));
    }
    let home = std::env::var("HOME").ok()?;
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("twitchless"));
        }
    }
    Some(PathBuf::from(home).join(".config").join("twitchless"))
}
fn legacy_config_dir() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return Some(PathBuf::from(appdata).join("freebuff"));
    }
    let home = std::env::var("HOME").ok()?;
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("freebuff"));
        }
    }
    Some(PathBuf::from(home).join(".config").join("freebuff"))
}
pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}
pub fn load() -> Settings {
    let path = settings_path();
    if !path.exists() {
        if let Some(old) = legacy_config_dir().map(|d| d.join("settings.json")) {
            if old.exists() {
                let _ = fs::create_dir_all(config_dir());
                let _ = fs::copy(&old, &path);
            }
        }
    }
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}
pub fn save(settings: &Settings) -> AppResult<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| AppError::Settings(e.to_string()))?;
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| AppError::Settings(e.to_string()))?;
    fs::write(settings_path(), json).map_err(|e| AppError::Settings(e.to_string()))?;
    Ok(())
}
pub fn keyring_entry(key: &str) -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, key).map_err(|e| AppError::Auth(format!("keyring: {e}")))
}
const MIGRATE_KEYS: &[&str] = &[
    KEY_ACCESS,
    KEY_REFRESH,
    KEY_CLIENT_SECRET,
    KEY_SESSION_CLIENT_ID,
    KEY_DEVICE_ID,
];
pub fn migrate_legacy_secrets() {
    for key in MIGRATE_KEYS {
        let new_present = load_secret(key).unwrap_or(None).is_some();
        if new_present {
            continue;
        }
        let legacy = keyring::Entry::new(SERVICE_LEGACY, key)
            .ok()
            .and_then(|e| e.get_password().ok());
        if let Some(value) = legacy {
            let _ = store_secret(key, &value);
            if let Ok(e) = keyring::Entry::new(SERVICE_LEGACY, key) {
                let _ = e.delete_credential();
            }
        }
    }
}
pub fn store_secret(key: &str, value: &str) -> AppResult<()> {
    let entry = keyring_entry(key)?;
    entry
        .set_password(value)
        .map_err(|e| AppError::Auth(format!("keyring set: {e}")))
}
pub fn load_secret(key: &str) -> AppResult<Option<String>> {
    let entry = keyring_entry(key)?;
    match entry.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(AppError::Auth(format!("keyring get: {e}"))),
    }
}
pub fn delete_secret(key: &str) -> AppResult<()> {
    let entry = keyring_entry(key)?;
    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(AppError::Auth(format!("keyring delete: {e}"))),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_legacy_snake_case_and_camel_case() {
        let legacy = r#"{"theme":"dark","default_quality":"720p60","hw_accel":false,"volume":0.5,"muted":true,"chat_collapsed":false,"chat_filter_regex":"","hide_offline":false,"token_user_id":"u","token_user_login":"l","token_expires_at":123,"twitch_client_id":""}"#;
        let s: Settings = serde_json::from_str(legacy).expect("legacy parse");
        assert_eq!(s.default_quality, "720p60");
        assert!(!s.hw_accel);
        assert!(s.muted);
        assert_eq!(s.following_sort, "viewers-desc");
        let camel = r#"{"theme":"dark","defaultQuality":"480p","hwAccel":true,"volume":0.9,"muted":false,"chatCollapsed":false,"chatFilterRegex":"spam","hideOffline":true,"tokenUserId":"","tokenUserLogin":"","tokenExpiresAt":null,"twitchClientId":"abc123"}"#;
        let s2: Settings = serde_json::from_str(camel).expect("camel parse");
        assert_eq!(s2.default_quality, "480p");
        assert!(s2.hw_accel);
        assert_eq!(s2.chat_filter_regex, "spam");
        assert!(s2.hide_offline);
        assert_eq!(s2.twitch_client_id, "abc123");
        assert_eq!(s2.following_sort, "viewers-desc");
        let out = serde_json::to_string(&s2).expect("serialize");
        assert!(out.contains("defaultQuality"));
        assert!(out.contains("followingSort"));
        let s3: Settings = serde_json::from_str(&out).expect("round-trip");
        assert_eq!(s3.twitch_client_id, "abc123");
    }
    #[test]
    fn merge_persists_frontend_settings_and_keeps_backend_owned_ones() {
        let stored = Settings {
            token_user_id: "42".into(),
            token_user_login: "realuser".into(),
            token_avatar: Some("https://avatar".into()),
            local_follows: vec!["left".into()],
            ..Settings::default()
        };
        let incoming = Settings {
            theme: "light".into(),
            volume: 0.3,
            chat_font_size: "lg".into(),
            chat_timestamps: true,
            chat_compact: true,
            chat_width: 512,
            token_user_id: "99".into(),
            token_user_login: "stale".into(),
            token_avatar: None,
            local_follows: Vec::new(),
            ..Settings::default()
        };
        let merged = merge(stored, incoming);
        assert_eq!(merged.theme, "light");
        assert_eq!(merged.volume, 0.3);
        assert_eq!(merged.chat_font_size, "lg");
        assert!(merged.chat_timestamps);
        assert!(merged.chat_compact);
        assert_eq!(merged.chat_width, 512);
        assert_eq!(merged.token_user_id, "42");
        assert_eq!(merged.token_user_login, "realuser");
        assert_eq!(merged.token_avatar.as_deref(), Some("https://avatar"));
        assert_eq!(merged.local_follows, vec!["left".to_string()]);
    }
    #[test]
    fn chat_settings_survive_a_reload_from_disk() {
        let dir = std::env::temp_dir().join(format!("twitchless-roundtrip-{}", std::process::id()));
        std::env::set_var("APPDATA", &dir);
        let merged = merge(
            Settings::default(),
            Settings {
                chat_font_size: "lg".into(),
                chat_timestamps: true,
                chat_compact: true,
                chat_width: 512,
                following_sort: "followed-asc".into(),
                ..Settings::default()
            },
        );
        save(&merged).expect("save");
        let reloaded = load();
        assert_eq!(reloaded.chat_font_size, "lg");
        assert!(reloaded.chat_timestamps);
        assert!(reloaded.chat_compact);
        assert_eq!(reloaded.chat_width, 512);
        assert_eq!(reloaded.following_sort, "followed-asc");
        let _ = fs::remove_dir_all(&dir);
    }
}
