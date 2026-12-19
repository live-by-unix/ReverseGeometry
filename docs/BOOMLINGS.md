# Boomlings account integration

ReverseGeometry implements the same Boomlings/GD-account endpoints the game
client uses. These endpoints are **not an official public API** — they are
community-documented (GD Docs / gdlib). Behavior may change without notice.

## Endpoints

Base: `https://www.boomlings.com/database/`

- `loginGJAccount.php` — login; returns account info + session token.
- `syncGJAccountNew.php` — fetch the account save blob.
- `backupGJAccountNew.php` — upload a save blob.
- `getAccountURL.php` — resolves the account server (robtopgames.org).

Requests are POST `application/x-www-form-urlencoded`, must use the `www.`
subdomain, and send an empty User-Agent (Cloudflare blocks non-empty UAs on
these endpoints).

## Authentication

- Password is hashed client-side as `gjp2 = SHA1(password + salt)` with salt
  `mI29fmAnxgTs`; secrets `Wmfv3899gc9` (account) / `Wmfd2893gb7` (common).
- The raw password is never sent. It is stored **only** in the OS credential
  store (keyring) — see security.rs. SQLite stores just the account metadata.

## Features

- Login / logout (logout deletes the stored credential).
- Display username, account ID, and connection status.
- Download account save → decoded stats + raw blob for backup.
- Upload save → sends the gzip blob inside the urlencoded body (raw bytes,
  `;`-separated fields, per the observed protocol).

## Limitations

- Undocumented endpoints; failures surface the server's numeric error codes.
- Account-save sync is independent of Steam Cloud sync — both can coexist
  and may overwrite each other, same as the game's own behavior.
- No official SLA or stability guarantee.
