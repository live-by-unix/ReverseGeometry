# Architecture

ReverseGeometry is a [Tauri 2](https://tauri.app) application: a Rust backend
owns all privileged operations (filesystem, Steam, network, credentials) and a
React + TypeScript frontend renders the UI. The frontend never touches the
filesystem or credentials directly; it calls typed `#[tauri::command]` functions.

## Repository layout

```
src-tauri/
  src/
    main.rs            binary entry
    lib.rs             app setup, DB init, auto-backup scheduler, handler registry
    error.rs           AppError (thiserror) -> serialized strings for the UI
    util.rs            paths, sha256, atomic writes, safe path joins
    vdf.rs             Steam KeyValues (VDF) parser/writer + tests
    db.rs              SQLite schema, versioned migrations, settings KV
    state/commands.rs  AppState + all Tauri commands
    steam.rs           Steam/library/process detection, game launch, localconfig
    game.rs            GD info: version detection, save dirs, Geode version
    geode.rs           Geode index API client + installed-mod scanning (.geode zips)
    mods.rs            install/update/enable/disable/uninstall, compat checks
    saves.rs           .rgbackup create/verify/restore/import/export
    gdsave.rs          GD savefile decode (XOR 0x0B -> b64 -> gzip -> plist XML)
    achievements_data.rs  static achievement definitions (GD Docs + gdlib)
    boomlings.rs       Boomlings client (loginGJAccount/sync/backup endpoints)
    proton.rs          compat tool discovery + localconfig tool selection
    security.rs        OS keychain credential storage with file fallback
    settings.rs        typed settings persisted in SQLite
src/                   React frontend
  context.tsx          app state (settings, status, toasts, navigation)
  services/api.ts      typed invoke() wrappers mirroring backend commands
  components/          Sidebar, Toasts, ui primitives (Card, Badge, Button…)
  pages/               Home, Geode, Mods, Achievements, Saves, Boomlings,
                       Appearance, Settings
```

## Data flow

1. `get_status` resolves Steam → libraries → appmanifest → GD dir → Geode
   logs/version → mods count → backups count. The UI polls this on navigation.
2. Mod operations always check `GeometryDash` isn't running before touching
   `geode/mods`, download to a temp file, verify the index SHA-256, keep a
   `.rgbackup` of any replaced file, then rename into place.
3. Backups are ZIP archives (`zip` crate) containing `manifest.json` +
   `files/<name>` entries with per-file SHA-256. Restore verifies every
   checksum before writing, and the command layer snapshots current saves
   into a `pre-restore` backup first.
4. Boomlings credentials: password -> `gjp2` (SHA-1 of password+salt) per
   request; the password itself is stored only via `keyring` (OS credential
   store) with a documented 0600-file fallback.

## Security model

- Tauri capabilities whitelist only dialog/opener/window/event permissions.
- CSP restricts connect-src to the Geode index, Boomlings, and GitHub APIs.
- All archive paths are validated (`safe_join` rejects `..` and absolute
  paths); backups cap file count/size.
- No shell execution from user input; Steam launch uses `steam://` URIs.
- Diagnostics export excludes credentials by construction.

## Database

SQLite via SQLx at `<data_dir>/reversegeometry.db`. Migrations are
append-only SQL applied inside transactions with a `schema_meta` version row.
Passwords/tokens are never stored in SQLite (`accounts.secret_ref` only
points at the OS keychain).

## Known limitations

- GD version is read from the newest Geode loader log (the game binary does
  not expose a plain version string). Without Geode, the UI falls back to the
  Steam `buildid`.
- Steam achievement unlock state is not readable outside the Steam client;
  the Achievements page shows GD's own `reportedAchievements` progress from
  the save file instead.
- Boomlings endpoints are undocumented; see docs/BOOMLINGS.md.
