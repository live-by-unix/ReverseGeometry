# Geode integration

ReverseGeometry uses the official Geode mod index (`api.geode-sdk.org`) —
the same index the Geode loader uses — and never scrapes third-party mirrors.

## Detection

- Geode loader lives in the GD directory (Windows/Linux native) or inside
  the Proton prefix `geode/` folder for Steam Play installs.
- Version is read from `geode/geode.dll` metadata or the loader log.
- Installed mods are enumerated by scanning `geode/mods/*.geode` archives and
  reading each `mod.json` (name, id, version, authors, description, `gd`
  and `geode` version requirements).

## Browsing

The Geode page lists index mods with search and sorting. Mod detail views
show description, authors, versions, dependencies, and tags. Every listing
is tagged with its index version; compatibility is computed locally against
the detected GD/Geode versions — RG only claims compatibility when the
index metadata supports it (missing requirements are shown as "unknown",
not "compatible").

## Installing / updating / enabling

- The index (`api.geode-sdk.org/v1`) is queried for mods, versions,
  dependencies and compatibility metadata. The API paginates with a 1-based
  `page` parameter (10 items per page).
- Downloads go to a temp file, the index-provided SHA-256 is verified, then
  the `.geode` archive is moved into `geode/mods/` atomically. Geode loads
  `.geode` packages directly; RG also clears the matching `geode/unzipped/`
  cache entry so the new version is picked up.
- Enabled/disabled state is stored the way Geode itself stores it: the
  `should-load-<modid>` flag inside `geode/mods/geode.loader/saved.json` in
  the game's config directory (alongside the save files, e.g. inside the
  Proton prefix on Linux). RG edits that JSON atomically and preserves all
  other keys.
- Missing index dependencies are resolved recursively (newest compatible
  version each) and auto-installed; dependencies that were previously
  disabled are re-enabled so dependents load correctly.
- When no version is requested, RG picks the newest *accepted* version that
  is compatible with the detected GD and Geode versions.
- Before changing files, RG refuses to proceed if `GeometryDash` is running.
- Replacing an existing mod keeps a copy next to it as `<mod>.geode.rgbackup`.
- Uninstalling a mod also removes its `should-load`/`is-pinned` keys from the
  loader state.

## Limitations

- Index rate limits apply; RG does not cache aggressively.
- Mods requiring a newer GD/Geode than installed fall back to the newest
  accepted version and are blocked with a precise compatibility error.
- Geode itself is not installed/upgraded by RG (use the official installer).
