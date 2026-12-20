[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

# Twitchless

A native desktop Twitch client for Windows. Real video playback and a real chat
client — not the website in a window.

> Unofficial and independent. Not affiliated with, endorsed by, or sponsored by
> Twitch Interactive. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

**What makes it native rather than a wrapper:**

- **Video is mpv, not a web player.** Streams are resolved with
  [streamlink](https://streamlink.github.io) and rendered by
  [libmpv](https://mpv.io) into a *native* window layered over the interface.
  That means genuine low-latency playback, hardware decoding, working VOD
  seeking, and no browser video element anywhere.
- **Chat is a real IRC client.** A TLS connection to `irc.chat.twitch.tv:6697`,
  with Twitch, 7TV, BetterTTV and FrankerFaceZ emotes rendered as images,
  channel and global badges, replies, and clickable links and mentions.
- **All network calls live in the Rust backend.** The web view only talks to it
  over Tauri IPC, so there is no CORS to fight and no token in the page.

## Features

**Playback**

- Play, pause, volume, mute, fullscreen, and **theatre mode** that stretches the
  player across the window.
- **VODs** with a seek bar and ±10s skip, and **clips** — both get their own tab
  under the channel bio.
- **Quality selection** (source, 1080p60, 720p60, …) with a default set in
  Settings; streamlink handles the rendition picking.
- **Performance panel** under the player: resolution, frame rate against the
  source rate, your display's refresh rate, codec, bitrate, stream delay and
  decoder drops.
- **Offline channels are first-class.** The page, bio, VODs, clips and chat all
  keep working when someone is offline — only the player goes away.

**Chat**

- Emotes from Twitch plus 7TV, BetterTTV and FrankerFaceZ, with subscriber
  emotes filtered to the ones you actually own.
- Channel and global badges, reply threads (double-click a message), an emote
  picker with search, and a cog for **chat density** (text size, timestamps,
  compact rows).
- Links are clickable — Twitch clips open *in the app*, everything else goes to
  your browser. `@mentions` in messages and stream titles open a viewer card.
- **Raid notifications**: when the channel you're watching starts a raid, a
  banner appears at the top of chat, and when the raid lands you're moved to the
  raided channel automatically.
- Chat auto-hides for VODs and clips, and auto-opens for live streams.

**Discovery**

- **Home** (live channels you follow, or top streams when logged out),
  **Following**, **Browse** with the top categories, category pages, and search
  across channels and categories — all with infinite scrolling.
- **Channel pages** with bio, named social links, schedule, team, VODs and clips.

**The app around it**

- Frameless window with back/forward arrows and a **session history drawer**.
- Sign-in with Twitch's **device code flow** — no password ever touches the app,
  and you stay logged in across restarts.
- Optional diagnostics, a rotating log file, and an error screen that recovers
  instead of taking the window down with it.

## Install

Download the latest `Twitchless_x.y.z_x64-setup.exe` from
[Releases](../../releases) and run it.

Setup needs an internet connection: it downloads the video engine (libmpv) and
streamlink, verifies each against a pinned SHA256 digest, and unpacks them into
the app's own folder — no admin rights, no system Python, nothing written
outside the install directory. If you're offline it tells you so and stops
rather than installing something broken. Uninstalling asks whether you want the
bundled streamlink and video engine removed too.

If either component is ever missing or damaged, Settings → **Runtime** shows what
is installed, and offers a one-click reinstall.

## Signing in

Browsing works logged out. To chat and see your followed channels:

1. Click **Log in with Twitch**.
2. Open the activation link the app shows you, and enter the code.
3. Approve the application on Twitch.

Twitchless asks for exactly four permissions: see who you follow
(`user:read:follows`), read which emotes you're entitled to
(`user:read:emotes`, so the picker can hide subscriber emotes you don't own),
and read and send chat messages (`chat:read`, `chat:edit`). It never requests
moderation, whisper or account-management access, and it never sees your
password.

The authorization page shows the name of the registered Twitch application
behind the built-in client ID. If you'd rather authorize your own app, see
[Using your own Twitch application](#using-your-own-twitch-application).

### Using your own Twitch application

The app ships with its own public, secret-less client ID, so device login works
with no setup at all. A client ID is a public identifier, not a credential — but
that registration belongs to this project, so if Twitch ever revokes it, the
built-in login stops working. You can point the app at your own registration
instead:

1. Register an application at <https://dev.twitch.tv/console/apps> (category
   *Application Integration*). The OAuth redirect URL is required by the console
   but unused by the device flow, so any placeholder you control will do.
2. Copy its **Client ID**.
3. Either launch the app with `TWITCH_CLIENT_ID` set in the environment, or put
   it in `%APPDATA%\twitchless\settings.json` as `"twitchClientId": "..."`.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| `Space` | Play / pause |
| `M` | Mute (remembers your previous volume) |
| `F` | Fullscreen |
| `T` | Theatre mode |
| `Esc` | Leave theatre or fullscreen |
| Double-click a chat message | Reply to it |

Shortcuts are ignored while you're typing in a text field.

## Where your data goes

- **Tokens** live in the OS keychain (Windows Credential Manager, service name
  `twitchless`). They are never written to disk in plain text and never sent
  anywhere except Twitch's own servers.
- **Settings and logs** live in `%APPDATA%\twitchless\`:
  `settings.json`, `twitchless.log` (rotated at 1 MB), and `auth.log`.
- **Network endpoints contacted:** `id.twitch.tv` (sign-in), `api.twitch.tv`
  (Helix: follows, VODs, clips, badges), `gql.twitch.tv` (browsing),
  `irc.chat.twitch.tv:6697` (chat), `eventsub.wss.twitch.tv` (raid events), the
  Twitch emote and badge CDNs, plus `7tv.io`, `api.betterttv.net` and
  `api.frankerfacez.com` for third-party emotes.
- **No telemetry, no analytics, no accounts on anyone's server but Twitch's.**
  The only things Twitchless ever uploads are the requests above.

Settings → **Support → Copy diagnostics** collects versions, paths, session
state and recent log lines into your clipboard — nothing is sent anywhere until
you choose to paste it.

## Building from source

**Prerequisites:** Windows 10/11 x64, [Node.js 20.19+](https://nodejs.org),
[Rust 1.77.2+](https://rustup.rs), and Visual Studio Build Tools with the
"Desktop development with C++" workload:

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e `
  --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

```bash
npm install
npm run tauri dev     # dev app with hot reload
npm run tauri build   # NSIS installer in src-tauri/target/release/bundle/nsis/
npm run typecheck     # tsc --noEmit
```

The frontend can also be previewed in a plain browser with `npm run dev`. The
UI renders, but every backend call fails — there is no Tauri runtime, so no
playback, chat or login. It's useful for layout work only.

For playback during development you need `streamlink` and `libmpv` on `PATH`
(or `STREAMLINK_PATH` / `MPV_LIBRARY` pointing at them). Alternatively, use
Settings → Runtime → install once and the dev build will find them next to its
own executable.

## Project structure

```
src/                      React frontend (Vite + Tailwind v4 + Zustand)
  ipc.ts                  typed wrappers over every Tauri command and event
  store/                  zustand stores: settings, auth, chat, player, raids, navHistory
  pages/                  Home, Following, Browse, Search, Channel, Game, Settings, Login
  components/layout/      TitleBar, Sidebar, TopBar, history drawer
  components/player/      PlayerView — native surface host and controls
  components/chat/        ChatPanel, emote picker, viewer cards
  hooks/, lib/            global shortcuts, shared fullscreen handling
src-tauri/src/
  lib.rs                  Tauri builder, command registry, shutdown
  commands.rs             every #[tauri::command] entrypoint (thin layer)
  auth.rs                 device code flow, token refresh, client id resolution
  helix.rs / gql.rs       Twitch REST and GraphQL clients
  chat.rs                 IRC client wiring and message translation
  eventsub.rs             EventSub websocket (raid events)
  player.rs               libmpv FFI, native surface window, streamlink
  deps.rs                 in-app download and checksum-verified install of dependencies
  logging.rs              rotating file logger
  settings.rs, error.rs, main.rs
src-tauri/windows/
  hooks.nsh               NSIS install/uninstall hooks (dependency downloads)
  7zr.exe                 extraction helper bundled with the installer
scripts/
  gen-icon.mjs            regenerates app icons
  strip-comments.mjs      house style: strips comments from src and src-tauri
```

Nothing in the codebase is commented: `npm run strip-comments` removes comments
from `src/` and `src-tauri/src/` as a house rule, so write code that explains
itself.

## How the installer works

`bundle.targets` is `nsis`, and `src-tauri/windows/hooks.nsh` hooks the build
into setup time:

- A connectivity check runs before anything is copied, with a clear message
  instead of a half-finished install when you're offline.
- **streamlink** and **libmpv** are downloaded from their upstream releases,
  SHA256-verified, and unpacked into the install directory. Both are skipped if
  already present.
- Uninstalling offers to remove them.

Version bumps touch **two** places that must stay in sync: `hooks.nsh` (used by
the installer) and `src-tauri/src/deps.rs` (used by the in-app repair button in
Settings → Runtime). For streamlink, `hooks.nsh` also carries the top-level
folder name inside the archive.

## Known limitations

- **Windows only** for now. `hooks.nsh`, the native mpv surface in
  `player.rs`, and the installer target are all Windows-specific.
- **No channel points, drops or watch streaks.** Those need private Twitch APIs
  that aren't reliably reachable outside the first-party client, so rather than
  show something half-working there's nothing.
- **No moderation tools and no whispers.** The app deliberately requests no
  scopes for them.
- **Home is built from your follows and top streams**, not Twitch's personal
  recommendation feed — that query needs a device identity third-party clients
  can't create.
- **Twitch's GQL endpoints are unofficial.** They're what the web client uses;
  they can change without notice, and when they do, browsing is what breaks
  first.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `player: spawn streamlink: program not found` | Settings → Runtime → **Install streamlink** |
| `libmpv not found` | Settings → Runtime → **Install video engine** |
| First seconds of a stream stutter, or the player is black until it settles | Let the pre-buffer fill; if the picture stays black, a pause/play fixes it and the app now does that automatically |
| Heavy dropped frames on high-frame-rate streams | Your display's refresh rate is the ceiling — check the Display row in the performance panel |
| Decoder drops climbing | Turn off hardware acceleration, or lower the default quality |
| Signed out unexpectedly | Settings → Support → Copy diagnostics, then check `%APPDATA%\twitchless\twitchless.log` |

## Contributing

Issues and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md)
for the dev loop, the project layout and what a good bug report looks like.

## License

[MIT](LICENSE). Third-party components and their licenses are listed in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md); the notable one is libmpv,
which is LGPL-2.1-or-later and loaded dynamically so you can swap in your own
build.
