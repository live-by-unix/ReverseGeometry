# Testing

## Frontend (vitest + testing-library)

```bash
npx vitest run
```

Covers app shell rendering, sidebar navigation, page switching, empty/error
states, and disabled states. The Tauri `invoke` layer is mocked; these are
component tests, not end-to-end tests.

## Rust (cargo test)

```bash
cd src-tauri && cargo test
```

Unit tests cover: VDF parsing/round-trip, SHA-256, path sanitization,
GD-version matching, mod version comparison, compatibility reports,
Proton tool discovery and localconfig selection (tempdir fixtures),
GD savefile decrypt/parse, settings.

Integration tests (`src-tauri/tests/integration.rs`) cover: SQLite migrations
and settings round-trip, backup create/verify/restore, malicious-manifest
rejection, backup import, real-world VDF fixtures, atomic writes.

## What is NOT covered automatically

- Real Steam/Geometry Dash installations are never touched by tests; all
  filesystem tests use tempdirs.
- Boomlings login and Geode index calls are live-network only; no automated
  test performs them.
- No GUI end-to-end suite ships yet; UI behavior is covered by component
  tests plus manual verification of `tauri dev`.
