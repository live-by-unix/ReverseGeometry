//! Boomlings account integration.
//!
//! IMPORTANT: Boomlings has no official public API. This module implements
//! the same endpoints the Geometry Dash client itself uses, as documented by
//! the community-run GD Docs project (boomlings.dev). Protocol details can
//! change without notice; every call surfaces server error codes verbatim.
//!
//! Passwords are never stored — only used to compute `gjp2` per request and
//! kept in the OS credential store between sessions.

use crate::error::{AppError, AppResult};
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::io::{Read, Write};

const BOOMLINGS_BASE: &str = "https://www.boomlings.com";
const ACCOUNT_SECRET: &str = "Wmfv3899gc9";
const GJP_SALT: &str = "mI29fmAnxgTs";

#[derive(Debug, Clone, Serialize)]
pub struct AccountInfo {
    pub username: String,
    pub account_id: i64,
    pub player_id: i64,
    pub logged_in: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncResult {
    pub downloaded: bool,
    pub game_version: Option<String>,
    pub binary_version: Option<String>,
    pub message: String,
}

fn http() -> AppResult<reqwest::Client> {
    // GD Docs: requests must hit the `www.` subdomain with an empty
    // user-agent to pass Cloudflare.
    Ok(reqwest::Client::builder()
        .user_agent("")
        .timeout(std::time::Duration::from_secs(30))
        .build()?)
}

/// GJP2 = hex(SHA1(password + "mI29fmAnxgTs")).
fn gjp2(password: &str) -> String {
    let mut h = Sha1::new();
    h.update(password.as_bytes());
    h.update(GJP_SALT.as_bytes());
    format!("{:x}", h.finalize())
}

async fn post_form(url: &str, params: &[(&str, String)]) -> AppResult<String> {
    let owned: Vec<(String, Vec<u8>)> = params
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone().into_bytes()))
        .collect();
    post_form_bytes(url, &owned).await
}

async fn post_form_bytes(url: &str, params: &[(String, Vec<u8>)]) -> AppResult<String> {
    let body = params
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                k,
                v.iter()
                    .map(|b| match b {
                        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                            (*b as char).to_string()
                        }
                        _ => format!("%{b:02X}"),
                    })
                    .collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("&");
    let resp = http()?
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AppError::msg(format!(
            "Boomlings request failed: HTTP {}",
            resp.status()
        )));
    }
    Ok(resp.text().await?)
}

/// Resolve the account server (robtopgames.org) via getAccountURL.php.
async fn account_server() -> AppResult<String> {
    let text = post_form(&format!("{BOOMLINGS_BASE}/database/getAccountURL.php"), &[]).await?;
    let url = text.trim().trim_matches('"').to_string();
    if url.starts_with("https://") {
        Ok(url.trim_end_matches('/').to_string())
    } else {
        Err(AppError::msg(format!(
            "unexpected account URL response: {url}"
        )))
    }
}

fn map_login_error(code: &str) -> AppError {
    let msg = match code {
        "-1" => "generic server error".to_string(),
        "-8" => "password too short (minimum 6 characters)".to_string(),
        "-9" => "username too short (minimum 3 characters)".to_string(),
        "-10" => "account already linked to a different account".to_string(),
        "-11" => "incorrect username or password".to_string(),
        "-12" => "account has been disabled".to_string(),
        "-13" => "account is linked to a different Steam account".to_string(),
        other => return AppError::msg(format!("Boomlings login error {other}")),
    };
    AppError::msg(msg)
}

/// Log in. Returns (account_id, player_id). Password is used transiently.
pub async fn login(username: &str, password: &str) -> AppResult<(i64, i64)> {
    let text = post_form(
        &format!("{BOOMLINGS_BASE}/database/accounts/loginGJAccount.php"),
        &[
            ("udid", "rg-desktop".to_string()),
            ("userName", username.to_string()),
            ("gjp2", gjp2(password)),
            ("secret", ACCOUNT_SECRET.to_string()),
        ],
    )
    .await?;
    let body = text.trim();
    if let Some((acc, player)) = body.split_once(',') {
        if let (Ok(a), Ok(p)) = (acc.trim().parse::<i64>(), player.trim().parse::<i64>()) {
            return Ok((a, p));
        }
    }
    Err(map_login_error(body))
}

fn gunzip(data: &[u8]) -> AppResult<Vec<u8>> {
    let mut dec = flate2::read::GzDecoder::new(data);
    let mut out = Vec::new();
    dec.read_to_end(&mut out)?;
    Ok(out)
}

fn gzip(data: &[u8]) -> AppResult<Vec<u8>> {
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

/// Download the account save. Returns (game_manager_bytes, local_levels_bytes).
/// GD stores CCGameManager.dat + CCLocalLevels.dat on the server as gzip;
/// the sync response carries them base64-ish separated by ';'.
pub async fn download_save(
    account_id: i64,
    player_id: i64,
    password: &str,
) -> AppResult<(Vec<u8>, Vec<u8>, String)> {
    let server = account_server().await?;
    let text = post_form(
        &format!("{server}/database/accounts/syncGJAccountNew.php"),
        &[
            ("accountID", account_id.to_string()),
            ("gjp2", gjp2(password)),
            ("secret", ACCOUNT_SECRET.to_string()),
            ("gameVersion", "22".to_string()),
            ("binaryVersion", "51".to_string()),
        ],
    )
    .await?;
    let body = text.trim();
    if body.starts_with('-') {
        return Err(AppError::msg(format!("Boomlings sync failed: code {body}")));
    }
    // saveData itself contains ';' separating the two gzipped blobs.
    let parts: Vec<&str> = body.split(';').collect();
    if parts.len() < 6 {
        return Err(AppError::msg("unexpected sync response format"));
    }
    let gm = b64url_decode(parts[0])?;
    let ll = b64url_decode(parts[1])?;
    let gm = gunzip(&gm)?;
    let ll = gunzip(&ll)?;
    let meta = format!(
        "gameVersion={} binaryVersion={}",
        parts.get(2).copied().unwrap_or("?"),
        parts.get(3).copied().unwrap_or("?")
    );
    let _ = player_id;
    Ok((gm, ll, meta))
}

/// Upload the account save. `gm`/`ll` are raw .dat contents.
pub async fn upload_save(
    account_id: i64,
    password: &str,
    gm: &[u8],
    ll: &[u8],
) -> AppResult<String> {
    let server = account_server().await?;
    let gm_gz = gzip(gm)?;
    let ll_gz = gzip(ll)?;
    // The client sends raw gzip bytes inside the urlencoded body.
    let mut save = gm_gz;
    save.push(b';');
    save.extend_from_slice(&ll_gz);
    let params: Vec<(String, Vec<u8>)> = vec![
        ("accountID".into(), account_id.to_string().into_bytes()),
        ("gjp2".into(), gjp2(password).into_bytes()),
        ("gameVersion".into(), b"22".to_vec()),
        ("binaryVersion".into(), b"51".to_vec()),
        ("udid".into(), b"rg-desktop".to_vec()),
        ("saveData".into(), save),
        ("secret".into(), ACCOUNT_SECRET.as_bytes().to_vec()),
    ];
    let text = post_form_bytes(
        &format!("{server}/database/accounts/backupGJAccountNew.php"),
        &params,
    )
    .await?;
    let body = text.trim();
    if body == "1" {
        Ok("save uploaded".to_string())
    } else {
        Err(AppError::msg(format!("Boomlings backup failed: {body}")))
    }
}

fn b64url_decode(s: &str) -> AppResult<Vec<u8>> {
    // GD uses URL-safe base64 with random padding chars stripped; the first
    // and last 20 chars of some fields are random noise — for saveData the
    // whole field is the payload.
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '=')
        .collect();
    let std_alphabet = cleaned.replace('-', "+").replace('_', "/");
    // add padding
    let pad = (4 - std_alphabet.len() % 4) % 4;
    let padded = format!("{std_alphabet}{}", "=".repeat(pad));
    base64_decode(&padded)
}

fn base64_decode(s: &str) -> AppResult<Vec<u8>> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc = 0u32;
    let mut nbits = 0u32;
    for &b in s.as_bytes() {
        if b == b'=' {
            break;
        }
        let val = TABLE.iter().position(|&t| t == b);
        let Some(val) = val else { continue };
        acc = (acc << 6) | val as u32;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
    Ok(out)
}
