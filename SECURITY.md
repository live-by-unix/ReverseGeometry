# Security Policy

## Reporting a vulnerability

Please do not open public issues for security vulnerabilities. Report them
privately to the repository maintainers via GitHub's private vulnerability
reporting (Security → Report a vulnerability) or by contacting the maintainers
directly.

## Scope

- Credential handling and storage
- Archive extraction (.rgbackup, .geode mod files)
- Filesystem path handling
- Network endpoints and TLS usage
- Tauri capability/CSP configuration

## Practices

See SECURITY.md-adjacent notes in [PRIVACY.md](PRIVACY.md) and
[ARCHITECTURE.md](ARCHITECTURE.md#security-model): OS credential storage,
archive path validation, checksums, atomic writes, CSP restrictions, and
least-privilege capabilities.
