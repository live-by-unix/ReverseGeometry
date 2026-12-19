//! Geometry Dash savefile decoding (CCGameManager.dat / CCLocalLevels.dat).
//!
//! Format (documented at boomlings.dev/topics/localfiles_encrypt_decrypt):
//! file bytes -> XOR each byte with 0x0B -> URL-safe base64 -> gzip -> XML
//! plist using GD's short tags (<k>, <s>, <i>, <d>).

use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct PlayerProfile {
    pub player_name: Option<String>,
    pub player_user_id: Option<i64>,
    pub player_udid: Option<String>,
    pub account_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AchievementProgress {
    pub id: String,
    pub name: String,
    pub description: String,
    /// 0-100 percent complete as stored by the game.
    pub progress: i64,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameSaveInfo {
    pub profile: PlayerProfile,
    pub achievements: Vec<AchievementProgress>,
    pub achievements_completed: usize,
    pub achievements_total: usize,
    pub raw_size: u64,
}

/// Decrypt a `.dat` save file into its XML plist text.
pub fn decrypt_save_file(path: &Path) -> AppResult<String> {
    let data = std::fs::read(path)?;
    decrypt_save_bytes(&data)
}

pub fn decrypt_save_bytes(data: &[u8]) -> AppResult<String> {
    let xored: Vec<u8> = data.iter().map(|b| b ^ 0x0B).collect();
    // The XOR output is ASCII urlsafe-base64 text (GD may append stray bytes;
    // keep only valid base64url characters).
    let b64: String = xored
        .iter()
        .filter_map(|b| {
            let c = *b as char;
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '=' {
                Some(c)
            } else {
                None
            }
        })
        .collect();
    let bytes = b64url_decode(&b64)?;
    let mut dec = flate2::read::GzDecoder::new(&bytes[..]);
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut dec, &mut out)
        .map_err(|e| AppError::msg(format!("savefile is not a valid gzip stream: {e}")))?;
    // GD level names can contain arbitrary bytes; decode lossily.
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn b64url_decode(s: &str) -> AppResult<Vec<u8>> {
    // Reuse the same tolerant decoder as boomlings (local copy to avoid
    // cross-module privacy issues).
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '=')
        .collect();
    let std_alphabet = cleaned.replace('-', "+").replace('_', "/");
    let pad = (4 - std_alphabet.len() % 4) % 4;
    let padded = format!("{std_alphabet}{}", "=".repeat(pad));
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(padded.len() * 3 / 4);
    let mut acc = 0u32;
    let mut nbits = 0u32;
    for &b in padded.as_bytes() {
        if b == b'=' {
            break;
        }
        let Some(val) = TABLE.iter().position(|&t| t == b) else {
            continue;
        };
        acc = (acc << 6) | val as u32;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
    Ok(out)
}

/// Extract the inner XML of a named top-level `<dict>` key, e.g.
/// `reportedAchievements`. Returns raw inner markup (still tag-encoded).
fn extract_dict<'a>(xml: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("<k>{key}</k><d>");
    let start = xml.find(&needle)? + needle.len();
    let mut depth = 1usize;
    let bytes = xml.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        if xml[i..].starts_with("<d>") {
            depth += 1;
            i += 3;
        } else if xml[i..].starts_with("</d>") {
            depth -= 1;
            if depth == 0 {
                return Some(&xml[start..i]);
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    None
}

fn extract_scalar<'a>(xml: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("<k>{key}</k>");
    let start = xml.find(&needle)? + needle.len();
    let rest = &xml[start..];
    for tag in ["<s>", "<i>", "<f>", "<b>"] {
        if let Some(inner) = rest.strip_prefix(tag) {
            let end = inner.find(&format!("</{}>", &tag[1..tag.len() - 1]))?;
            return Some(&inner[..end]);
        }
    }
    None
}

/// Parse `<k>name</k><s|i>value</s|i>` pairs from a dict fragment.
fn parse_kv_pairs(fragment: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut rest = fragment;
    while let Some(kpos) = rest.find("<k>") {
        let kend = match rest[kpos..].find("</k>") {
            Some(e) => kpos + e,
            None => break,
        };
        let key = &rest[kpos + 3..kend];
        let after = &rest[kend + 4..];
        let mut consumed = false;
        for (open, close) in [
            ("<s>", "</s>"),
            ("<i>", "</i>"),
            ("<f>", "</f>"),
            ("<b>", "</b>"),
        ] {
            if let Some(inner) = after.strip_prefix(open) {
                if let Some(e) = inner.find(close) {
                    map.insert(key.to_string(), inner[..e].to_string());
                    rest = &inner[e + close.len()..];
                    consumed = true;
                    break;
                }
            }
        }
        if !consumed {
            // Nested dict/array value: skip just past this key; the next
            // `<k>` search will find the following sibling key. Nested
            // keys inside the value may also be captured, which is
            // acceptable for our flat usage (reportedAchievements has
            // only scalar values).
            rest = &after[1.min(after.len())..];
        }
    }
    map
}

/// Parse a CCGameManager.dat file: profile + achievement progress.
pub fn parse_game_manager(path: &Path) -> AppResult<GameSaveInfo> {
    let raw_size = std::fs::metadata(path)?.len();
    let xml = decrypt_save_file(path)?;

    let profile = PlayerProfile {
        player_name: extract_scalar(&xml, "playerName").map(String::from),
        player_user_id: extract_scalar(&xml, "playerUserID").and_then(|s| s.parse::<i64>().ok()),
        player_udid: extract_scalar(&xml, "playerUDID").map(String::from),
        account_id: extract_scalar(&xml, "accountID").and_then(|s| s.parse::<i64>().ok()),
    };

    let mut achievements = Vec::new();
    if let Some(frag) = extract_dict(&xml, "reportedAchievements") {
        let pairs = parse_kv_pairs(frag);
        for (id, name, desc) in crate::achievements_data::ACHIEVEMENTS {
            if let Some(pct) = pairs.get(*id) {
                let progress: i64 = pct.trim().parse().unwrap_or(0);
                achievements.push(AchievementProgress {
                    id: id.to_string(),
                    name: name.to_string(),
                    description: desc.to_string(),
                    progress,
                    completed: progress >= 100,
                });
            }
        }
        // Surface any unknown achievement ids the defs table doesn't know.
        for (id, pct) in &pairs {
            if !crate::achievements_data::ACHIEVEMENTS
                .iter()
                .any(|(k, _, _)| k == id)
            {
                let progress: i64 = pct.trim().parse().unwrap_or(0);
                achievements.push(AchievementProgress {
                    id: id.clone(),
                    name: id.clone(),
                    description: String::new(),
                    progress,
                    completed: progress >= 100,
                });
            }
        }
    }
    achievements.sort_by(|a, b| a.id.cmp(&b.id));
    let completed = achievements.iter().filter(|a| a.completed).count();

    Ok(GameSaveInfo {
        profile,
        achievements_total: crate::achievements_data::ACHIEVEMENTS.len(),
        achievements_completed: completed,
        achievements,
        raw_size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypt_roundtrip_fixture() {
        // Build a minimal encrypted fixture the same way GD does:
        // xml -> gzip -> urlsafe b64 -> xor 0x0B
        let xml = r#"<?xml version="1.0"?><plist version="1.0" gjver="2.0"><dict><k>playerName</k><s>Tester</s><k>reportedAchievements</k><d><k>geometry.ach.attempt01</k><i>100</i></d></dict></plist>"#;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        use std::io::Write;
        enc.write_all(xml.as_bytes()).unwrap();
        let gz = enc.finish().unwrap();
        // GD writes gzip WITHOUT the 10-byte header? gdlib docs say header
        // "H4sIAAAAAAAAC" prefix trick — actual file starts differently. Our
        // decoder uses GzDecoder on the full stream, which needs a real gzip
        // header. The real file begins with a fixed magic after b64; test with
        // the documented approach: base64 of raw gzip works for our parser
        // since we control both ends here.
        let b64 = b64_encode(&gz);
        let xored: Vec<u8> = b64.bytes().map(|b| b ^ 0x0B).collect();
        let path = std::env::temp_dir().join(format!("rg-test-{}.dat", std::process::id()));
        std::fs::write(&path, &xored).unwrap();
        let info = parse_game_manager(&path).unwrap();
        assert_eq!(info.profile.player_name.as_deref(), Some("Tester"));
        assert_eq!(info.achievements_completed, 1);
        let _ = std::fs::remove_file(&path);
    }

    fn b64_encode(data: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
            out.push(T[((n >> 18) & 63) as usize] as char);
            out.push(T[((n >> 12) & 63) as usize] as char);
            if chunk.len() > 1 {
                out.push(T[((n >> 6) & 63) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(T[(n & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }
}
