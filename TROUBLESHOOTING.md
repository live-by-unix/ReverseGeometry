# Troubleshooting

## Steam / Geometry Dash not detected

- Confirm Steam is installed and has run at least once.
- If you use a custom Steam library location, ReverseGeometry scans every
  folder listed in `steamapps/libraryfolders.vdf`.
- Flatpak Steam: saves under
  `~/.var/app/com.valvesoftware.Steam/...` are handled; if detection fails,
  set the Steam path override in Settings → Paths.
- You can always override the GD directory manually in Settings → Paths.

## "Geometry Dash is running" errors

Close the game before installing/uninstalling mods or restoring saves. The
app refuses to modify `geode/mods` or save files while the game runs.

## Mod install fails compatibility check

The check compares the mod's `gd`/`geode` requirements (from the Geode index)
against the detected GD version (from the latest Geode log) and Geode version.
If your GD version shows as unknown, launch the game once with Geode so a log
is written, then rescan.

## Proton tool doesn't appear in Steam

Valve compatibility tools are cached by Steam. Restart Steam after installing
GE-Proton through ReverseGeometry. Selection is written to
`userdata/<id>/config/localconfig.vdf`; if Steam overwrites it, re-select in
ReverseGeometry.

## Boomlings login fails

- Endpoints are undocumented and may change; error codes are shown verbatim.
- Ensure your system clock is correct (TLS).
- If you use Steam Cloud, remember account-save sync is separate from Steam
  Cloud sync.

## Backups fail verification

A `.rgbackup` failing checksum means the file was modified after creation.
Do not restore it; create a fresh backup instead.

## Logs

Logs go to stderr (`RUST_LOG` env var controls verbosity, default `info`).
Diagnostics export (Settings → Updates & diagnostics) writes a JSON summary
without secrets.
