use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use lutris_core::paths::{LutrisPaths, is_valid_runner_slug};
use lutris_core::settings::{
    ConfigEntry, ConfigLayers, ConfigLevel, ConfigScope, ConfigTarget, OptionDef, Origin,
    build_view,
};
use serde_json::{Value, json};
use serde_yaml::Mapping;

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
