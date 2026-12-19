# Contributing

1. Fork the repository and create a branch.
2. Run `npm install`, `cargo build` (see BUILDING.md).
3. Make your change; keep frontend/backend concerns separated (Rust owns
   privileged operations).
4. Run checks: `npx tsc -b`, `npx vitest run`, `npx eslint .`,
   `cargo fmt`, `cargo clippy`, `cargo test`, `npm run build`.
5. Open a pull request with a clear description.

## Guidelines

- No secrets, tokens, or user data in commits.
- No fabricated data or placeholder UI.
- Document user-facing behavior in the appropriate `docs/` file.
- Prefer small, reviewable changes.
