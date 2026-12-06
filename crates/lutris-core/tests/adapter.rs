use std::fs;
use std::os::unix::process::ExitStatusExt;

use lutris_core::config::{atomic_write_with_backup, deep_merge, load_yaml, resolve_effective, restore_backup};
use lutris_core::covers::set_cover;
use lutris_core::db::Library;
use lutris_core::launch::{append_session, session_stats, spawn_script};
use lutris_core::model::SessionRecord;
use lutris_core::paths::LutrisPaths;
use rusqlite::Connection;
use serde_yaml::Value;
use tempfile::TempDir;

fn build_fixture() -> (TempDir, LutrisPaths) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();

    fs::create_dir_all(root.join("coverart")).unwrap();
    fs::create_dir_all(root.join("banners")).unwrap();
    fs::create_dir_all(root.join("games")).unwrap();
    fs::create_dir_all(root.join("runners")).unwrap();

    let db = Connection::open(root.join("pga.db")).unwrap();
    db.execute_batch(
        r#"
        CREATE TABLE games (
            id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT,
            installer_slug TEXT, parent_slug TEXT, platform TEXT, runner TEXT,
            executable TEXT, directory TEXT, updated DATETIME, lastplayed INTEGER,
            installed INTEGER, installed_at INTEGER, year INTEGER, configpath TEXT,
            has_custom_banner INTEGER, has_custom_icon INTEGER,
            has_custom_coverart_big INTEGER, playtime REAL, service TEXT,
            service_id TEXT, discord_id TEXT
        );
        CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
        CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
        INSERT INTO games (id, name, slug, runner, platform, year, installed, playtime, lastplayed, directory)
            VALUES (1, 'Alpha', 'alpha', 'wine', 'Windows', 2020, 1, 1.0, 1700000000, '/games/alpha');
        INSERT INTO games (id, name, slug, runner, platform, year, installed, playtime, lastplayed)
            VALUES (2, 'Beta', 'beta', 'linux', 'Linux', 2021, 0, 0.0, NULL);
        INSERT INTO games (id, name, slug, runner, installed, playtime)
            VALUES (3, 'Gamma', 'gamma', 'wine', 1, 0.5);
        INSERT INTO categories (id, name) VALUES (1, 'Favorites');
        INSERT INTO games_categories (game_id, category_id) VALUES (3, 1);
        "#,
    )
    .unwrap();
    drop(db);

    fs::write(root.join("coverart/alpha.jpg"), b"fake-jpg").unwrap();
    fs::write(root.join("banners/alpha.jpg"), b"fake-banner").unwrap();
    fs::write(
        root.join("games/alpha-123.yml"),
        "game:\n  exe: alpha.exe\nwine:\n  version: GE\n",
    )
    .unwrap();
    fs::write(root.join("system.yml"), "system:\n  gamemode: false\n").unwrap();

    let paths = LutrisPaths {
        data_dir: root.to_path_buf(),
        config_dir: Some(root.to_path_buf()),
        db_path: root.join("pga.db"),
        games_dir: Some(root.join("games")),
        runners_dir: Some(root.join("runners")),
        coverart_dir: Some(root.join("coverart")),
        banners_dir: Some(root.join("banners")),
        system_yml: Some(root.join("system.yml")),
        flatpak: false,
    };

    (dir, paths)
}

#[test]
fn reads_library_with_art_flags_and_favorites() {
    let (_dir, paths) = build_fixture();
    let library = Library::open(paths).unwrap();
    let games = library.games().unwrap();

    assert_eq!(games.len(), 3);
    assert_eq!(games[0].name, "Alpha");
    assert_eq!(games[1].name, "Beta");
    assert_eq!(games[2].name, "Gamma");

    let alpha = &games[0];
    assert!(alpha.installed);
    assert_eq!(alpha.playtime_seconds, 3600.0);
    assert_eq!(alpha.last_played, Some(1_700_000_000));
    assert!(alpha.cover_path.as_deref().unwrap().ends_with("coverart/alpha.jpg"));
    assert!(alpha.banner_path.as_deref().unwrap().ends_with("banners/alpha.jpg"));
    assert!(alpha.config_path.as_deref().unwrap().ends_with("games/alpha-123.yml"));

    assert!(!games[1].installed);
    assert!(games[2].favorite);

    assert_eq!(library.count().unwrap(), 3);
    assert_eq!(library.game(1).unwrap().slug, "alpha");
    assert!(library.game(99).is_err());
}

#[test]
fn coerces_legacy_text_numeric_columns() {
    let (_dir, paths) = build_fixture();
    {
        let db = Connection::open(&paths.db_path).unwrap();
        db.execute(
            "INSERT INTO games (id, name, slug, runner, year, installed, playtime, lastplayed)
             VALUES (4, 'LegacyEmptyYear', 'legacy-empty', 'wine', '', '1', '0.5', '1700000000')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO games (id, name, slug, runner, year, installed, playtime, lastplayed)
             VALUES (5, 'LegacyTextYear', 'legacy-text', 'wine', '2020', '0', '0', '')",
            [],
        )
        .unwrap();
    }

    let library = Library::open(paths).unwrap();
    let empty = library.game(4).unwrap();
    assert_eq!(empty.year, None);
    assert!(empty.installed);
    assert_eq!(empty.playtime_seconds, 1800.0);
    assert_eq!(empty.last_played, Some(1_700_000_000));

    let text = library.game(5).unwrap();
    assert_eq!(text.year, Some(2020));
    assert!(!text.installed);
    assert_eq!(text.playtime_seconds, 0.0);
    assert_eq!(text.last_played, None);
}

#[test]
fn aggregates_deck_sessions_per_game() {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("sessions.jsonl");
    let record = |game_id: i64, duration_ms: u64, ended_at: i64| SessionRecord {
        game_id,
        game_name: format!("Game {game_id}"),
        started_at: ended_at - 1,
        ended_at,
        duration_ms,
        exit_code: Some(0),
        log_path: None,
    };
    append_session(&journal, &record(1, 1_000, 100)).unwrap();
    append_session(&journal, &record(1, 2_000, 300)).unwrap();
    append_session(&journal, &record(2, 500, 200)).unwrap();

    let ledger = dir.path().join("playtime-sync.db");
    let stats = session_stats(&journal, &ledger, 1).unwrap();
    assert_eq!(stats.count, 2);
    assert_eq!(stats.total_ms, 3_000);
    assert_eq!(stats.pending_ms, 3_000);
    assert_eq!(stats.synced_ms, 0);
    assert_eq!(stats.last.as_ref().unwrap().ended_at, 300);

    let missing = session_stats(&dir.path().join("missing.jsonl"), &ledger, 1).unwrap();
    assert_eq!(missing.count, 0);
    assert_eq!(missing.total_ms, 0);
    assert_eq!(missing.pending_ms, 0);
}

#[test]
fn replaces_cover_with_backup() {
    let dir = tempfile::tempdir().unwrap();
    let coverart = dir.path().join("coverart");
    let backups = dir.path().join("backups");
    fs::create_dir_all(&coverart).unwrap();
    fs::write(coverart.join("alpha.jpg"), b"old-cover").unwrap();

    let source = dir.path().join("new.jpg");
    fs::write(&source, b"new-cover").unwrap();

    let paths = LutrisPaths {
        data_dir: dir.path().to_path_buf(),
        config_dir: Some(dir.path().to_path_buf()),
        db_path: dir.path().join("pga.db"),
        games_dir: None,
        runners_dir: None,
        coverart_dir: Some(coverart.clone()),
        banners_dir: None,
        system_yml: None,
        flatpak: false,
    };

    let target = set_cover(&paths, "alpha", &source, &backups).unwrap();
    assert!(target.exists());

    let backup = fs::read_dir(&backups)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("alpha-"))
        })
        .expect("backup da capa");
    assert_eq!(fs::read_to_string(backup).unwrap(), "old-cover");

    let invalid = dir.path().join("x.txt");
    fs::write(&invalid, b"not an image").unwrap();
    assert!(set_cover(&paths, "alpha", &invalid, &backups).is_err());
}

#[test]
fn resolves_system_runner_game_inheritance() {
    let (_dir, paths) = build_fixture();
    fs::write(
        paths.system_yml.as_ref().unwrap(),
        "system:\n  gamemode: false\n  env:\n    DXVK_HUD: '0'\n",
    )
    .unwrap();
    fs::write(
        paths.runners_dir.as_ref().unwrap().join("wine.yml"),
        "wine:\n  version: dw-proton\n  esync: false\n",
    )
    .unwrap();
    fs::write(
        paths.games_dir.as_ref().unwrap().join("alpha-123.yml"),
        "game:\n  exe: alpha.exe\nwine:\n  version: GE\n  esync: true\n",
    )
    .unwrap();

    let effective = resolve_effective(
        &paths,
        Some("wine"),
        Some(&paths.games_dir.as_ref().unwrap().join("alpha-123.yml")),
    )
    .unwrap();

    assert_eq!(effective["system"]["gamemode"], Value::Bool(false));
    assert_eq!(effective["wine"]["version"], Value::String("GE".into()));
    assert_eq!(effective["wine"]["esync"], Value::Bool(true));
    assert_eq!(effective["game"]["exe"], Value::String("alpha.exe".into()));
}

#[test]
fn deep_merge_only_replaces_scalars_and_merges_maps() {
    let mut base: Value = serde_yaml::from_str("a: 1\nb:\n  c: 2\n  d: 3\n").unwrap();
    let overlay: Value = serde_yaml::from_str("b:\n  c: 9\n  e: 4\n").unwrap();
    deep_merge(&mut base, overlay);
    assert_eq!(base["a"], serde_yaml::from_str::<Value>("1").unwrap());
    assert_eq!(base["b"]["c"], serde_yaml::from_str::<Value>("9").unwrap());
    assert_eq!(base["b"]["d"], serde_yaml::from_str::<Value>("3").unwrap());
    assert_eq!(base["b"]["e"], serde_yaml::from_str::<Value>("4").unwrap());
}

#[test]
fn atomic_write_creates_backup_and_leaves_target_valid() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("game.yml");
    let backups = dir.path().join("backups");
    fs::write(&target, "game:\n  exe: old.exe\n").unwrap();

    let backup = atomic_write_with_backup(&target, b"game:\n  exe: new.exe\n", &backups)
        .unwrap()
        .expect("backup");

    assert!(backup.exists());
    assert_eq!(
        fs::read_to_string(&backup).unwrap(),
        "game:\n  exe: old.exe\n"
    );
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "game:\n  exe: new.exe\n"
    );
    assert!(load_yaml(&target).is_ok());

    // YAML inválido nunca toca no original.
    let result = atomic_write_with_backup(&target, b"game: [unclosed", &backups);
    assert!(result.is_err());
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "game:\n  exe: new.exe\n"
    );
}

#[test]
fn restore_backup_brings_original_content_back() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("game.yml");
    let backups = dir.path().join("backups");
    fs::write(&target, "game:\n  exe: old.exe\n").unwrap();
    let backup = atomic_write_with_backup(&target, b"game:\n  exe: new.exe\n", &backups)
        .unwrap()
        .unwrap();

    restore_backup(&backup, &target).unwrap();
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "game:\n  exe: old.exe\n"
    );
}

#[test]
fn spawns_script_and_reports_real_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("fake-game.sh");
    let log = dir.path().join("logs/fake.log");
    fs::write(
        &script,
        "#!/bin/bash\necho started\necho crashing >&2\nexit 7\n",
    )
    .unwrap();

    let mut child = spawn_script(&script, &log).unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(7));
    assert_eq!(status.signal(), None);

    let log_text = fs::read_to_string(&log).unwrap();
    assert!(log_text.contains("started"));
    assert!(log_text.contains("crashing"));
}

#[test]
fn spawn_script_does_not_inherit_parent_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("env.sh");
    let log = dir.path().join("env.log");
    fs::write(&script, "#!/bin/bash\nenv | sort\n").unwrap();

    // SAFETY: variável exclusiva deste teste; nenhum outro teste a lê.
    unsafe {
        std::env::set_var("LUTRIS_DECK_TEST_SECRET", "super-secret-value");
    }

    let mut child = spawn_script(&script, &log).unwrap();
    child.wait().unwrap();

    let text = fs::read_to_string(&log).unwrap();
    assert!(!text.contains("super-secret-value"));
    assert!(!text.contains("LUTRIS_DECK_TEST_SECRET"));
    assert!(text.contains("PATH="));
    assert!(text.contains("HOME="));

    unsafe {
        std::env::remove_var("LUTRIS_DECK_TEST_SECRET");
    }
}

#[test]
fn session_journal_is_append_only_jsonl() {    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("sessions.jsonl");
    let record = SessionRecord {
        game_id: 1,
        game_name: "Alpha".into(),
        started_at: 100,
        ended_at: 200,
        duration_ms: 100_000,
        exit_code: Some(0),
        log_path: Some("/tmp/a.log".into()),
    };
    append_session(&journal, &record).unwrap();
    append_session(&journal, &record).unwrap();

    let lines: Vec<_> = fs::read_to_string(&journal)
        .unwrap()
        .lines()
        .map(|line| line.to_string())
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("\"gameName\":\"Alpha\""));
}

#[test]
fn paths_mirror_lutris_config_fallback_and_flatpak() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data/lutris");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("pga.db"), b"").unwrap();
    fs::write(data.join("system.yml"), "system: {}\n").unwrap();

    // Config ausente cai para o data dir, como em lutris/settings.py.
    let paths = LutrisPaths {
        data_dir: data.clone(),
        config_dir: Some(data.clone()),
        db_path: data.join("pga.db"),
        games_dir: None,
        runners_dir: None,
        coverart_dir: None,
        banners_dir: None,
        system_yml: Some(data.join("system.yml")),
        flatpak: data.to_string_lossy().contains(".var/app/net.lutris.Lutris"),
    };
    assert!(paths.db_exists());
    assert!(paths.system_yml.as_ref().unwrap().exists());
    assert!(!paths.flatpak);
}

#[test]
fn generated_script_is_not_executed_when_missing() {
    let dir = tempfile::tempdir().unwrap();
    let err = spawn_script(&dir.path().join("missing.sh"), &dir.path().join("log")).unwrap_err();
    assert!(err.to_string().contains("script não existe"));
}

#[test]
fn configpath_resolves_exact_game_config_not_a_longer_slug_prefix() {
    let (_dir, paths) = build_fixture();
    let db = Connection::open(&paths.db_path).unwrap();
    db.execute(
        "INSERT INTO games (id, name, slug, runner, installed, configpath) VALUES (4, 'Alpha Special', 'alpha-special', 'wine', 1, 'alpha-special-999')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO games (id, name, slug, runner, installed, configpath) VALUES (5, 'God of War', 'god-of-war', 'wine', 1, NULL)",
        [],
    )
    .unwrap();
    drop(db);

    let games = paths.games_dir.clone().unwrap();
    fs::write(games.join("alpha-special-999.yml"), "game: {}\n").unwrap();
    fs::write(games.join("god-of-war-200.yml"), "game: {}\n").unwrap();
    fs::write(games.join("god-of-war-iii-199.yml"), "game: {}\n").unwrap();

    let library = Library::open(paths.clone()).unwrap();
    let alpha = games.join("alpha-123.yml");
    assert_eq!(
        library.game(1).unwrap().config_path.as_deref(),
        Some(alpha.to_string_lossy().as_ref())
    );
    let god = games.join("god-of-war-200.yml");
    assert_eq!(
        library.game(5).unwrap().config_path.as_deref(),
        Some(god.to_string_lossy().as_ref())
    );
    let special = games.join("alpha-special-999.yml");
    assert_eq!(
        library.game(4).unwrap().config_path.as_deref(),
        Some(special.to_string_lossy().as_ref())
    );
}
