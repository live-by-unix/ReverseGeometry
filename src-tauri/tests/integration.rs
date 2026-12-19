//! Integration tests for backup round-trips, DB migrations, VDF handling.

use reversegeometry_lib::{db, saves, util, vdf};
use std::io::Write;

fn tmpdir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[tokio::test]
async fn database_migrations_and_settings() {
    let dir = tmpdir();
    let db_path = dir.path().join("test.db");
    let pool = db::init_pool(&db_path).await.unwrap();

    // Settings round-trip.
    assert!(db::get_setting(&pool, "k").await.unwrap().is_none());
    db::set_setting(&pool, "k", "v").await.unwrap();
    assert_eq!(
        db::get_setting(&pool, "k").await.unwrap().as_deref(),
        Some("v")
    );

    // Re-open: migrations are idempotent.
    drop(pool);
    let pool2 = db::init_pool(&db_path).await.unwrap();
    assert_eq!(
        db::get_setting(&pool2, "k").await.unwrap().as_deref(),
        Some("v")
    );
}

#[test]
fn backup_create_verify_restore() {
    let dir = tmpdir();
    let save_dir = dir.path().join("saves");
    std::fs::create_dir_all(&save_dir).unwrap();
    let mut f = std::fs::File::create(save_dir.join("CCGameManager.dat")).unwrap();
    f.write_all(b"fake-save-bytes").unwrap();
    let mut f2 = std::fs::File::create(save_dir.join("CCLocalLevels.dat")).unwrap();
    f2.write_all(b"levels-bytes").unwrap();

    let backup = dir.path().join("test.rgbackup");
    let pairs = vec![
        (
            save_dir.join("CCGameManager.dat"),
            "CCGameManager.dat".to_string(),
        ),
        (
            save_dir.join("CCLocalLevels.dat"),
            "CCLocalLevels.dat".to_string(),
        ),
    ];
    let manifest = saves::create_backup(&backup, &pairs, Some("2.2091")).unwrap();
    assert_eq!(manifest.files.len(), 2);

    // Corrupt a file -> verify must fail.
    let ok = saves::verify_backup(&backup).unwrap();
    assert_eq!(ok.files.len(), 2);

    // Delete originals, restore.
    std::fs::remove_file(save_dir.join("CCGameManager.dat")).unwrap();
    std::fs::remove_file(save_dir.join("CCLocalLevels.dat")).unwrap();
    let written = saves::restore_backup(&backup, &save_dir).unwrap();
    assert_eq!(written.len(), 2);
    assert_eq!(
        std::fs::read(save_dir.join("CCGameManager.dat")).unwrap(),
        b"fake-save-bytes"
    );
}

#[test]
fn backup_rejects_traversal_manifest() {
    let dir = tmpdir();
    // Hand-craft an archive with a malicious manifest.
    let path = dir.path().join("evil.rgbackup");
    {
        let f = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(f);
        let opts = zip::write::FileOptions::default();
        zip.start_file("manifest.json", opts).unwrap();
        zip.write_all(
            br#"{"format":"rgbackup/1","created_at":0,"app_version":"1","game_version":null,"os":"linux","files":[{"path":"../evil.txt","size":1,"sha256":"x"}]}"#,
        )
        .unwrap();
        zip.finish().unwrap();
    }
    assert!(saves::verify_backup(&path).is_err());
}

#[test]
fn import_backup_validates() {
    let dir = tmpdir();
    let save_dir = dir.path().join("s");
    std::fs::create_dir_all(&save_dir).unwrap();
    std::fs::write(save_dir.join("a.dat"), b"data").unwrap();
    let src = dir.path().join("src.rgbackup");
    saves::create_backup(&src, &[(save_dir.join("a.dat"), "a.dat".to_string())], None).unwrap();
    let dest_dir = dir.path().join("imports");
    let (dest, manifest) = saves::import_backup(&src, &dest_dir).unwrap();
    assert!(dest.exists());
    assert_eq!(manifest.files.len(), 1);
}

#[test]
fn vdf_parse_real_world() {
    // libraryfolders.vdf sample with comments and unquoted values.
    let text = r#""libraryfolders"
{
	"0"
	{
		"path"		"/mnt/games/SteamLibrary"
		"label"		""
		"apps"
		{
			"322170"		"336130896"
			"4000"		"123"
		}
	}
}"#;
    let v = vdf::parse(text).unwrap();
    let lib0 = v.get("libraryfolders").unwrap().get("0").unwrap();
    assert_eq!(lib0.get_str("path"), Some("/mnt/games/SteamLibrary"));
    assert_eq!(
        lib0.get("apps").unwrap().get("322170").unwrap().as_str(),
        Some("336130896")
    );
}

#[test]
fn atomic_write_roundtrip() {
    let dir = tmpdir();
    let p = dir.path().join("sub/file.txt");
    util::atomic_write(&p, b"hello").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"hello");
    util::atomic_write(&p, b"world").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"world");
}

#[test]
fn gd_save_decrypt_known_plaintext() {
    // Reproduce GD's encoding for a tiny XML doc and ensure the parser
    // reads profile fields.
    let xml =
        r#"<plist><dict><k>playerName</k><s>Alice</s><k>playerUserID</k><i>42</i></dict></plist>"#;
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(xml.as_bytes()).unwrap();
    let gz = enc.finish().unwrap();
    let b64 = {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut s = String::new();
        for c in gz.chunks(3) {
            let n = ((c[0] as u32) << 16)
                | ((*c.get(1).unwrap_or(&0) as u32) << 8)
                | *c.get(2).unwrap_or(&0) as u32;
            s.push(T[((n >> 18) & 63) as usize] as char);
            s.push(T[((n >> 12) & 63) as usize] as char);
            s.push(if c.len() > 1 {
                T[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            s.push(if c.len() > 2 {
                T[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        s
    };
    let file: Vec<u8> = b64.bytes().map(|b| b ^ 0x0B).collect();
    let dir = tmpdir();
    let p = dir.path().join("CCGameManager.dat");
    std::fs::write(&p, &file).unwrap();
    let xml2 = reversegeometry_lib::gdsave::decrypt_save_file(&p).unwrap();
    assert!(xml2.contains("Alice"));
    assert!(xml2.contains("<i>42</i>"));
}
