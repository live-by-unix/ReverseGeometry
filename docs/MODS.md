# Mods

The Mods page lists every mod in `geode/mods/`, parsed from each `.geode`
archive's `mod.json`. Columns: name, author(s), version, enabled state,
update availability, and compatibility warnings.

## Operations

| Action | Behavior |
| --- | --- |
| Install | Download from index → verify SHA-256 → extract to `geode/mods/` |
| Update | Same path; existing file preserved in `.rg-backups/` |
| Enable/Disable | Rewrites `enabled` in `mod.json` |
| Uninstall | Removes the `.geode` archive after confirmation |

All mutations check that Geometry Dash is not running first.

## Dependencies

Index metadata lists required mods. RG warns when a dependency is missing
and offers to install it; it does not auto-resolve transitive deps beyond
one level (documented limitation).

## Compatibility

`gd` requirement is compared to the detected GD version (from the newest
Geode log), `geode` requirement to the detected Geode version. Version
matching follows Geode's semver-ish rules (major.minor.patch, `x` wildcards).
