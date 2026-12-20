import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  BadgeDef,
  ChannelDetail,
  Clip,
  ChannelSummary,
  ChatMessage,
  DependencyInstallResult,
  DependencyRuntimeHint,
  DependencyUpdateReport,
  RaidEvent,
  EmoteDef,
  FollowedChannel,
  GameCard,
  Paged,
  SearchResult,
  Session,
  Settings,
  Stream,
  UiErrorEntry,
  Video,
  ViewerEmote,
} from "./types";
export const ipc = {
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (s: Settings) => invoke<Settings>("set_settings", { newSettings: s }),
  authLogin: () => invoke<Session>("auth_login"),
  authLogout: () => invoke<void>("auth_logout"),
  authSession: () => invoke<Session>("auth_session"),
  authRefresh: () => invoke<Session>("auth_refresh"),
  authSetClientSecret: (secret: string | null) => invoke<void>("auth_set_client_secret", { secret }),
  authHasClientSecret: () => invoke<boolean>("auth_has_client_secret"),
  authSetWebToken: (token: string | null) => invoke<void>("auth_set_web_token", { token }),
  authHasWebToken: () => invoke<boolean>("auth_has_web_token"),
  authDeviceStart: () =>
    invoke<{ userCode: string; verificationUri: string; expiresIn: number }>("auth_device_start"),
  authDevicePoll: () => invoke<Session>("auth_device_poll"),
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  startupRoute: () => invoke<string | null>("startup_route"),
  openNewInstance: (route: string) => invoke<void>("open_new_instance", { route }),
  fetchChannel: (login: string) => invoke<ChannelDetail>("fetch_channel", { login }),
  fetchStreams: (limit = 30, cursor?: string | null) =>
    invoke<Paged<Stream>>("fetch_streams", { limit, cursor: cursor ?? null }),
  fetchTopGames: (limit = 30, cursor?: string | null) =>
    invoke<Paged<GameCard>>("fetch_top_games", { limit, cursor: cursor ?? null }),
  fetchGameStreams: (game: string, limit = 30, cursor?: string | null) =>
    invoke<Paged<Stream> & { game: GameCard }>("fetch_game_streams", { game, limit, cursor: cursor ?? null }),
  searchTwitch: (query: string) => invoke<SearchResult>("search_twitch", { query }),
  fetchVideos: (login: string, limit = 12, cursor?: string | null, channelId?: string | null) =>
    invoke<Paged<Video>>("fetch_videos", { login, limit, cursor: cursor ?? null, channelId: channelId ?? null }),
  fetchVideo: (id: string) => invoke<Video>("fetch_video", { id }),
  fetchClips: (login: string, limit = 15, channelId?: string | null) =>
    invoke<Paged<Clip>>("fetch_clips", { login, limit, channelId: channelId ?? null }),
  fetchClip: (slug: string) => invoke<Clip>("fetch_clip", { slug }),
  fetchFollowed: (login: string | null, limit = 100, cursor?: string | null) =>
    invoke<Paged<FollowedChannel>>("fetch_followed", { login: login ?? null, limit, cursor: cursor ?? null }),
  fetchViewerEmotes: () => invoke<{ emotes: ViewerEmote[] }>("fetch_viewer_emotes"),
  fetchSeventvEmotes: (channelId: string) =>
    invoke<{ emotes: { name: string; url: string; animated: boolean }[] }>("fetch_seventv_emotes", { channelId }),
  fetchBttvFfzEmotes: (channelId: string) =>
    invoke<{ emotes: { name: string; url: string; animated: boolean }[] }>("fetch_bttv_ffz_emotes", { channelId }),
  fetchUsersByIds: (ids: string[]) => invoke<{ items: ChannelSummary[] }>("fetch_users_by_ids", { ids }),
  fetchSelf: () => invoke<{ id: string; login: string; displayName: string; avatar: string | null }>("fetch_self"),
  fetchGameId: (name: string) => invoke<{ id: string; name: string; boxArt: string | null }>("fetch_game_id", { name }),
  fetchUserCard: (login: string) =>
    invoke<{
      id: string;
      login: string;
      displayName: string;
      description: string | null;
      avatar: string | null;
      followers: number | null;
      createdAt: string | null;
      viewers: number | null;
      game: string | null;
    }>("fetch_user_card", { login }),
  fetchChatBadges: (channelId: string) => fetchChatBadges(channelId),
  fetchChatEmotes: (channelId: string) => invoke<EmoteDef[]>("fetch_chat_emotes", { channelId }),
  fetchChatCount: (login: string) => invoke<number>("fetch_chat_count", { login }),
  followChannel: (login: string) => invoke<void>("follow_channel", { login }),
  unfollowChannel: (login: string) => invoke<void>("unfollow_channel", { login }),
  checkFollowing: (login: string) => invoke<boolean>("check_following", { login }),
  chatConnect: () => invoke<{ connected: boolean; userLogin: string }>("chat_connect"),
  chatDisconnect: () => invoke<void>("chat_disconnect"),
  chatJoin: (login: string) => invoke<void>("chat_join", { login }),
  chatPart: (login: string) => invoke<void>("chat_part", { login }),
  chatSend: (login: string, message: string) => invoke<void>("chat_send", { login, message }),
  chatWhisper: (login: string, message: string) => invoke<void>("chat_whisper", { login, message }),
  chatDelete: (login: string, msgId: string) => invoke<void>("chat_delete_message", { login, msgId }),
  chatTimeout: (login: string, user: string, duration: number, reason?: string) =>
    invoke<void>("chat_timeout_user", { login, user, duration, reason: reason ?? null }),
  chatBan: (login: string, user: string, reason?: string) =>
    invoke<void>("chat_ban_user", { login, user, reason: reason ?? null }),
  chatUnban: (login: string, user: string) => invoke<void>("chat_unban_user", { login, user }),
  chatClear: (login: string) => invoke<void>("chat_clear_chat", { login }),
  chatMod: (login: string, user: string) => invoke<void>("chat_mod_user", { login, user }),
  chatUnmod: (login: string, user: string) => invoke<void>("chat_unmod_user", { login, user }),
  chatVip: (login: string, user: string) => invoke<void>("chat_vip_user", { login, user }),
  chatUnvip: (login: string, user: string) => invoke<void>("chat_unvip_user", { login, user }),
  playerInit: () => invoke<void>("player_init"),
  playerPlay: (channel: string, quality?: string) => invoke<void>("player_play", { channel, quality: quality ?? null }),
  playerPlayVod: (videoId: string, quality?: string) =>
    invoke<void>("player_play_vod", { videoId, quality: quality ?? null }),
  playerPlayClip: (slug: string) => invoke<void>("player_play_clip", { slug }),
  playerStop: () => invoke<void>("player_stop"),
  playerTogglePause: () => invoke<boolean>("player_toggle_pause"),
  playerSetVolume: (volume: number, persist = true) => invoke<void>("player_set_volume", { volume, persist }),
  playerSeek: (seconds: number) => invoke<void>("player_seek", { seconds }),
  playerGetQualities: (channel: string) => invoke<string[]>("player_get_qualities", { channel }),
  playerSetQuality: (channel: string, quality: string) =>
    invoke<void>("player_set_quality", { channel, quality }),
  playerSetBounds: (rect: { x: number; y: number; width: number; height: number }) =>
    invoke<void>("player_set_bounds", { ...rect }),
  playerHide: () => invoke<void>("player_hide"),
  playerShow: () => invoke<void>("player_show"),
  playerState: () =>
    invoke<{ initialized: boolean; channel?: string | null; isVod?: boolean; quality?: string | null; playing?: boolean; position?: number; duration?: number }>("player_state"),
  playerPerf: () =>
    invoke<{
      hasPerf: boolean;
      width?: number | null;
      height?: number | null;
      fps?: number | null;
      sourceFps?: number | null;
      displayFps?: number | null;
      codec?: string | null;
      delaySecs?: number | null;
      droppedFrames?: number | null;
      decoderDroppedFrames?: number | null;
      mistimedFrames?: number | null;
      videoBitrateKbps?: number | null;
    }>("player_perf"),
  raidWatch: (broadcasterId: string | null) => invoke<void>("raid_watch", { broadcasterId }),
  dependencySpecs: () =>
    invoke<{
      mpv: { version: string; url: string; bundled: string | null; sizeMb: number };
      streamlink: { version: string; url: string; bundled: string | null; sizeMb: number };
    }>("dependency_specs"),
  installDependency: (which: "streamlink" | "mpv") =>
    invoke<DependencyInstallResult>("install_dependency", { which }),
  checkDependencyUpdates: (runtime?: DependencyRuntimeHint | null, force = false) =>
    invoke<DependencyUpdateReport>("check_dependency_updates", { runtime: runtime ?? null, force }),
  installDependencyUpdate: (which: "streamlink" | "mpv") =>
    invoke<DependencyInstallResult>("install_dependency_update", { which }),
  onDepsProgress: (cb: (p: { which: string; step: string; pct: number }) => void): Promise<UnlistenFn> =>
    listen<{ which: string; step: string; pct: number }>("deps://progress", (e) => cb(e.payload)),
  diagnostics: () => invoke<string>("diagnostics"),
  uiErrors: () => invoke<UiErrorEntry[]>("ui_errors"),
  logFrontendError: (message: string, detail?: string) =>
    invoke<void>("log_frontend_error", { message, detail: detail ?? null }),
  runtimeVersions: () =>
    invoke<{
      mpv: { path: string | null; version: string | null; ffmpeg: string | null; error: string | null };
      streamlink: { path: string; version: string | null; error: string | null };
    }>("runtime_versions"),
  onChatEvent: (cb: (msg: ChatMessage) => void): Promise<UnlistenFn> =>
    listen<ChatMessage>("chat://event", (e) => cb(e.payload)),
  onRaidEvent: (cb: (event: RaidEvent) => void): Promise<UnlistenFn> =>
    listen<RaidEvent>("raid://event", (e) => cb(e.payload)),
  onPlayerState: (cb: (s: { paused?: boolean; ended?: boolean; buffering?: boolean }) => void): Promise<UnlistenFn> =>
    listen<{ paused?: boolean; ended?: boolean; buffering?: boolean }>("player://state", (e) => cb(e.payload)),
  onPlayerTime: (cb: (t: { position?: number; duration?: number }) => void): Promise<UnlistenFn> =>
    listen<{ position?: number; duration?: number }>("player://time", (e) => cb(e.payload)),
  onPlayerVolume: (cb: (v: { volume: number }) => void): Promise<UnlistenFn> =>
    listen<{ volume: number }>("player://volume", (e) => cb(e.payload)),
  onPlayerError: (cb: (e: { message: string }) => void): Promise<UnlistenFn> =>
    listen<{ message: string }>("player://error", (e) => cb(e.payload)),
};
export async function fetchChatBadges(channelId: string): Promise<BadgeDef[]> {
  const raw = await invoke<unknown[]>("fetch_chat_badges", { channelId });
  return (raw as Record<string, string>[]).map((b) => ({
    setId: b["setID"],
    version: b["version"],
    title: b["title"],
    imageUrl1x: b["image_url_1x"],
    imageUrl2x: b["image_url_2x"],
    imageUrl4x: b["image_url_4x"],
  }));
}
export type { Settings };
