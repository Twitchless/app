# Third-party notices

Twitchless itself is licensed under the MIT License (see [LICENSE](LICENSE)).

It depends on, bundles, or downloads the following third-party components. Each
remains under its own license; nothing here changes those terms.

## libmpv / mpv — LGPL-2.1-or-later

Playback uses the `libmpv` shared library, loaded at runtime through
`libloading`. Because it is **dynamically loaded and not linked into the
executable**, Twitchless is not a derivative work of mpv, and you can replace
the library with your own build at any time: put your `libmpv-2.dll` next to
`Twitchless.exe`, or point the `MPV_LIBRARY` environment variable at it.

To obtain the corresponding source, use the same build this project downloads
(pinned in [`src-tauri/windows/hooks.nsh`](src-tauri/windows/hooks.nsh)) or the
upstream source at <https://github.com/mpv-player/mpv>.

## FFmpeg — LGPL-2.1-or-later (some builds also enable GPL-only parts)

FFmpeg is statically included inside the mpv build that Twitchless downloads;
it is not distributed by this project. The exact set of enabled components
depends on how that build was compiled — see the build configuration published
alongside the release. Source: <https://ffmpeg.org>.

## 7-Zip (`7zr.exe`) — LGPL-2.1-or-later, with the unRAR restriction

A standalone `7zr.exe` is bundled in this repository at
`src-tauri/windows/7zr.exe` and shipped inside the installer, where it unpacks
the mpv archive during setup. Source: <https://www.7-zip.org>.

## streamlink — BSD-2-Clause

Streamlink is **not** redistributed by this project. The installer downloads the
official Windows build from
<https://github.com/streamlink/windows-builds/releases> at install time, and
verifies it against a pinned SHA256 digest before extracting it.

## Application dependencies

The Rust crates (Tauri, `reqwest`, `tokio`, `twitch-irc`, `zip`, `keyring`,
`sha2` and the rest) and the npm packages (React, Vite, Tailwind, Zustand,
lucide-react and the rest) are each covered by their own licenses, most of them
MIT or Apache-2.0. The complete, exact set is pinned in
[`src-tauri/Cargo.lock`](src-tauri/Cargo.lock) and
[`package-lock.json`](package-lock.json).

## Twitch data, emotes and badges

Stream metadata, chat messages, subscriber badges, and the official emote
images are the property of Twitch Interactive, Inc. and of the emote artists
who created them. Third-party emotes come from
[7TV](https://7tv.app), [BetterTTV](https://betterttv.com) and
[FrankerFaceZ](https://www.frankerfacez.com) and remain theirs. None of this
content is bundled with Twitchless — it is fetched live from each provider's
public API at runtime.

## Trademarks

Twitch is a trademark of Twitch Interactive, Inc. Twitchless is an unofficial,
independent client. It is not affiliated with, endorsed by, or sponsored by
Twitch Interactive, and it uses the Twitch name only to describe what it
connects to.
