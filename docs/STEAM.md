# Steam integration

ReverseGeometry detects Steam installations and uses only legitimate,
user-facing mechanisms.

## Detection

- Default paths: Windows `%ProgramFiles(x86)%\Steam`, `%ProgramFiles%\Steam`;
  macOS `~/Library/Application Support/Steam`; Linux `~/.steam/steam`,
  `~/.local/share/Steam`, `~/.var/app/com.valvesoftware.Steam/...` (Flatpak),
  plus Steam Deck paths.
- All `steamapps/libraryfolders.vdf` folders are scanned for appmanifest
  `322170` entries.
- Running state is detected via process inspection (`steam`,
  `GeometryDash` / `GeometryDash.exe`); on Linux the Proton-wrapped process
  name may appear as `GeometryDash.exe`.

## Launch

Launch uses `steam://rungameid/322170` (or platform equivalent). Steam handles
authentication, licensing, Proton, and updates — RG never bypasses Steam.

## Game version

The GD binary has no plain-text version resource. RG reads the newest Geode
loader log (`geode/logs/`) which records the game version on every launch,
and falls back to the appmanifest `buildid` when Geode is absent.

## Local data used

- `userdata/<steamid>/config/localconfig.vdf` — per-game Proton tool
  selection (write is scoped to appid 322170 only).
- `compatdata/322170/pfx/drive_c/users/steamuser/AppData/Local/GeometryDash/`
  — save files under Proton prefixes.

## Limitations

Steam achievement unlock states are not exposed to third-party apps. The
Achievements page therefore shows GD's own achievement progress stored in
the local save file (`reportedAchievements`), not Steam achievement state.
