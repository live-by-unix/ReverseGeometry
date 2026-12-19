//! Real-environment smoke test — run manually with:
//!   cargo test --test real_env -- --ignored --nocapture
//! Requires an actual Steam + Geometry Dash install. Never modifies files.

use reversegeometry_lib::{game, gdsave, geode, proton, saves, steam};
use std::path::Path;

#[test]
#[ignore = "requires a real Steam/GD installation"]
fn detects_real_installation() {
    let steam = steam::detect_steam().expect("Steam not detected");
    println!(
        "steam root: {} ({})",
        steam.root.display(),
        steam.client_type
    );
    assert!(steam.root.is_dir());

    let install = steam::find_geometry_dash(&steam.root)
        .expect("manifest scan failed")
        .expect("Geometry Dash not found");
    println!(
        "GD dir: {} buildid={:?}",
        install.game_dir.display(),
        install.build_id
    );
    assert!(install.game_dir.is_dir());

    let info = game::game_info(&install, &steam.root).expect("game_info failed");
    println!(
        "gd_version={:?} geode={:?} running={}",
        info.gd_version, info.geode_version, info.running
    );

    // Save dir detection (Proton prefix on Linux).
    let dirs = game::save_dir_candidates(&steam.root, &install);
    println!("save dir candidates: {:?}", dirs);
    let save_dir = dirs.iter().find(|d| d.is_dir()).expect("no save dir found");
    let files = game::collect_save_files(save_dir);
    println!("save files: {:?}", files);
    assert!(!files.is_empty());

    // Decrypt CCGameManager.dat.
    let mgr = save_dir.join("CCGameManager.dat");
    if mgr.is_file() {
        let xml = gdsave::decrypt_save_file(&mgr).expect("decrypt failed");
        println!("decrypted {} bytes of save XML", xml.len());
        let parsed = gdsave::parse_game_manager(&mgr).expect("parse failed");
        println!(
            "profile: name={:?} uid={:?} account={:?} achievements={}/{}",
            parsed.profile.player_name,
            parsed.profile.player_user_id,
            parsed.profile.account_id,
            parsed.achievements_completed,
            parsed.achievements_total
        );
    }

    // Geode mods.
    let mods = geode::list_installed_mods(&install.game_dir).unwrap_or_default();
    println!("installed mods: {}", mods.len());
    for m in mods.iter().take(10) {
        println!("  {} v{} ({} bytes)", m.name, m.version, m.size_bytes);
    }

    // Loader enabled-state file resolution (same logic as commands).
    let saved = dirs
        .iter()
        .map(|d| geode::loader_saved_json(d))
        .find(|p| p.is_file());
    match saved {
        Some(p) => {
            let map = geode::loader_enabled_map(&p);
            let disabled: Vec<_> = map
                .iter()
                .filter(|(_, v)| !**v)
                .map(|(k, _)| k.clone())
                .collect();
            println!(
                "loader state: {} ({} disabled)",
                p.display(),
                disabled.len()
            );
            for d in disabled.iter().take(10) {
                println!("  disabled: {d}");
            }
        }
        None => println!("loader saved.json not found under save dirs"),
    }

    // Proton tools (Linux).
    #[cfg(target_os = "linux")]
    {
        let selected = proton::selected_tool(&steam.root);
        println!("selected proton tool: {:?}", selected);
        let tools = proton::list_tools(&steam.root, selected.as_deref());
        for t in tools.iter().take(10) {
            println!(
                "  tool: {} ({}) [{}]",
                t.name,
                t.version.as_deref().unwrap_or("?"),
                t.source
            );
        }
    }

    // Create + verify a backup in a temp dir (read-only w.r.t. real saves).
    let tmp = tempfile::tempdir().unwrap();
    let pairs: Vec<(std::path::PathBuf, String)> = files
        .iter()
        .map(|p| {
            (
                p.clone(),
                p.file_name().unwrap().to_string_lossy().to_string(),
            )
        })
        .collect();
    let bk = tmp.path().join("smoke.rgbackup");
    let manifest = saves::create_backup(&bk, &pairs, info.gd_version.as_deref()).unwrap();
    let verified = saves::verify_backup(&bk).unwrap();
    assert_eq!(manifest.files.len(), verified.files.len());
    println!("backup verified: {} files", verified.files.len());
    let _ = Path::new(&bk);
}

#[tokio::test]
#[ignore = "hits the live Geode index"]
async fn geode_index_lists_and_fetches_mods() {
    let page = geode::list_mods(None, false, 1)
        .await
        .expect("index list failed");
    println!("index total: {:?}, page: {}", page.total, page.mods.len());
    assert!(!page.mods.is_empty());
    for m in page.mods.iter().take(5) {
        assert!(!m.name.is_empty(), "mod {} missing name", m.id);
        println!(
            "  {} ({}) v{}",
            m.name,
            m.id,
            m.versions
                .first()
                .map(|v| v.version.as_str())
                .unwrap_or("?")
        );
    }

    // Full version history + dependencies for one mod.
    let m = geode::get_mod(&page.mods[0].id)
        .await
        .expect("get_mod failed");
    println!("{} versions: {}", m.id, m.versions.len());
    assert!(!m.versions.is_empty());
}
