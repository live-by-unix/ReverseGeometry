# Proton management (Linux)

ReverseGeometry manages Steam Play compatibility tools for Geometry Dash only.

## Discovery

Scans each Steam library's `steamapps/common/` for directories matching
compatibility tool patterns:

- `Proton - Experimental`, `Proton - Experimental_*/`
- `Proton 10.0`, `Proton 9.0`, `Proton 8.0`, ... (Valve Proton releases)
- `GE-Proton*-*` (GloriousEggroll builds, incl. locally installed ones)

Each entry reports name, detected version, path, and whether it is currently
selected for appid 322170.

## Selection

The per-game compat tool lives in
`userdata/<steamid>/config/localconfig.vdf` under
`CompatToolMapping` → `{"322170" "<toolfolder>"}`. RG reads and writes only
the `322170` key — no other game's settings are touched. "Restore default"
removes the key so Steam picks its default.

Writes are atomic (temp file + rename) and Steam should be restarted if it
has the file open; RG warns accordingly.

## Installing GE-Proton

RG can install GE-Proton releases from the official GitHub repo
(`GloriousEggroll/proton-ge-custom`), downloading the release archive,
verifying SHA-256 where published, and extracting into
`steamapps/common/`. Valve Proton Experimental cannot be installed this way —
Steam owns it; RG links users to Steam's tools UI for that.

## Limitations

- Steam caches the compat-tool list; restart Steam after installing a new
  tool before it appears in the picker.
- Flatpak Steam writes inside its own `~/.var/app/...` prefix — handled via
  the same path logic, but tool installs still go through Steam's UI.
- Steam Deck desktop mode works identically (same config layout).
