# Building

## Prerequisites

- Rust stable (1.77+), Node.js 20+, npm
- Linux only: GTK3 + WebKitGTK development libraries
  (`libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev` on Debian/Ubuntu,
  or `brew install gtk+3 webkitgtk libsoup`).

### Homebrew-provided libraries (no sudo)

If system packages can't be installed, Homebrew works. Point pkg-config at
the brew prefix:

```bash
export PKG_CONFIG_PATH="$HOME/.linuxbrew/lib/pkgconfig"
export LD_LIBRARY_PATH="$HOME/.linuxbrew/lib"
```

On older glibc systems brew's `libdbus-1` may require newer glibc symbols;
if linking fails with `__isoc23_*` undefined references, create a pkg-config
override that points `dbus-1` at the system library (see `rg-pc/dbus-1.pc`
pattern: same file with `prefix=/usr` and `libdir=/usr/lib/x86_64-linux-gnu`).

## Frontend + backend dev build

```bash
npm install
npm run tauri dev
```

## Production bundle

```bash
npm run tauri build
```

Outputs land in `src-tauri/target/release/bundle/`:

- Windows: NSIS installer, MSI (WiX), portable exe
- macOS: `.app` + `.dmg`
- Linux: AppImage, `.deb`, `.rpm`

## Checks

```bash
npx tsc -b        # typecheck
npx vitest run    # frontend tests
npx eslint .      # lint
cargo fmt --check # rustfmt
cargo clippy      # lints
cargo test        # rust tests (src-tauri/)
npm run build     # frontend production build
```

## Releases

CI builds all platforms on `v*` tags and publishes artifacts + SHA-256
checksums to GitHub Releases. See `.github/workflows/`.
