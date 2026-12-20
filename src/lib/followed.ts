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
