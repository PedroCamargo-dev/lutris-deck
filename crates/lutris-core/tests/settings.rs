use std::path::Path;

use lutris_core::paths::{LutrisPaths, is_valid_runner_slug};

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
