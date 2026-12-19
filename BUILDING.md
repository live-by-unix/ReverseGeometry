# Building

## Prerequisites

- Rust stable (1.77+), Node.js 20+, npm
- Linux only: GTK3 + WebKitGTK development libraries
  (`libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev` on Debian/Ubuntu,
  or `brew install gtk+3 webkitgtk libsoup`)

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
