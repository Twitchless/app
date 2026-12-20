# Contributing

Thanks for helping improve Twitchless.

## Development

Requirements are listed in [README.md](README.md#building-from-source). Use Windows 10 or 11 x64.

```bash
npm install
npm run tauri dev
npm run typecheck
```

Before opening a pull request:

- Run `npm run typecheck`.
- Run `npm run strip-comments` if you changed files in `src/` or `src-tauri/src/`. The project does not keep comments in source files.
- Keep build output, logs, and local settings out of the commit.

## Bug reports

Include:

- Windows version and Twitchless version.
- Steps to reproduce the issue.
- What you expected and what happened.
- Relevant lines from `%APPDATA%\twitchless\twitchless.log`, if available.

Remove personal data first. Do not post Twitch tokens, the auth-token value, cookies, full log files, or screenshots with your account name.

## Pull requests

Keep changes focused. Explain what changed and why. Do not add comments to `src/` or `src-tauri/src/`.
