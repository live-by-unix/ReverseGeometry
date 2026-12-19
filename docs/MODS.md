# Mods

The Mods page lists every mod in `geode/mods/`, parsed from each `.geode`
archive's `mod.json`. Columns: name, author(s), version, enabled state,
update availability, and compatibility warnings.

## Operations

| Action | Behavior |
| --- | --- |
| Install | Download from index → verify SHA-256 → place `.geode` in `geode/mods/` |
| Update | Same path; picks newest compatible version; existing file kept as `.rgbackup` |
| Enable/Disable | Writes `should-load-<id>` in Geode's `saved.json` loader state |
| Uninstall | Removes the `.geode` archive and its loader state after confirmation |

All mutations check that Geometry Dash is not running first.

## Dependencies

Index metadata lists required mods. RG resolves missing dependencies
recursively at install time, installing the newest compatible version of each
and re-enabling any that were previously disabled.

## Compatibility

`gd` requirement is compared to the detected GD version (from the newest
Geode log), `geode` requirement to the detected Geode version. Version
matching follows Geode's semver-ish rules (major.minor.patch, `x` wildcards).
