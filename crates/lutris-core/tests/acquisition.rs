use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use lutris_core::acquisition::{NewGameInput, RomManualInput, add_local_game_with, add_rom_game_with};
use lutris_core::error::LutrisError;
use lutris_core::paths::LutrisPaths;

fn paths_at(root: &Path) -> LutrisPaths {
    let lutris = root.join("lutris");
    std::fs::create_dir_all(lutris.join("games")).unwrap();
    std::fs::create_dir_all(lutris.join("runners")).unwrap();
    let db = rusqlite::Connection::open(lutris.join("pga.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT);
         INSERT INTO games (id, name) VALUES (1, 'original');",
    )
    .unwrap();
    drop(db);
    std::fs::write(lutris.join("system.yml"), "system: {}\n").unwrap();
    LutrisPaths {
        data_dir: lutris.clone(),
        config_dir: Some(lutris.clone()),
        db_path: lutris.join("pga.db"),
        games_dir: Some(lutris.join("games")),
        runners_dir: Some(lutris.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: Some(lutris.join("system.yml")),
        flatpak: false,
    }
}

fn assert_original_db(path: &Path) {
    let db = rusqlite::Connection::open(path).unwrap();
    let name: String = db
        .query_row("SELECT name FROM games WHERE id = 1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(name, "original");
}

fn input(root: &Path) -> NewGameInput {
    let game = root.join("game");
    std::fs::create_dir_all(&game).unwrap();
    let executable = game.join("game.exe");
    std::fs::write(&executable, b"exe").unwrap();
    NewGameInput {
        name: "Teste Deck".into(),
        runner: "wine".into(),
        executable: executable.to_string_lossy().into_owned(),
        directory: game.to_string_lossy().into_owned(),
        args: Some("--test".into()),
        prefix: None,
        year: Some(2024),
    }
}

#[test]
fn local_game_backs_up_pga_before_helper() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let input = input(dir.path());

    add_local_game_with(&paths, &input, &backups, |_| Ok(())).unwrap();

    let files: Vec<PathBuf> = std::fs::read_dir(&backups)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    assert_eq!(files.len(), 1);
    assert_eq!(
        std::fs::metadata(&files[0])
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_original_db(&paths.db_path);
}

#[test]
fn local_game_restores_db_and_removes_config_on_helper_error() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let input = input(dir.path());
    let config = paths
        .games_dir
        .as_ref()
        .unwrap()
        .join("teste-deck-123.yml");

    let result: Result<(), LutrisError> = add_local_game_with(&paths, &input, &backups, |_| {
        std::fs::write(&paths.db_path, b"mutated-db").unwrap();
        std::fs::write(&config, "game: {}\n").unwrap();
        Err(LutrisError::Config("helper falhou".into()))
    });

    assert!(result.is_err());
    assert_original_db(&paths.db_path);
    assert!(!config.exists());
}

#[test]
fn local_game_does_not_remove_a_previous_config_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let input = input(dir.path());
    let previous = paths
        .games_dir
        .as_ref()
        .unwrap()
        .join("teste-deck-old.yml");
    std::fs::write(&previous, "game: {}\n").unwrap();

    let result: Result<(), LutrisError> = add_local_game_with(&paths, &input, &backups, |_| {
        Err(LutrisError::Config("helper falhou".into()))
    });

    assert!(result.is_err());
    assert!(previous.exists());
}

#[test]
fn local_game_rejects_invalid_runner_and_missing_executable() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let mut input = input(dir.path());

    input.runner = "steam".into();
    assert!(add_local_game_with(&paths, &input, &backups, |_| Ok(())).is_err());

    input.runner = "linux".into();
    input.executable = dir.path().join("missing").to_string_lossy().into_owned();
    assert!(add_local_game_with(&paths, &input, &backups, |_| Ok(())).is_err());
}

fn rom_input(root: &Path) -> RomManualInput {
    let rom = root.join("Test Game (USA).sfc");
    std::fs::write(&rom, b"rom").unwrap();
    RomManualInput {
        file: rom.to_string_lossy().into_owned(),
        name: "Test Game".into(),
        platform: "snes".into(),
    }
}

#[test]
fn rom_game_backs_up_pga_before_helper() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let input = rom_input(dir.path());

    add_rom_game_with(&paths, &input, &backups, |_| Ok(())).unwrap();

    let files: Vec<PathBuf> = std::fs::read_dir(&backups)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    assert_eq!(files.len(), 1);
    assert_eq!(
        std::fs::metadata(&files[0])
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_original_db(&paths.db_path);
}

#[test]
fn rom_game_restores_db_and_removes_config_on_helper_error() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let input = rom_input(dir.path());
    let config = paths
        .games_dir
        .as_ref()
        .unwrap()
        .join("test-game-123.yml");

    let result: Result<(), LutrisError> = add_rom_game_with(&paths, &input, &backups, |_| {
        std::fs::write(&paths.db_path, b"mutated-db").unwrap();
        std::fs::write(&config, "game: {}\n").unwrap();
        Err(LutrisError::Config("helper falhou".into()))
    });

    assert!(result.is_err());
    assert_original_db(&paths.db_path);
    assert!(!config.exists());
}

#[test]
fn rom_game_rejects_invalid_platform_missing_file_and_empty_name() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let backups = dir.path().join("backups");
    let mut input = rom_input(dir.path());

    input.platform = "nao-existe".into();
    assert!(add_rom_game_with(&paths, &input, &backups, |_| Ok(())).is_err());

    let mut input = rom_input(dir.path());
    input.file = dir.path().join("missing.sfc").to_string_lossy().into_owned();
    assert!(add_rom_game_with(&paths, &input, &backups, |_| Ok(())).is_err());

    let mut input = rom_input(dir.path());
    input.name = "   ".into();
    assert!(add_rom_game_with(&paths, &input, &backups, |_| Ok(())).is_err());
}
