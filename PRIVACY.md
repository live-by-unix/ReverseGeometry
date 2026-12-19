# Privacy

ReverseGeometry stores all data locally in the OS application-data directory
(`%APPDATA%` / `~/Library/Application Support` / `~/.local/share`).

## What is stored locally

- SQLite database: settings, backup records, operation history, account
  metadata (username, IDs — never passwords).
- `.rgbackup` archives you create.
- Credentials: Boomlings password is stored **only** in the OS credential
  store (Windows Credential Manager, macOS Keychain, or Linux Secret Service).
  If no secret service is available, a fallback file is written with `0600`
  permissions inside the app config dir — documented limitation.
- Diagnostics exports contain status/settings JSON and **never** include
  passwords, tokens, or the contents of save files.

## Network requests

- Geode mod index: `api.geode-sdk.org` (search/browse/download).
- Boomlings endpoints: `www.boomlings.com` / account server (only when you
  log in or sync saves).
- GitHub API: update checks and GE-Proton downloads.
- Steam launch uses the local `steam://` URI — no data leaves your machine.

No telemetry, no analytics, no accounts with ReverseGeometry itself.
