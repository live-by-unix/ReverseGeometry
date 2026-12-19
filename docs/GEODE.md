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

- Downloads go to a temp file, the index-provided SHA-256 is verified, then
  the archive is moved into `geode/mods/` atomically.
- Enabled/disabled state is toggled via the `enabled` field in `mod.json`
  inside the archive (rewritten safely), matching Geode's own mechanism.
- Before changing files, RG refuses to proceed if `GeometryDash` is running.
- Replacing an existing mod keeps a copy under `geode/mods/.rg-backups/`.

## Limitations

- Index rate limits apply; RG does not cache aggressively.
- Mods requiring a newer GD/Geode than installed are shown but blocked.
- Geode itself is not installed/upgraded by RG (use the official installer).
