export interface Stream {
  id: string;
  title: string;
  viewers: number;
  startedAt: string | null;
  preview: string | null;
  game: string | null;
  broadcasterLogin: string;
  broadcasterName: string;
  avatar: string | null;
}
export interface StreamCard extends Stream {
}
export interface GameCard {
  id: string;
  name: string;
  viewers?: number;
  boxArt: string | null;
}
export interface ChannelSummary {
  id: string;
  login: string;
  displayName: string;
  avatar: string | null;
  live?: boolean;
  viewers?: number;
  game?: string | null;
}
export interface ChannelDetail extends ChannelSummary {
  description: string | null;
  createdAt: string | null;
  banner: string | null;
  followers: number;
  isPartner: boolean;
  isAffiliate: boolean;
  team?: { name: string; displayName: string } | null;
  socials: { name: string; url: string }[];
  schedule: { segments: { title: string; startAt: string }[] } | null;
  stream: Stream | null;
}
export interface FollowedChannel {
  id: string;
  login: string;
  displayName: string;
  avatar: string | null;
  followedAt: string | null;
  live: boolean;
  stream: Stream | null;
}
export interface Video {
  id: string;
  title: string;
  length: number;
  createdAt: string;
  views: number;
  preview: string | null;
  game: string | null;
}
export interface Clip {
  id: string;
  slug: string;
  title: string;
  length: number;
  createdAt: string | null;
  views: number;
  preview: string | null;
  curator: string | null;
  broadcasterLogin?: string | null;
  broadcasterName?: string | null;
  game?: string | null;
}
export interface Paged<T> {
  items: T[];
  cursor?: string | null;
  total?: number;
}
export interface SearchResult {
  channels: ChannelSummary[];
  games: GameCard[];
}
export interface Session {
  loggedIn: boolean;
  userId: string;
  userLogin: string;
  avatar: string | null;
  expiresAt: number | null;
  needsReconnect?: boolean;
}
export interface ChatBadgeRef {
  setId: string;
  version: string;
}
export interface ChatEmote {
  id: string;
  token: string;
  start: number;
  end: number;
  url: string;
}
export interface RaidNotice {
  viewerCount: number;
  profileImage: string;
  incoming: boolean;
}
export interface RaidEvent {
  type?: "raid";
  source: string;
  sourceName?: string;
  target: string;
  targetName?: string;
  viewers?: number;
}
export interface ChatMessage {
  type:
    | "message"
    | "usernotice"
    | "join"
    | "part"
    | "notice"
    | "roomstate"
    | "whisper"
    | "ping"
    | "pong"
    | "clearmsg"
    | "clearchat";
  channel?: string;
  user?: string;
  displayName?: string;
  color?: string;
  badges?: ChatBadgeRef[];
  emotes?: ChatEmote[];
  text?: string;
  systemMsg?: string;
  msgId?: string;
  kind?: string;
  isAction?: boolean;
  replyParentMsgId?: string | null;
  replyParentUser?: string | null;
  replyParentText?: string | null;
  firstMsg?: boolean;
  highlighted?: boolean;
  from?: string;
  raid?: RaidNotice | null;
  duration?: number;
}
export interface BadgeDef {
  setId: string;
  version: string;
  title: string;
  imageUrl1x: string;
  imageUrl2x: string;
  imageUrl4x: string;
}
export interface EmoteDef {
  id: string;
  name: string;
  emoteType?: string | null;
  emoteSetId?: string | null;
}
export interface ViewerEmote {
  id: string;
  token: string;
  owner: string;
  url: string;
}
export interface Settings {
  theme: "dark" | "light";
  defaultQuality: string;
  hwAccel: boolean;
  volume: number;
  muted: boolean;
  chatCollapsed: boolean;
  chatFilterRegex: string;
  hideOffline: boolean;
  tokenUserId: string;
  tokenUserLogin: string;
  tokenExpiresAt: number | null;
  twitchClientId: string;
  localFollows: string[];
  chatFontSize: ChatFontSize;
  chatTimestamps: boolean;
  chatCompact: boolean;
  chatModerationStyle: ChatModerationStyle;
  chatProfanityFilter: boolean;
  chatWidth: number;
  followingSort: FollowingSort;
  categorySort: CategorySort;
}
export type ChatFontSize = "sm" | "md" | "lg";
export type ChatModerationStyle = "none" | "hide" | "dim" | "strike";
export type FollowingSort = "viewers-desc" | "viewers-asc" | "followed-desc" | "followed-asc";
export type CategorySort = "viewers-desc" | "followed-first";
export interface QualityInfo {
  name: string;
  label: string;
}
export interface DependencyUpdate {
  installed: string | null;
  installedFrom: string | null;
  managed: boolean;
  latest: string | null;
  latestLabel: string | null;
  updateAvailable: boolean;
  staged: boolean;
  stagedVersion: string | null;
  sizeMb: number | null;
  releaseUrl: string | null;
  error: string | null;
}
export interface DependencyUpdateReport {
  checkedAt: number;
  streamlink: DependencyUpdate;
  mpv: DependencyUpdate;
}
export interface DependencyRuntimeHint {
  streamlink: string | null;
  streamlinkPath: string | null;
  mpv: string | null;
  mpvPath: string | null;
}
export interface UiErrorEntry {
  at: string;
  message: string;
  detail: string | null;
  count: number;
}
export interface DependencyInstallResult {
  ok: boolean;
  which: string;
  version: string;
  path: string;
  applied: boolean;
  restartRequired: boolean;
}
