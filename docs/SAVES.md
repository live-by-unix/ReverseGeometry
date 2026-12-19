# Save management

## Where saves live

| Platform | Path |
| --- | --- |
| Windows | `%LOCALAPPDATA%\GeometryDash\` |
| macOS | `~/Library/Application Support/GeometryDash/` |
| Linux (native) | `~/.local/share/GeometryDash/` |
| Linux (Proton) | `<steam>/steamapps/compatdata/322170/pfx/drive_c/users/steamuser/AppData/Local/GeometryDash/` |

Key files: `CCGameManager.dat` (profile, progress, `reportedAchievements`),
`CCLocalLevels.dat` (local levels), plus `geode/` per-mod save data.

## `.rgbackup` format

A ZIP archive containing:

- `manifest.json` — format version, creation time, RG version, detected GD
  version, OS, and per-file `{path, size, sha256}` entries.
- `files/<name>` — raw file contents.

Restore validates every checksum and rejects path traversal, absolute paths,
and oversized archives before writing anything.

## Operations

- **Create backup** — snapshot of `CCGameManager.dat` + `CCLocalLevels.dat`
  (and optionally `geode/` saves) into the backups directory.
- **Restore** — verifies the archive, automatically creates a `pre-restore`
  snapshot of current saves, then restores. Requires confirmation in the UI.
- **Import/Export** — `.rgbackup` files can be moved between machines.
- **Auto backup** — optional schedule (Settings → Saves) runs a backup when
  the app detects the game has exited, throttled to once per interval.

## GD save decoding

`CCGameManager.dat` is GD's own encoding: XOR each byte with `0x0B`,
URL-safe-base64 decode, gunzip → Apple plist XML. RG implements this decode
(`gdsave.rs`) to display profile stats and achievement progress. It is
read-only — RG never writes decoded save contents back in this format.

## Steam Cloud / Boomlings

RG backups are **local only**. Steam Cloud sync is handled by Steam itself;
account-level sync is the Boomlings feature (see docs/BOOMLINGS.md). The UI
labels each mechanism separately.
