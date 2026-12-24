import { ipc } from "../ipc";
import type { FollowedChannel, Paged } from "../types";

const TTL_MS = 30_000;

let cached: { at: number; page: Paged<FollowedChannel> } | null = null;
let inflight: Promise<Paged<FollowedChannel>> | null = null;

export function loadFollowed(limit = 100): Promise<Paged<FollowedChannel>> {
  if (cached && Date.now() - cached.at < TTL_MS) {
    return Promise.resolve(cached.page);
  }
  if (inflight) return inflight;
  inflight = ipc
    .fetchFollowed(null, limit)
    .then((page) => {
      cached = { at: Date.now(), page };
      return page;
    })
    .finally(() => {
      inflight = null;
    });
  return inflight;
}

export async function loadFollowedChannels(
  loggedIn: boolean,
  localFollows: string[],
): Promise<FollowedChannel[]> {
  const twitchRes = loggedIn
    ? await loadFollowed(100).catch(() => ({ items: [] as FollowedChannel[] }))
    : { items: [] as FollowedChannel[] };
  const merged: FollowedChannel[] = [...twitchRes.items];
  const have = new Set(merged.map((m) => m.login.toLowerCase()));
  const missing = localFollows.filter((l) => !have.has(l.toLowerCase()));
  if (missing.length > 0) {
    const infos = await Promise.all(
      missing.map((l) =>
        ipc
          .fetchChannel(l)
          .then((c) => ({
            id: c.id,
            login: c.login,
            displayName: c.displayName,
            avatar: c.avatar,
            followedAt: null,
            live: !!c.live,
            stream: c.stream ?? null,
          }))
          .catch(() => null),
      ),
    );
    merged.push(...(infos.filter(Boolean) as FollowedChannel[]));
  }
  return merged;
}
