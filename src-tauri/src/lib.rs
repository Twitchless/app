mod auth;
mod chat;
mod commands;
mod deps;
mod error;
mod eventsub;
mod gql;
mod helix;
mod logging;
mod player;
mod settings;
mod seventv;
mod thirdparty;
use tauri::{Manager, WindowEvent};
pub fn run() {
    logging::init();
    log::info!(
        "twitchless {} starting (log: {})",
        env!("CARGO_PKG_VERSION"),
        logging::log_path().to_string_lossy()
    );
    tauri::Builder::default()
        .setup(|app| {
            settings::migrate_legacy_secrets();
            deps::apply_pending();
            app.manage(commands::AppState::default());
            tauri::async_runtime::spawn(async move {
                loop {
                    let _ = auth::refresh_if_due().await;
                    tokio::time::sleep(std::time::Duration::from_secs(15 * 60)).await;
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                let app = window.app_handle().clone();
                {
                    let state = app.state::<commands::AppState>();
                    if let Some(p) = state.player.lock().unwrap().take() {
                        p.shutdown();
                    }
                    let chat_opt = state.chat.lock().unwrap().take();
                    drop(chat_opt);
                    let raids = state.raids.lock().unwrap().take();
                    drop(raids);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_settings,
            commands::auth_login,
            commands::auth_logout,
            commands::auth_session,
            commands::auth_refresh,
            commands::auth_set_client_secret,
            commands::auth_has_client_secret,
            commands::auth_set_web_token,
            commands::auth_has_web_token,
            commands::auth_device_start,
            commands::auth_device_poll,
            commands::open_external,
            commands::startup_route,
            commands::open_new_instance,
            commands::fetch_channel,
            commands::fetch_streams,
            commands::fetch_top_games,
            commands::fetch_game_streams,
            commands::search_twitch,
            commands::fetch_videos,
            commands::fetch_video,
            commands::fetch_clips,
            commands::fetch_clip,
            commands::fetch_followed,
            commands::fetch_viewer_emotes,
            commands::fetch_users_by_ids,
            commands::fetch_self,
            commands::fetch_game_id,
            commands::fetch_seventv_emotes,
            commands::fetch_user_card,
            commands::fetch_bttv_ffz_emotes,
            commands::fetch_chat_badges,
            commands::fetch_chat_emotes,
            commands::fetch_chat_count,
            commands::follow_channel,
            commands::unfollow_channel,
            commands::check_following,
            commands::chat_connect,
            commands::chat_disconnect,
            commands::raid_watch,
            commands::chat_join,
            commands::chat_part,
            commands::chat_send,
            commands::chat_whisper,
            commands::chat_delete_message,
            commands::chat_timeout_user,
            commands::chat_ban_user,
            commands::chat_unban_user,
            commands::chat_clear_chat,
            commands::chat_mod_user,
            commands::chat_unmod_user,
            commands::chat_vip_user,
            commands::chat_unvip_user,
            commands::player_init,
            commands::player_play,
            commands::player_play_vod,
            commands::player_play_clip,
            commands::player_stop,
            commands::player_toggle_pause,
            commands::player_set_volume,
            commands::player_seek,
            commands::player_get_qualities,
            commands::player_set_quality,
            commands::player_set_bounds,
            commands::player_hide,
            commands::player_show,
            commands::player_perf,
            commands::player_state,
            commands::runtime_versions,
            commands::install_dependency,
            commands::dependency_specs,
            commands::diagnostics,
            commands::log_frontend_error,
            commands::ui_errors,
            commands::check_dependency_updates,
            commands::install_dependency_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
