# Changelog

All notable changes to ReverseGeometry are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [1.0.0] - Unreleased

### Added
- Initial release: Steam detection and GD launch, Geode mod index browsing
  and management, save backup/restore (.rgbackup), achievements view,
  Boomlings account sync, Proton management on Linux, appearance and
  settings pages.

## [1.0.1] - 2026-12-19

### Fixed
- Linux game launch now goes through the detected Steam installation
  (`steam.sh`/`steam`/Flatpak) instead of relying on `xdg-open` URI-handler
  registration, which silently did nothing on systems without a handler.

## [1.0.2] - 2026-12-19

### Fixed
- Geode index integration: the index stores mod name/description on version
  objects rather than the mod itself; all mods previously failed to parse, so
  the browser appeared empty. Names are now backfilled and versions without
  download links are dropped.
- Index pagination uses the API's 1-based `page` parameter (`offset` is
  ignored by the API); mod detail pages now load the full version history.
- GD compatibility checks now understand the index's platform-keyed `gd`
  requirements (`win`, `mac-arm`, `mac-intel`) instead of only `win`/`mac`.

### Added
- Mod installs select the newest *compatible* accepted version automatically.
- Missing index dependencies are resolved and installed recursively.
- `update_mod` is a no-op when the installed version is already current.

## [1.0.3] - 2026-12-19

### Fixed
- Mod enable/disable now writes Geode's real loader state
  (`should-load-<id>` in `geode.loader/saved.json`) instead of renaming
  `.geode` files, which Geode ignores. Installed mods report their true
  enabled state; uninstalling cleans up loader keys.
- Featured filter is applied server-side (`featured=true`) instead of only
  filtering the current page of results.
- Update checks use the lightweight mod endpoint (full version history only
  fetched when needed), making the installed-mods page much faster.

### Added
- Geode browser overhaul: debounced search, total mod count, tag chips,
  installed-version badges, About/Changelog tabs, scrollable full version
  history with per-version requirements and install buttons, clickable
  dependency chips, and community links.
- Mods page: enabled/disabled badges driven by real loader state and a
  shortcut to the mod index.
- Auto-installed dependencies are marked enabled in the loader state so
  dependents actually load.

## [1.0.4] - 2026-12-19

### Fixed
- Status/update checks now query the Geode index concurrently instead of
  sequentially, removing multi-second stalls on the Home and Mods pages.
- Mod install temp filenames are unique per mod; mod ids are sanitized
  before use in filesystem paths.
