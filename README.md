[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

# Twitchless

A native desktop Twitch client for Windows. Real video playback and a real chat
client, not the website in a window.

> Unofficial and independent. Not affiliated with, endorsed by, or sponsored by
> Twitch Interactive. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## What it offers

- **Native video:** play, pause, volume, mute, fullscreen and theatre mode.
- **VODs:** seek bar, 10 second skips, and a list under each channel bio.
- **Quality control:** pick source, 1080p60, 720p60 and more, with a default in Settings.
- **Performance panel:** resolution, frame rate, display refresh rate, codec, bitrate, delay and dropped frames.
- **Full chat:** Twitch, 7TV, BetterTTV and FrankerFaceZ emotes, badges, replies, an emote picker, chat density settings and clickable links.
- **Raid notifications:** a banner shows the raid and the app moves to the raided channel.
- **Browsing:** Home, Following, Browse, search, and channel pages with bio, schedule, team and VODs. Offline channels still show their page and chat. Clip links open in your browser.
- **Simple sign in:** Twitch device code login. No password touches the app, and you stay logged in across restarts.
- **Ad free viewing:** No ads on any channel regardless of subscription status.

## How it works

Twitchless is built with [Tauri 2](https://tauri.app): a React and TypeScript
frontend with a Rust backend.

- **Video:** [streamlink](https://streamlink.github.io) finds the stream, and
  [libmpv](https://mpv.io) plays it in a native window over the interface. There
  is no browser video player.
- **Chat:** a TLS connection to `irc.chat.twitch.tv:6697` using
  [Twitch IRC](https://dev.twitch.tv/docs/chat/irc/). Third-party emotes come
  from [7TV](https://7tv.app), [BetterTTV](https://betterttv.com) and
  [FrankerFaceZ](https://www.frankerfacez.com).
- **Twitch data:** sign in and token refresh use
  [OAuth device code flow](https://dev.twitch.tv/docs/authentication/getting-tokens-oauth/#device-code-grant-flow).
  Follows, VODs and badges use the
  [Twitch Helix API](https://dev.twitch.tv/docs/api/). Browsing and raid events
  use Twitch's web services.
- **Backend only:** all network calls are in Rust. The web view talks to it over
  Tauri IPC, so tokens never enter the page.

## Install

Download the latest `Twitchless_x.y.z_x64-setup.exe` from
[Releases](../../releases) and run it. Setup downloads streamlink and libmpv,
checks their SHA256 digests and unpacks them into the app folder. It needs an
internet connection and does not need admin rights.

## Build from source

You need Windows 10/11 x64, [Node.js 20.19+](https://nodejs.org),
[Rust 1.77.2+](https://rustup.rs), and Visual Studio Build Tools with the
"Desktop development with C++" workload:

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e `
  --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Then run:

```bash
npm install
npm run tauri dev     # development app with hot reload
npm run tauri build   # NSIS installer in src-tauri/target/release/bundle/nsis/
npm run typecheck     # TypeScript check
```

For playback in development you need `streamlink` and `libmpv` on `PATH`, or
set `STREAMLINK_PATH` and `MPV_LIBRARY` to their files. You can also use
Settings → Runtime → install once, and the dev build will find them next to its
own executable.

## Sign in and stored data

Browsing works logged out. To chat and see followed channels, click **Log in with
Twitch**, open the activation link, enter the code and approve the app. It asks
only for follows, entitled emotes, and reading and sending chat messages.

- **Logins and auth tokens** are stored only in **Windows Credential Manager**,
  under the service name `twitchless`. They are never written to disk in plain
  text and are only sent to Twitch.
- **Optional `auth-token`:** you can paste your Twitch website `auth-token` in
  Settings to unlock 1440p live streams. It is stored in Windows Credential
  Manager with the login tokens.
- **Settings and logs** are in `%APPDATA%\twitchless\`: `settings.json`,
  `twitchless.log` and `auth.log`.
- **No telemetry or analytics.** The only requests the app makes are to Twitch
  and the emote providers listed above.

## Known limitations

- **Windows only** for now. The installer, native video surface and setup hooks are Windows-specific.
- **No channel points, drops or watch streaks.** They need private Twitch APIs that are not reliably reachable outside the official client.
- **No moderation tools and no whispers.** The app does not request those permissions.
- **Home uses your follows and top streams**, not Twitch's personal recommendation feed.
- **Twitch's web endpoints are unofficial.** Browsing can break when Twitch changes them.

## Using your own Twitch application

The app ships with a public, secret-less client ID, so login works with no
setup. A client ID is a public identifier, not a credential, but that
registration belongs to this project. If Twitch revokes it, the built-in login
stops working. To use your own registration:

1. Register an app at <https://dev.twitch.tv/console/apps> (category
   *Application Integration*). The OAuth redirect URL is required by the console
   but unused by device flow, so any placeholder you control will do.
2. Copy its **Client ID**.
3. Launch the app with `TWITCH_CLIENT_ID` set in the environment, or put it in
   `%APPDATA%\twitchless\settings.json` as `"twitchClientId": "..."`.

## License

[MIT](LICENSE). Third-party components and their licenses are listed in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
