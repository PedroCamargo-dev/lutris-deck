use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use lutris_core::error::LutrisError;
use lutris_core::paths::{LutrisPaths, is_valid_runner_slug};
use lutris_core::schema::{RunnerSchema, SchemaResponse};
use lutris_core::settings::{
    ConfigChange, ConfigEntry, ConfigLayers, ConfigLevel, ConfigScope, ConfigTarget, OptionDef,
    Origin, apply_changes, build_view, defaults_for, pick_defs, read_journal, read_layers,
    read_raw, resolve_target, save_raw, undo_last, with_config_lock,
};
use serde_json::{Value, json};
use serde_yaml::Mapping;

fn running_as_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn paths_at(root: &Path) -> LutrisPaths {
    LutrisPaths {
        data_dir: root.to_path_buf(),
        config_dir: None,
        db_path: root.join("pga.db"),
        games_dir: Some(root.join("games")),
        runners_dir: Some(root.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: None,
        flatpak: false,
    }
}

#[test]
fn config_root_prefers_config_dir_and_falls_back_to_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let mut paths = paths_at(dir.path());
    assert_eq!(paths.config_root(), dir.path());

    paths.config_dir = Some(dir.path().join("config"));
    assert_eq!(paths.config_root(), dir.path().join("config"));
}

#[test]
fn runner_target_resolves_even_when_file_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    assert_eq!(
        paths.runner_config_target("wine"),
        Some(dir.path().join("runners/wine.yml"))
    );
}

#[test]
fn system_target_falls_back_to_config_root() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    assert_eq!(paths.system_yml_target(), dir.path().join("system.yml"));
}

#[test]
fn rejects_invalid_runner_slugs() {
    assert!(is_valid_runner_slug("wine"));
    assert!(is_valid_runner_slug("pcsx2"));
    for bad in ["", "../wine", "Wine", "a/b", "wine yml", "wine.yml"] {
        assert!(!is_valid_runner_slug(bad), "{bad} should be invalid");
    }
    assert!(is_valid_runner_slug("dosbox-staging"));
}

fn target(level: ConfigLevel, sections: &[&str]) -> ConfigTarget {
    ConfigTarget {
        scope: ConfigScope::System,
        path: std::path::PathBuf::from("/tmp/game.yml"),
        level,
        runner: Some("wine".into()),
        runner_path: Some(std::path::PathBuf::from("/tmp/wine.yml")),
        system_path: std::path::PathBuf::from("/tmp/system.yml"),
        sections: sections.iter().map(|s| s.to_string()).collect(),
    }
}

fn layers(system: &str, runner: &str, local: &str) -> ConfigLayers {
    let parse = |text: &str| -> Mapping {
        if text.trim().is_empty() {
            Mapping::new()
        } else {
            serde_yaml::from_str(text).unwrap()
        }
    };
    ConfigLayers {
        system: parse(system),
        runner: parse(runner),
        local: parse(local),
        exists: !local.trim().is_empty(),
        hash: "hash".into(),
    }
}

fn def(section: &str, option: &str, default: Option<Value>) -> OptionDef {
    OptionDef {
        section: section.into(),
        option: option.into(),
        kind: "bool".into(),
        label: option.into(),
        help: String::new(),
        group: "Geral".into(),
        default,
        choices: None,
        advanced: false,
        dynamic_default: false,
        dynamic_choices: false,
    }
}

fn find<'a>(view: &'a lutris_core::settings::ConfigView, option: &str) -> &'a ConfigEntry {
    view.groups
        .iter()
        .flat_map(|group| &group.entries)
        .find(|entry| entry.option == option)
        .unwrap()
}

#[test]
fn view_uses_game_over_runner_over_system() {
    let defs = vec![def("system", "gamemode", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers(
            "system:\n  gamemode: true\n",
            "system:\n  gamemode: false\n",
            "system:\n  gamemode: true\n",
        ),
    )
    .unwrap();
    let entry = find(&view, "gamemode");
    assert_eq!(entry.effective, Some(json!(true)));
    assert_eq!(entry.origin, Origin::Game);
    assert_eq!(entry.local, Some(json!(true)));
    assert!(entry.overridden);
}

#[test]
fn env_merges_per_key_and_tracks_origin() {
    let defs = vec![def("system", "env", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers(
            "system:\n  env:\n    A: '1'\n    B: '2'\n",
            "system:\n  env:\n    B: '3'\n",
            "system:\n  env:\n    C: '4'\n",
        ),
    )
    .unwrap();
    let entry = find(&view, "env");
    assert_eq!(entry.effective, Some(json!({"A": "1", "B": "3", "C": "4"})));
    let origins = entry.effective_origins.as_ref().unwrap();
    assert_eq!(origins["A"], Origin::System);
    assert_eq!(origins["B"], Origin::Runner);
    assert_eq!(origins["C"], Origin::Game);
    assert_eq!(entry.origin, Origin::Game);
}

#[test]
fn overrides_is_replaced_whole() {
    let defs = vec![def("wine", "overrides", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers(
            "",
            "wine:\n  overrides:\n    x: '1'\n    y: '2'\n",
            "wine:\n  overrides:\n    z: '3'\n",
        ),
    )
    .unwrap();
    let entry = find(&view, "overrides");
    assert_eq!(entry.effective, Some(json!({"z": "3"})));
    assert_eq!(entry.origin, Origin::Game);
    assert!(entry.effective_origins.is_none());
}

#[test]
fn default_and_unset_origins() {
    let defs = vec![
        def("system", "gamemode", Some(json!(true))),
        def("system", "mangohud", None),
    ];
    let view = build_view(
        &target(ConfigLevel::System, &["system"]),
        &defs,
        &BTreeMap::new(),
        &layers("", "", ""),
    )
    .unwrap();
    assert_eq!(find(&view, "gamemode").origin, Origin::Default);
    assert_eq!(find(&view, "gamemode").effective, Some(json!(true)));
    assert_eq!(find(&view, "mangohud").origin, Origin::Unset);
    assert_eq!(find(&view, "mangohud").effective, None);
}

#[test]
fn local_override_flag_only_reflects_current_file() {
    let defs = vec![def("system", "gamemode", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers("", "system:\n  gamemode: false\n", ""),
    )
    .unwrap();
    let entry = find(&view, "gamemode");
    assert_eq!(entry.effective, Some(json!(false)));
    assert_eq!(entry.origin, Origin::Runner);
    assert_eq!(entry.local, None);
    assert!(!entry.overridden);
}

#[test]
fn groups_follow_schema_order() {
    let defs = vec![
        OptionDef {
            group: "Gráficos".into(),
            ..def("system", "dxvk", None)
        },
        OptionDef {
            group: "Geral".into(),
            ..def("system", "args", None)
        },
        OptionDef {
            group: "Gráficos".into(),
            ..def("system", "esync", None)
        },
    ];
    let view = build_view(
        &target(ConfigLevel::System, &["system"]),
        &defs,
        &BTreeMap::new(),
        &layers("", "", ""),
    )
    .unwrap();
    assert_eq!(view.groups.len(), 2);
    assert_eq!(view.groups[0].name, "Gráficos");
    assert_eq!(view.groups[0].entries.len(), 2);
    assert_eq!(view.groups[1].name, "Geral");
}

#[test]
fn runner_system_default_overrides_base() {
    let defs = vec![def("system", "gamemode", Some(json!(true)))];
    let defaults = BTreeMap::from([("gamemode".to_string(), json!(false))]);
    let view = build_view(
        &target(ConfigLevel::Runner, &["wine", "system"]),
        &defs,
        &defaults,
        &layers("", "", ""),
    )
    .unwrap();
    let entry = find(&view, "gamemode");
    assert_eq!(entry.effective, Some(json!(false)));
    assert_eq!(entry.origin, Origin::Default);
}

#[test]
fn config_scope_round_trips_camel_case_ipc_payloads() {
    assert_eq!(
        serde_json::to_value(ConfigScope::Game { game_id: 1 }).unwrap(),
        json!({"kind": "game", "gameId": 1})
    );
    assert_eq!(
        serde_json::from_value::<ConfigScope>(json!({"kind": "game", "gameId": 1})).unwrap(),
        ConfigScope::Game { game_id: 1 }
    );
    assert_eq!(
        serde_json::to_value(ConfigScope::System).unwrap(),
        json!({"kind": "system"})
    );
    assert_eq!(
        serde_json::to_value(ConfigScope::Runner {
            runner: "wine".into()
        })
        .unwrap(),
        json!({"kind": "runner", "runner": "wine"})
    );
}

#[test]
fn empty_local_env_does_not_claim_origin() {
    let defs = vec![def("system", "env", None)];
    let view = build_view(
        &target(ConfigLevel::Game, &["game", "wine", "system"]),
        &defs,
        &BTreeMap::new(),
        &layers("system:\n  env:\n    A: '1'\n", "", "system:\n  env: {}\n"),
    )
    .unwrap();
    let entry = find(&view, "env");
    assert_eq!(entry.effective, Some(json!({"A": "1"})));
    assert_eq!(entry.origin, Origin::System);
    assert_eq!(entry.local, None);
    assert!(!entry.overridden);
}

#[test]
fn write_preserves_existing_mode_and_creates_0600_backup() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system:\n  gamemode: true\n").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
    let backups = dir.path().join("backups");

    let backup = lutris_core::config::atomic_write_with_backup(
        &target,
        b"system:\n  gamemode: false\n",
        &backups,
    )
    .unwrap()
    .unwrap();

    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert_eq!(
        std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::read_to_string(&backup).unwrap(),
        "system:\n  gamemode: true\n"
    );
}

#[test]
fn new_file_is_created_0600() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    let backups = dir.path().join("backups");

    let backup = lutris_core::config::atomic_write_with_backup(
        &target,
        b"system:\n  gamemode: true\n",
        &backups,
    )
    .unwrap();

    assert!(backup.is_none());
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn write_to_readonly_directory_fails_and_preserves_original() {
    if running_as_root() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system:\n  gamemode: true\n").unwrap();
    let backups = dir.path().join("backups");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).unwrap();

    let result = lutris_core::config::atomic_write_with_backup(
        &target,
        b"system:\n  gamemode: false\n",
        &backups,
    );

    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "system:\n  gamemode: true\n"
    );
}

#[test]
fn failed_backup_copy_preserves_target() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system:\n  gamemode: true\n").unwrap();
    let backups = dir.path().join("backups");
    // Caminho de backup ocupado por um arquivo comum: criar o diretório e
    // copiar o backup falham antes de qualquer toque no alvo.
    std::fs::write(&backups, "not a directory").unwrap();

    let result = lutris_core::config::atomic_write_with_backup(
        &target,
        b"system:\n  gamemode: false\n",
        &backups,
    );
    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "system:\n  gamemode: true\n"
    );

    let result = lutris_core::config::remove_with_backup(&target, &backups);
    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "system:\n  gamemode: true\n"
    );
}

#[test]
fn remove_with_backup_copies_0600_then_removes() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("system.yml");
    std::fs::write(&target, "system: {}\n").unwrap();
    let backups = dir.path().join("backups");

    let backup = lutris_core::config::remove_with_backup(&target, &backups)
        .unwrap()
        .unwrap();

    assert!(!target.exists());
    assert_eq!(
        std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "system: {}\n");
    assert!(lutris_core::config::remove_with_backup(&target, &backups)
        .unwrap()
        .is_none());
}

fn game_target(root: &std::path::Path) -> lutris_core::settings::ConfigTarget {
    lutris_core::settings::ConfigTarget {
        scope: lutris_core::settings::ConfigScope::Game { game_id: 1 },
        path: root.join("games/alpha.yml"),
        level: lutris_core::settings::ConfigLevel::Game,
        runner: Some("wine".into()),
        runner_path: Some(root.join("runners/wine.yml")),
        system_path: root.join("system.yml"),
        sections: vec!["game".into(), "wine".into(), "system".into()],
    }
}

fn change(section: &str, key: &str, value: serde_json::Value) -> ConfigChange {
    ConfigChange {
        section: section.into(),
        key: key.into(),
        subkey: None,
        value: Some(value),
        remove: false,
    }
}

fn hash_of(path: &std::path::Path) -> String {
    lutris_core::settings::sha256_hex(&std::fs::read(path).unwrap_or_default())
}

#[test]
fn game_change_only_touches_game_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system:\n  gamemode: true\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine:\n  dxvk: true\n").unwrap();
    std::fs::write(
        root.join("games/alpha.yml"),
        "game:\n  exe: alpha.exe\nwine:\n  version: GE\n",
    )
    .unwrap();

    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");
    let before_system = std::fs::read(root.join("system.yml")).unwrap();
    let before_runner = std::fs::read(root.join("runners/wine.yml")).unwrap();

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--fullscreen"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();

    assert_eq!(std::fs::read(root.join("system.yml")).unwrap(), before_system);
    assert_eq!(
        std::fs::read(root.join("runners/wine.yml")).unwrap(),
        before_runner
    );
    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert_eq!(game["game"]["args"], "--fullscreen");
}

#[test]
fn game_scope_writes_only_the_game_file() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let game_file = dir.path().join("lutris/config/games/alpha.yml");
    let system_file = dir.path().join("lutris/config/system.yml");
    let runner_file = dir.path().join("lutris/config/runners/wine.yml");
    std::fs::write(&game_file, "game:\n  exe: alpha.exe\n").unwrap();
    std::fs::write(&system_file, "system:\n  gamemode: false\n").unwrap();
    std::fs::write(&runner_file, "wine:\n  dxvk: true\n").unwrap();
    write_game_db(dir.path(), Some(game_file.to_str().unwrap()));

    let target = resolve_target(&paths, &ConfigScope::Game { game_id: 1 }).unwrap();
    assert_eq!(target.path, std::fs::canonicalize(&game_file).unwrap());
    let before_system = hash_of(&system_file);
    let before_runner = hash_of(&runner_file);

    apply_changes(
        &target,
        &[
            change("game", "args", json!("--windowed")),
            change("wine", "dxvk", json!(false)),
            change("system", "gamemode", json!(true)),
        ],
        &hash_of(&target.path),
        &dir.path().join("journal.jsonl"),
        &dir.path().join("backups"),
        || Ok(()),
    )
    .unwrap();

    assert_eq!(hash_of(&system_file), before_system);
    assert_eq!(hash_of(&runner_file), before_runner);
    let saved: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert_eq!(saved["game"]["exe"], "alpha.exe");
    assert_eq!(saved["game"]["args"], "--windowed");
    assert_eq!(saved["wine"]["dxvk"].as_bool(), Some(false));
    assert_eq!(saved["system"]["gamemode"].as_bool(), Some(true));
}

#[test]
fn apply_preserves_installer_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(
        root.join("games/alpha.yml"),
        "script:\n  installer: x\nname: Alpha\nslug: alpha\nversion: 1\nyear: 2020\ngame:\n  exe: alpha.exe\n",
    )
    .unwrap();

    let target = game_target(root);
    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert_eq!(game["script"]["installer"], "x");
    assert_eq!(game["name"], "Alpha");
    assert_eq!(game["slug"], "alpha");
    assert_eq!(game["version"], 1);
    assert_eq!(game["year"], 2020);
    assert_eq!(game["game"]["args"], "--x");
}

#[test]
fn env_subkey_and_overrides_map_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);

    apply_changes(
        &target,
        &[
            ConfigChange {
                section: "system".into(),
                key: "env".into(),
                subkey: Some("A".into()),
                value: Some(serde_json::json!("1")),
                remove: false,
            },
            ConfigChange {
                section: "wine".into(),
                key: "overrides".into(),
                subkey: None,
                value: Some(serde_json::json!({"x": "1"})),
                remove: false,
            },
        ],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert_eq!(game["system"]["env"]["A"], "1");
    assert_eq!(game["wine"]["overrides"]["x"], "1");
}

#[test]
fn remove_key_cleans_empty_section() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(
        root.join("games/alpha.yml"),
        "script: {installer: x}\ngame:\n  args: --x\n",
    )
    .unwrap();
    let target = game_target(root);

    apply_changes(
        &target,
        &[ConfigChange {
            section: "game".into(),
            key: "args".into(),
            subkey: None,
            value: None,
            remove: true,
        }],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert!(game["game"].is_null());
    assert_eq!(game["script"]["installer"], "x");
}

#[test]
fn stale_hash_aborts_without_write_or_backup() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    let backups = root.join("backups");
    let journal = root.join("journal.jsonl");

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        "hash-errado",
        &journal,
        &backups,
        || Ok(()),
    );

    assert!(matches!(result, Err(LutrisError::ConfigStale)));
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
    assert!(!journal.exists());
    assert!(!backups.exists() || std::fs::read_dir(&backups).unwrap().next().is_none());
}

#[test]
fn guard_error_aborts_without_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Err(LutrisError::LutrisRunningConfig),
    );

    assert!(matches!(result, Err(LutrisError::LutrisRunningConfig)));
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
}

#[test]
fn symlink_target_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    let real = root.join("real.yml");
    std::fs::write(&real, "game: {}\n").unwrap();
    std::os::unix::fs::symlink(&real, root.join("games/alpha.yml")).unwrap();
    let target = game_target(root);

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    );

    assert!(matches!(result, Err(LutrisError::ConfigSymlink)));
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "game: {}\n");
}

#[test]
fn journal_entry_has_backup_result_hash_and_diff() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);

    let entry = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &root.join("journal.jsonl"),
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    assert!(entry.backup.is_some());
    assert!(!entry.created);
    assert_eq!(entry.result_hash, hash_of(&target.path));
    assert_eq!(entry.changes.len(), 1);
    assert_eq!(entry.changes[0].before, Some(serde_json::json!("--old")));
    assert_eq!(entry.changes[0].after, Some(serde_json::json!("--new")));
}

#[test]
fn empty_or_comment_only_file_is_created() {
    for content in ["", "# apenas um comentário\n"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("games")).unwrap();
        std::fs::create_dir_all(root.join("runners")).unwrap();
        std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
        std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
        std::fs::write(root.join("games/alpha.yml"), content).unwrap();
        let target = game_target(root);

        apply_changes(
            &target,
            &[change("game", "args", serde_json::json!("--x"))],
            &hash_of(&target.path),
            &root.join("journal.jsonl"),
            &root.join("backups"),
            || Ok(()),
        )
        .unwrap();

        let game: serde_yaml::Value =
            serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
        assert_eq!(game["game"]["args"], "--x");
    }
}

#[test]
fn readonly_directory_aborts_without_journal_and_preserves_original() {
    if running_as_root() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    let journal = root.join("journal.jsonl");

    std::fs::set_permissions(&root.join("games"), std::fs::Permissions::from_mode(0o500)).unwrap();
    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );
    std::fs::set_permissions(&root.join("games"), std::fs::Permissions::from_mode(0o700)).unwrap();

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
    assert!(!journal.exists());
}

#[test]
fn journal_failure_rolls_back_applied_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    // Um diretório no lugar do arquivo de journal faz o append falhar depois do write.
    let journal = root.join("journal-is-a-directory");
    std::fs::create_dir_all(&journal).unwrap();

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
}

#[test]
fn journal_failure_restores_comment_only_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "# apenas um comentário\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    // O journal é um diretório: o append falha e o rollback precisa devolver os
    // bytes exatos, mesmo sem raiz mapping (que `atomic_write_with_backup` recusa).
    let journal = root.join("journal-is-a-directory");
    std::fs::create_dir_all(&journal).unwrap();

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
}

#[test]
fn journal_failure_removes_created_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal-is-a-directory");
    std::fs::create_dir_all(&journal).unwrap();

    let result = apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(result.is_err());
    assert!(!target.path.exists());
}

#[test]
fn undo_restores_previous_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");
    let before = std::fs::read(&target.path).unwrap();

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();

    assert_eq!(std::fs::read(&target.path).unwrap(), before);
    let entries = read_journal(&journal, &target.path.to_string_lossy()).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].kind, "apply");
    assert_eq!(entries[1].kind, "undo");
    assert_eq!(entries[1].undoes.as_deref(), Some(entries[0].id.as_str()));
}

#[test]
fn undo_of_created_file_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    assert!(target.path.exists());
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();
    assert!(!target.path.exists());
    assert!(std::fs::read_dir(&backups).unwrap().next().is_some());
}

#[test]
fn undo_refuses_after_external_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    std::fs::write(&target.path, "game:\n  args: externo\n").unwrap();

    let result = undo_last(&target, &journal, &backups, || Ok(()));
    assert!(matches!(result, Err(LutrisError::ConfigStale)));
    assert_eq!(
        std::fs::read_to_string(&target.path).unwrap(),
        "game:\n  args: externo\n"
    );
}

#[test]
fn undo_skips_already_undone_entries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(&target, &[change("game", "a", serde_json::json!(1))], &hash_of(&target.path), &journal, &backups, || Ok(())).unwrap();
    apply_changes(&target, &[change("game", "b", serde_json::json!(2))], &hash_of(&target.path), &journal, &backups, || Ok(())).unwrap();
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();
    undo_last(&target, &journal, &backups, || Ok(())).unwrap();

    let game: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(&target.path).unwrap()).unwrap();
    assert!(game["game"]["a"].is_null());
    assert!(game["game"]["b"].is_null());
    let entries = read_journal(&journal, &target.path.to_string_lossy()).unwrap();
    assert_eq!(entries.iter().filter(|e| e.kind == "undo").count(), 2);
}

#[test]
fn read_journal_skips_malformed_lines() {
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("journal.jsonl");
    let valid = r#"{"id":"1","at":1,"scope":"system","targetPath":"/x","kind":"apply","changes":[],"backup":null,"created":false,"resultHash":"h","undoes":null}"#;
    std::fs::write(
        &journal,
        format!("{valid}\nnao-e-json\n{valid}\n"),
    )
    .unwrap();

    let entries = read_journal(&journal, "/x").unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(read_journal(&journal, "/outro").unwrap().len(), 0);
}

#[test]
fn undo_refuses_when_file_was_deleted_externally() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    std::fs::remove_file(&target.path).unwrap();

    let result = undo_last(&target, &journal, &backups, || Ok(()));
    assert!(matches!(result, Err(LutrisError::ConfigStale)));
    assert!(!target.path.exists());
}

#[test]
fn raw_round_trip_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    let raw = read_raw(&target).unwrap();
    assert!(raw.exists);
    assert_eq!(raw.text, "game:\n  args: --old\n");

    save_raw(
        &target,
        "game:\n  args: --raw\n",
        &raw.hash,
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    assert_eq!(read_raw(&target).unwrap().text, "game:\n  args: --raw\n");

    undo_last(&target, &journal, &backups, || Ok(())).unwrap();
    assert_eq!(read_raw(&target).unwrap().text, "game:\n  args: --old\n");
}

#[test]
fn raw_invalid_yaml_is_rejected_without_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let raw = read_raw(&target).unwrap();
    let journal = root.join("journal.jsonl");

    let result = save_raw(&target, "game: [", &raw.hash, &journal, &root.join("backups"), || Ok(()));
    assert!(result.is_err());
    assert_eq!(read_raw(&target).unwrap().text, "game: {}\n");
    assert!(!journal.exists());
}

#[test]
fn raw_comment_only_text_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let raw = read_raw(&target).unwrap();
    let journal = root.join("journal.jsonl");
    let text = "# apenas um comentário\n";

    let entry = save_raw(
        &target,
        text,
        &raw.hash,
        &journal,
        &root.join("backups"),
        || Ok(()),
    )
    .unwrap();

    assert_eq!(std::fs::read_to_string(&target.path).unwrap(), text);
    assert_eq!(entry.result_hash, hash_of(&target.path));
    assert_eq!(read_journal(&journal, &target.path.to_string_lossy()).unwrap().len(), 1);
}

#[test]
fn raw_stale_hash_is_rejected_without_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");

    let result = save_raw(
        &target,
        "game:\n  args: --x\n",
        "hash-errado",
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(matches!(result, Err(LutrisError::ConfigStale)));
    assert_eq!(read_raw(&target).unwrap().text, "game: {}\n");
    assert!(!journal.exists());
}

#[test]
fn journal_failure_rolls_back_raw_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    // Diretório no lugar do journal: o append falha depois do write.
    let journal = root.join("journal-is-a-directory");
    std::fs::create_dir_all(&journal).unwrap();

    let result = save_raw(
        &target,
        "game:\n  args: --raw\n",
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
}

#[test]
fn journal_failure_removes_created_raw_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal-is-a-directory");
    std::fs::create_dir_all(&journal).unwrap();

    let result = save_raw(
        &target,
        "game:\n  args: --raw\n",
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(result.is_err());
    assert!(!target.path.exists());
}

#[test]
fn journal_failure_rolls_back_undo() {
    if running_as_root() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "game:\n  args: --old\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    let applied = std::fs::read(&target.path).unwrap();
    // O journal continua legível, mas deixa de aceitar append.
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o400)).unwrap();

    let result = undo_last(&target, &journal, &backups, || Ok(()));
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o600)).unwrap();

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), applied);
}

#[test]
fn journal_failure_restores_file_removed_by_undo() {
    if running_as_root() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--new"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    let applied = std::fs::read(&target.path).unwrap();
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o400)).unwrap();

    let result = undo_last(&target, &journal, &backups, || Ok(()));
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o600)).unwrap();

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), applied);
}

#[test]
fn undo_restores_comment_only_previous_state() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "# apenas um comentário\n").unwrap();
    let target = game_target(root);
    let journal = root.join("journal.jsonl");
    let backups = root.join("backups");

    apply_changes(
        &target,
        &[change("game", "args", serde_json::json!("--x"))],
        &hash_of(&target.path),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();

    let entry = undo_last(&target, &journal, &backups, || Ok(())).unwrap();

    assert_eq!(
        std::fs::read(&target.path).unwrap(),
        "# apenas um comentário\n".as_bytes()
    );
    let backup = entry
        .backup
        .expect("o undo deve guardar um backup do estado anterior");
    assert_eq!(
        std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn journal_failure_preserves_comment_only_raw_target() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("games")).unwrap();
    std::fs::create_dir_all(root.join("runners")).unwrap();
    std::fs::write(root.join("system.yml"), "system: {}\n").unwrap();
    std::fs::write(root.join("runners/wine.yml"), "wine: {}\n").unwrap();
    std::fs::write(root.join("games/alpha.yml"), "# apenas um comentário\n").unwrap();
    let target = game_target(root);
    let before = std::fs::read(&target.path).unwrap();
    // O journal é um diretório: o append falha e o rollback precisa devolver os
    // bytes exatos, mesmo sem raiz mapping (que o writer validante recusa).
    let journal = root.join("journal-is-a-directory");
    std::fs::create_dir_all(&journal).unwrap();

    let result = save_raw(
        &target,
        "game:\n  args: --raw\n",
        &hash_of(&target.path),
        &journal,
        &root.join("backups"),
        || Ok(()),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read(&target.path).unwrap(), before);
}

fn paths_with_config(root: &Path) -> LutrisPaths {
    let data = root.join("lutris");
    std::fs::create_dir_all(data.join("config/runners")).unwrap();
    std::fs::create_dir_all(data.join("config/games")).unwrap();
    std::fs::create_dir_all(data.join("runners")).unwrap();
    std::fs::write(data.join("config/system.yml"), "system: {}\n").unwrap();
    LutrisPaths {
        data_dir: data.clone(),
        config_dir: Some(data.join("config")),
        db_path: data.join("pga.db"),
        games_dir: Some(data.join("config/games")),
        runners_dir: Some(data.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: Some(data.join("config/system.yml")),
        flatpak: false,
    }
}

fn write_game_db(root: &Path, configpath: Option<&str>) {
    let db = rusqlite::Connection::open(root.join("lutris/pga.db")).unwrap();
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
        "#,
    )
    .unwrap();
    db.execute(
        "INSERT INTO games (id, name, slug, runner, installed, configpath) VALUES (1, 'Alpha', 'alpha', 'wine', 1, ?1)",
        [configpath],
    )
    .unwrap();
}

fn opt(section: &str, option: &str) -> OptionDef {
    OptionDef {
        section: section.into(),
        option: option.into(),
        kind: "bool".into(),
        label: option.into(),
        help: String::new(),
        group: "Geral".into(),
        default: None,
        choices: None,
        advanced: false,
        dynamic_default: false,
        dynamic_choices: false,
    }
}

fn schema_fixture() -> SchemaResponse {
    SchemaResponse {
        schema_version: 1,
        lutris_version: Some("0.5.22".into()),
        generated_at: 0,
        degraded: false,
        reason: None,
        system: vec![opt("system", "gamemode")],
        system_defaults: [("gamemode".into(), serde_json::json!(true))].into(),
        system_defaults_by_runner: [(
            "wine".into(),
            [("gamemode".into(), serde_json::json!(false))].into(),
        )]
        .into(),
        runners: vec![RunnerSchema {
            slug: "wine".into(),
            label: "Wine".into(),
            game: vec![opt("game", "exe")],
            runner: vec![opt("wine", "dxvk")],
            error: None,
        }],
    }
}

#[test]
fn defaults_for_uses_runner_override() {
    let schema = schema_fixture();
    assert_eq!(
        defaults_for(&schema, Some("wine"))["gamemode"],
        serde_json::json!(false)
    );
    assert_eq!(
        defaults_for(&schema, None)["gamemode"],
        serde_json::json!(true)
    );
}

#[test]
fn pick_defs_for_game_includes_game_runner_and_system() {
    let schema = schema_fixture();
    let defs = pick_defs(&schema, ConfigLevel::Game, Some("wine"));
    let names: Vec<&str> = defs.iter().map(|d| d.option.as_str()).collect();
    assert_eq!(names, vec!["exe", "dxvk", "gamemode"]);
}

#[test]
fn target_for_game_requires_config_path() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    write_game_db(dir.path(), None);

    let result = resolve_target(&paths, &ConfigScope::Game { game_id: 1 });
    assert!(matches!(result, Err(LutrisError::ConfigNotFound(_))));
}

#[test]
fn target_for_game_rejects_path_outside_config_root() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let outside = dir.path().join("outside.yml");
    std::fs::write(&outside, "game: {}\n").unwrap();
    write_game_db(dir.path(), Some(outside.to_str().unwrap()));

    let result = resolve_target(&paths, &ConfigScope::Game { game_id: 1 });
    assert!(matches!(result, Err(LutrisError::InvalidPath(_))));
}

#[test]
fn target_for_game_rejects_database_file_even_inside_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let db = dir.path().join("lutris/pga.db");
    write_game_db(dir.path(), Some(db.to_str().unwrap()));

    let result = resolve_target(&paths, &ConfigScope::Game { game_id: 1 });
    assert!(matches!(result, Err(LutrisError::InvalidPath(_))));
}

#[test]
fn target_for_game_rejects_database_via_symlinked_games_root() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("lutris");
    std::fs::create_dir_all(data.join("config/runners")).unwrap();
    std::fs::create_dir_all(data.join("runners")).unwrap();
    std::fs::write(data.join("config/system.yml"), "system: {}\n").unwrap();
    // `games/` aponta para `DATA_DIR`: tudo que existe no data dir, inclusive o
    // `pga.db`, passaria a estar "dentro" da raiz de jogos após canonicalizar.
    std::os::unix::fs::symlink(&data, data.join("config/games")).unwrap();
    let db = data.join("pga.db");
    write_game_db(dir.path(), Some(db.to_str().unwrap()));

    let paths = LutrisPaths {
        data_dir: data.clone(),
        config_dir: Some(data.join("config")),
        db_path: db.clone(),
        games_dir: Some(data.join("config/games")),
        runners_dir: Some(data.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: Some(data.join("config/system.yml")),
        flatpak: false,
    };

    let result = resolve_target(&paths, &ConfigScope::Game { game_id: 1 });
    assert!(
        matches!(result, Err(LutrisError::InvalidPath(_))),
        "o pga.db não pode virar alvo de jogo, mesmo via games/ simbólico"
    );
}

#[test]
fn symlinked_config_root_journals_canonical_path_and_undo_works() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("lutris");
    std::fs::create_dir_all(data.join("real-config/runners")).unwrap();
    std::fs::create_dir_all(data.join("runners")).unwrap();
    // A raiz de config é um link simbólico; o alvo `system.yml` ainda não existe.
    std::os::unix::fs::symlink(data.join("real-config"), data.join("config")).unwrap();

    let paths = LutrisPaths {
        data_dir: data.clone(),
        config_dir: Some(data.join("config")),
        db_path: data.join("pga.db"),
        games_dir: None,
        runners_dir: Some(data.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: None,
        flatpak: false,
    };

    let journal = data.join("journal.jsonl");
    let backups = data.join("backups");
    let target = resolve_target(&paths, &ConfigScope::System).unwrap();
    let canonical_root = std::fs::canonicalize(data.join("real-config")).unwrap();
    assert_eq!(target.path, canonical_root.join("system.yml"));
    assert!(!target.path.exists());

    apply_changes(
        &target,
        &[change("system", "gamemode", json!(true))],
        &lutris_core::settings::sha256_hex(b""),
        &journal,
        &backups,
        || Ok(()),
    )
    .unwrap();
    assert!(target.path.exists());

    // A primeira escrita precisa ter registrado o caminho canônico; senão o
    // histórico (que filtra pelo caminho canônico depois da criação) fica vazio.
    let entries = read_journal(&journal, &target.path.to_string_lossy()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].kind, "apply");
    assert_eq!(entries[0].target_path, target.path.to_string_lossy());

    // Re-resolver depois que o arquivo existe devolve o mesmo caminho estável.
    let again = resolve_target(&paths, &ConfigScope::System).unwrap();
    assert_eq!(again.path, target.path);

    undo_last(&again, &journal, &backups, || Ok(())).unwrap();
    assert!(!target.path.exists());

    let entries = read_journal(&journal, &again.path.to_string_lossy()).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].kind, "undo");
    assert_eq!(entries[1].undoes.as_deref(), Some(entries[0].id.as_str()));
}

#[test]
fn system_target_accepts_discovered_data_dir_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut paths = paths_with_config(dir.path());
    let data_system = dir.path().join("lutris/system.yml");
    std::fs::write(&data_system, "system: {}\n").unwrap();
    paths.system_yml = Some(data_system.clone());

    let target = resolve_target(&paths, &ConfigScope::System).unwrap();
    assert_eq!(target.path, std::fs::canonicalize(&data_system).unwrap());
}

#[test]
fn target_for_game_uses_only_game_file_and_runner_sections() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let game = dir.path().join("lutris/config/games/alpha.yml");
    std::fs::write(&game, "game: {}\n").unwrap();
    write_game_db(dir.path(), Some(game.to_str().unwrap()));

    let target = resolve_target(&paths, &ConfigScope::Game { game_id: 1 }).unwrap();
    assert_eq!(target.level, ConfigLevel::Game);
    assert_eq!(target.path, std::fs::canonicalize(&game).unwrap());
    assert_eq!(target.runner.as_deref(), Some("wine"));
    assert_eq!(target.sections, vec!["game", "wine", "system"]);
    assert!(target.system_path.ends_with("config/system.yml"));
}

#[test]
fn read_layers_hashes_missing_file_as_empty() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_with_config(dir.path());
    let target = resolve_target(&paths, &ConfigScope::Runner { runner: "wine".into() }).unwrap();
    let layers = read_layers(&target).unwrap();
    assert!(!layers.exists);
    assert_eq!(layers.hash, lutris_core::settings::sha256_hex(b""));
}

#[test]
fn with_config_lock_rejects_second_writer() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("config.lock");
    let result = with_config_lock(&lock, || with_config_lock(&lock, || Ok(())));
    assert!(matches!(result, Err(LutrisError::ConfigLocked)));
}

#[test]
fn lock_file_is_0600() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("config.lock");
    with_config_lock(&lock, || Ok(())).unwrap();
    assert_eq!(
        std::fs::metadata(&lock).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
