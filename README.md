# ReverseGeometry (RG)

ReverseGeometry is a desktop companion application for **Geometry Dash** (Steam App ID `322170`).
It helps you manage your Geometry Dash installation, Geode mods, save backups,
achievements view, Boomlings account sync, and — on Linux — Proton compatibility
tools.

ReverseGeometry is an independent project. It is not a Geometry Dash remake,
not a launcher replacement, and not affiliated with RobTop Games, Valve, or the
Geode team.

## Features

- **Steam integration** — detects Steam, all library folders, the Geometry Dash
  install, and running processes. Launches the game through Steam.
- **Geode** — browses the official Geode mod index (api.geode-sdk.org), searches,
  filters, shows compatibility vs. your detected GD/Geode versions, installs,
  updates, enables/disables and removes mods.
- **Mods page** — installed mod list with versions, authors, update badges,
  and enable/disable toggles.
- **Achievements** — reads in-game achievement progress from your local
  `CCGameManager.dat` (GD's own save format; documented decoding).
- **Saves** — `.rgbackup` archives (manifest + SHA-256 checksums) with create,
  verify, restore (with automatic pre-restore snapshot), import/export,
  delete-with-confirmation, and optional automatic scheduling.
- **Boomlings account** — login/logout via the same endpoints the game client
  uses (documented by the community GD Docs project), plus account-save
  download/upload. Passwords live only in the OS credential store.
- **Proton (Linux)** — lists installed compatibility tools (Valve Proton,
  Proton Experimental, GE-Proton), installs GE-Proton from its official GitHub
  releases, and selects/restores the per-game compat tool in Steam config.
- **Appearance** — dark/light/system theme, accent color, compact sidebar,
  density, animations, reduced motion, startup page.
- **Settings** — paths override, backup scheduling, logging, update checks,
  diagnostics export (secret-free).

## Supported platforms

| Platform | Formats |
| --- | --- |
| Windows 10/11 x64 | NSIS installer, WiX/MSI, portable exe |
| macOS (Apple Silicon + Intel) | `.app` bundle, `.dmg` |
| Linux x86_64 | AppImage, `.deb`, `.rpm` |

## Building

See [BUILDING.md](BUILDING.md). Quick start:

```bash
npm install
npm run tauri dev      # development
npm run tauri build    # production bundles
```

## Documentation

- [Installation](INSTALLATION.md) · [Building](BUILDING.md) · [Testing](TESTING.md)
- [Architecture](ARCHITECTURE.md) · [Troubleshooting](TROUBLESHOOTING.md)
- [Privacy](PRIVACY.md) · [Security](SECURITY.md) · [Contributing](CONTRIBUTING.md)
- Integration notes: [Steam](docs/STEAM.md) · [Geode](docs/GEODE.md) ·
  [Mods](docs/MODS.md) · [Saves](docs/SAVES.md) · [Boomlings](docs/BOOMLINGS.md) ·
  [Proton](docs/PROTON.md) · [FAQ](docs/FAQ.md)

## License

BSD 3-Clause — see [LICENSE](LICENSE).
