use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use lutris_core::error::LutrisError;
use lutris_core::paths::LutrisPaths;
use lutris_core::runners::{
    ApiWineVersion, InstallHealth, archive_budget, cleanup_orphans, free_bytes,
    install_wine_version, installed_wine_versions, is_cancellation, normalize_wine_version,
    parse_api_versions, publish_staged, recommended_index, remove_wine_version_checked,
    remove_wine_version_guarded,
    remove_wine_version_with, required_space, same_filesystem_with, stage_archive,
    stage_archive_with_budget, version_folder, wine_version_usage,
};
use rusqlite::Connection;
use tar::{Builder, EntryType, Header};
use tempfile::{NamedTempFile, TempDir};
use xz2::write::XzEncoder;

const GIB: u64 = 1024 * 1024 * 1024;
const FLOOR: u64 = 2_684_354_560;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn paths_at(root: &Path) -> LutrisPaths {
    let lutris = root.join("lutris");
    fs::create_dir_all(lutris.join("runners/wine")).unwrap();
    fs::create_dir_all(lutris.join("games")).unwrap();
    fs::write(lutris.join("pga.db"), b"").unwrap();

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

fn write_executable(path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, b"#!/bin/sh\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn wine_paths() -> (TempDir, LutrisPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    write_executable(&paths.wine_runners_dir().join("wine-a-x86_64/bin/wine"));
    (dir, paths)
}

enum Entry<'a> {
    File(&'a str, &'a [u8], u32),
    Dir(&'a str, u32),
    Symlink(&'a str, &'a str),
    Hardlink(&'a str, &'a str),
    Fifo(&'a str),
}

fn build_archive(entries: &[Entry<'_>]) -> NamedTempFile {
    let file = NamedTempFile::new().unwrap();
    {
        let encoder = XzEncoder::new(file.as_file(), 1);
        let mut builder = Builder::new(encoder);

        for entry in entries {
            match entry {
                Entry::File(path, data, mode) => {
                    let mut header = Header::new_gnu();
                    header.set_path(path).unwrap();
                    header.set_size(data.len() as u64);
                    header.set_mode(*mode);
                    header.set_cksum();
                    builder.append(&header, *data).unwrap();
                }
                Entry::Dir(path, mode) => {
                    let mut header = Header::new_gnu();
                    header.set_path(path).unwrap();
                    header.set_entry_type(EntryType::Directory);
                    header.set_size(0);
                    header.set_mode(*mode);
                    header.set_cksum();
                    builder.append(&header, std::io::empty()).unwrap();
                }
                Entry::Symlink(path, target) => {
                    let mut header = Header::new_gnu();
                    header.set_path(path).unwrap();
                    header.set_entry_type(EntryType::Symlink);
                    header.set_size(0);
                    header.set_mode(0o777);
                    header.set_link_name(target).unwrap();
                    header.set_cksum();
                    builder.append(&header, std::io::empty()).unwrap();
                }
                Entry::Hardlink(path, target) => {
                    let mut header = Header::new_gnu();
                    header.set_path(path).unwrap();
                    header.set_entry_type(EntryType::Link);
                    header.set_size(0);
                    header.set_mode(0o755);
                    header.set_link_name(target).unwrap();
                    header.set_cksum();
                    builder.append(&header, std::io::empty()).unwrap();
                }
                Entry::Fifo(path) => {
                    let mut header = Header::new_gnu();
                    header.set_path(path).unwrap();
                    header.set_entry_type(EntryType::Fifo);
                    header.set_size(0);
                    header.set_mode(0o644);
                    header.set_cksum();
                    builder.append(&header, std::io::empty()).unwrap();
                }
            }
        }

        let encoder = builder.into_inner().unwrap();
        encoder.finish().unwrap();
    }
    file
}

fn archive_with(files: &[(&str, &[u8], u32)]) -> NamedTempFile {
    let entries: Vec<Entry<'_>> = files
        .iter()
        .map(|(path, data, mode)| Entry::File(path, data, *mode))
        .collect();
    build_archive(&entries)
}

fn stage_entries(
    entries: &[Entry<'_>],
    expected: Option<u64>,
) -> (TempDir, PathBuf, Result<(), LutrisError>) {
    let archive = build_archive(entries);
    let dir = tempfile::tempdir().unwrap();
    let staging = dir.path().join("staging");
    let cancel = AtomicBool::new(false);
    let result = stage_archive(archive.path(), &staging, expected, &cancel);
    (dir, staging, result)
}

// ---------------------------------------------------------------------------
// Task 1: funções puras
// ---------------------------------------------------------------------------

#[test]
fn version_folder_appends_arch_except_ge_proton() {
    assert_eq!(version_folder("wine-ge-8-26", "x86_64"), "wine-ge-8-26-x86_64");
    assert_eq!(version_folder("wine-ge-8-26", "i386"), "wine-ge-8-26-i386");
    assert_eq!(version_folder("GE-Proton9-20", "x86_64"), "GE-Proton9-20");
    // Já sufixado continua igual (idempotente).
    assert_eq!(
        version_folder("wine-ge-8-26-x86_64", "x86_64"),
        "wine-ge-8-26-x86_64"
    );
    assert_eq!(version_folder("staging", ""), "staging");
}

#[test]
fn normalize_wine_version_adds_system_arch_once() {
    assert_eq!(
        normalize_wine_version("wine-ge-8-26", "x86_64"),
        "wine-ge-8-26-x86_64"
    );
    assert_eq!(
        normalize_wine_version("wine-ge-8-26-x86_64", "x86_64"),
        "wine-ge-8-26-x86_64"
    );
    assert_eq!(
        normalize_wine_version("wine-ge-8-26-i386", "x86_64"),
        "wine-ge-8-26-i386"
    );
    assert_eq!(
        normalize_wine_version("GE-Proton9-20", "x86_64"),
        "GE-Proton9-20"
    );
}

#[test]
fn recommended_index_follows_lutris_chain() {
    let version = |version: &str, architecture: &str, default: bool| ApiWineVersion {
        version: version.into(),
        architecture: architecture.into(),
        url: "https://example.invalid/x.tar.xz".into(),
        default,
    };

    // default fora da primeira posição, mesma arquitetura.
    let versions = vec![
        version("a", "x86_64", false),
        version("b", "x86_64", true),
        version("c", "x86_64", false),
    ];
    assert_eq!(recommended_index(&versions), Some(1));

    // Sem default: primeira x86_64, mesmo que exista i386 default.
    let versions = vec![
        version("a", "i386", true),
        version("b", "x86_64", false),
        version("c", "x86_64", false),
    ];
    assert_eq!(recommended_index(&versions), Some(1));

    // Só i386 com default em máquina 64-bit: a default.
    let versions = vec![version("a", "i386", true), version("b", "i386", false)];
    assert_eq!(recommended_index(&versions), Some(0));

    // Vazio.
    assert_eq!(recommended_index(&[]), None);
}

#[test]
fn parse_api_versions_reads_versions_and_defaults_to_false() {
    let body = r#"{
        "versions": [
            {"version": "wine-ge-8-26", "architecture": "x86_64", "url": "https://x/a.tar.xz", "default": true},
            {"version": "wine-9", "architecture": "i386", "url": "https://x/b.tar.xz"}
        ]
    }"#;
    let versions = parse_api_versions(body).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].version, "wine-ge-8-26");
    assert_eq!(versions[0].architecture, "x86_64");
    assert!(versions[0].default);
    assert!(!versions[1].default);

    assert!(parse_api_versions("{}").unwrap().is_empty());
    assert!(matches!(
        parse_api_versions("isto não é json"),
        Err(LutrisError::Config(_))
    ));
}

#[test]
fn installed_wine_versions_is_empty_when_the_folder_is_absent() {
    let dir = tempfile::tempdir().unwrap();
    let lutris = dir.path().join("lutris-sem-runners");
    let paths = LutrisPaths {
        data_dir: lutris.clone(),
        config_dir: None,
        db_path: lutris.join("pga.db"),
        games_dir: None,
        runners_dir: None,
        coverart_dir: None,
        banners_dir: None,
        system_yml: None,
        flatpak: false,
    };
    assert!(installed_wine_versions(&paths).is_empty());
}

#[test]
fn required_space_uses_floor_and_five_times() {
    assert_eq!(required_space(Some(339_000_000)), FLOOR);
    assert_eq!(required_space(Some(1_000_000_000)), 5_000_000_000);
    assert_eq!(required_space(None), FLOOR);
    assert_eq!(required_space(Some(u64::MAX)), u64::MAX);
}

#[test]
fn archive_budget_uses_floor_and_four_times() {
    assert_eq!(archive_budget(None), 4 * GIB);
    assert_eq!(archive_budget(Some(512 * 1024 * 1024)), 4 * GIB);
    assert_eq!(archive_budget(Some(2 * GIB)), 8 * GIB);
}

#[test]
fn free_bytes_finds_existing_ancestor() {
    let dir = tempfile::tempdir().unwrap();
    assert!(free_bytes(dir.path()).unwrap() > 0);
    assert!(free_bytes(&dir.path().join("nao-existe/ainda")).unwrap() > 0);
}

#[test]
fn installed_wine_versions_classifies_layouts_and_ignores_temporaries() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let wine = paths.wine_runners_dir();

    write_executable(&wine.join("wine-a-x86_64/bin/wine"));
    write_executable(&wine.join("dw-proton-x86_64/files/bin/wine"));
    write_executable(&wine.join("wine-dist-x86_64/dist/bin/wine"));
    fs::create_dir_all(wine.join("wine-b-x86_64")).unwrap();
    write_executable(&wine.join("wine-ge-8-26/bin/wine"));
    write_executable(&wine.join("GE-Proton9-20/bin/wine"));
    fs::write(wine.join("arquivo-solto"), b"x").unwrap();
    fs::create_dir_all(wine.join(".download-orfao")).unwrap();

    let versions = installed_wine_versions(&paths);
    let find = |folder: &str| versions.iter().find(|v| v.folder == folder);

    assert_eq!(find("wine-a-x86_64").unwrap().health, InstallHealth::Complete);
    assert_eq!(
        find("dw-proton-x86_64").unwrap().health,
        InstallHealth::Complete
    );
    assert_eq!(
        find("wine-dist-x86_64").unwrap().health,
        InstallHealth::Complete
    );
    assert_eq!(
        find("wine-b-x86_64").unwrap().health,
        InstallHealth::Incomplete
    );

    let legacy = find("wine-ge-8-26").unwrap();
    assert_eq!(legacy.version, "wine-ge-8-26");
    assert_eq!(legacy.architecture, "x86_64");
    assert_eq!(legacy.health, InstallHealth::Complete);

    let proton = find("GE-Proton9-20").unwrap();
    assert_eq!(proton.version, "GE-Proton9-20");

    assert!(find("arquivo-solto").is_none());
    assert!(find(".download-orfao").is_none());
    assert!(find("wine-a-x86_64").unwrap().size_bytes > 0);
    assert_eq!(find("wine-b-x86_64").unwrap().size_bytes, 0);
}

#[test]
fn wine_version_usage_normalizes_and_routes_sentinels() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let wine = paths.wine_runners_dir();

    write_executable(&wine.join("wine-ge-8-26-x86_64/bin/wine"));
    write_executable(&wine.join("wine-staging-x86_64/bin/wine"));

    fs::write(
        wine.parent().unwrap().join("wine.yml"),
        "wine:\n  version: wine-staging\n",
    )
    .unwrap();

    let games_dir = paths.games_dir.as_ref().unwrap();
    let game_yaml = |name: &str, body: &str| -> PathBuf {
        let path = games_dir.join(name);
        fs::write(&path, body).unwrap();
        path
    };
    let alpha = game_yaml("alpha.yml", "wine:\n  version: wine-ge-8-26\n");
    let beta = game_yaml("beta.yml", "game:\n  exe: beta.exe\n");
    let gamma = game_yaml("gamma.yml", "wine:\n  version: ge-proton\n");
    let delta = game_yaml("delta.yml", "wine:\n  version: wine-ge-9\n");
    let system = game_yaml("system.yml", "wine:\n  version: system\n");

    let db = Connection::open(&paths.db_path).unwrap();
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
    for (id, name, runner, installed, config) in [
        (1, "Alpha", "wine", 1, Some(alpha.as_path())),
        (2, "Beta", "wine", 1, Some(beta.as_path())),
        (3, "Gamma", "wine", 1, Some(gamma.as_path())),
        (4, "Delta", "wine", 1, Some(delta.as_path())),
        (5, "Epsilon", "linux", 1, None),
        (6, "Zeta", "wine", 0, None),
        (7, "System", "wine", 1, Some(system.as_path())),
    ] {
        db.execute(
            "INSERT INTO games (id, name, slug, runner, installed, playtime, configpath)
             VALUES (?1, ?2, ?2, ?3, ?4, 0.0, ?5)",
            rusqlite::params![
                id,
                name,
                runner,
                installed,
                config.map(|path| path.to_string_lossy().into_owned())
            ],
        )
        .unwrap();
    }
    drop(db);

    let usage = wine_version_usage(&paths).unwrap();

    let alpha_usage = usage.by_folder.get("wine-ge-8-26-x86_64").unwrap();
    assert_eq!(alpha_usage.len(), 1);
    assert_eq!(alpha_usage[0].id, 1);

    let beta_usage = usage.by_folder.get("wine-staging-x86_64").unwrap();
    assert_eq!(beta_usage.len(), 1);
    assert_eq!(beta_usage[0].id, 2);

    let mut unspecified: Vec<i64> = usage.unspecified.iter().map(|game| game.id).collect();
    unspecified.sort_unstable();
    assert_eq!(unspecified, vec![3, 4, 7]);
    assert_eq!(usage.by_folder.len(), 2);
    assert!(!usage.by_folder.contains_key("ge-proton-x86_64"));
}

// ---------------------------------------------------------------------------
// Task 2: extração
// ---------------------------------------------------------------------------

fn assert_staged_wine(staging: &Path, relative: &str) {
    let wine = staging.join(relative);
    assert!(wine.exists(), "{} não existe", wine.display());
    let mode = fs::metadata(&wine).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111, "bin/wine perdeu o bit de execução");
}

#[test]
fn stage_archive_accepts_all_three_wine_layouts() {
    for relative in ["bin/wine", "dist/bin/wine", "files/bin/wine"] {
        let (dir, staging, result) =
            stage_entries(&[Entry::File(relative, b"#!/bin/sh\n", 0o755)], Some(1));
        result.unwrap();
        assert_staged_wine(&staging, relative);
        drop(dir);
    }

    // Layout com um único diretório raiz é promovido (merge_single).
    let (dir, staging, result) = stage_entries(
        &[
            Entry::Dir("wine-root", 0o755),
            Entry::File("wine-root/bin/wine", b"#!/bin/sh\n", 0o755),
        ],
        Some(1),
    );
    result.unwrap();
    assert_staged_wine(&staging, "bin/wine");
    assert!(!staging.join("wine-root").exists());
    drop(dir);
}

#[test]
fn stage_archive_rejects_archives_without_wine() {
    let (dir, staging, result) = stage_entries(
        &[Entry::File("share/readme.txt", b"nada", 0o644)],
        Some(1),
    );
    assert!(matches!(result, Err(LutrisError::RunnerArchive(_))));
    assert!(!staging.exists());
    drop(dir);
}

#[test]
fn stage_archive_accepts_internal_links_and_rejects_escaping_ones() {
    let (dir, staging, result) = stage_entries(
        &[
            Entry::File("bin/wine", b"#!/bin/sh\n", 0o755),
            Entry::Symlink("files/bin/wine", "../../bin/wine"),
            Entry::Hardlink("bin/wine2", "bin/wine"),
        ],
        Some(1),
    );
    result.unwrap();
    assert!(staging.join("bin/wine2").exists());
    assert!(staging.join("files/bin/wine").is_symlink());
    drop(dir);

    let escaping: Vec<Vec<Entry<'_>>> = vec![
        vec![Entry::Symlink("bin/wine", "/etc/passwd")],
        vec![Entry::Symlink("bin/wine", "../../fora")],
        vec![Entry::Hardlink("bin/wine", "../fora")],
        vec![Entry::Fifo("bin/fifo")],
    ];
    for entries in escaping {
        let (dir, staging, result) = stage_entries(&entries, Some(1));
        assert!(
            matches!(result, Err(LutrisError::RunnerArchive(_))),
            "entrada insegura foi aceita"
        );
        assert!(!staging.exists(), "staging ficou para trás");
        drop(dir);
    }
}

#[test]
fn stage_archive_keeps_executable_and_strips_setuid() {
    let (dir, staging, result) =
        stage_entries(&[Entry::File("bin/wine", b"#!/bin/sh\n", 0o4755)], Some(1));
    result.unwrap();
    let mode = fs::metadata(staging.join("bin/wine"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o6000, 0, "setuid/setgid não foram removidos");
    assert_eq!(mode & 0o111, 0o111);
    drop(dir);
}

#[test]
fn stage_archive_respects_budget_and_cancellation() {
    let archive = archive_with(&[("bin/wine", &[b'x'; 100], 0o755)]);
    let dir = tempfile::tempdir().unwrap();
    let staging = dir.path().join("staging");
    let cancel = AtomicBool::new(false);

    let result = stage_archive_with_budget(archive.path(), &staging, 10, &cancel);
    assert!(matches!(result, Err(LutrisError::RunnerArchive(_))));
    assert!(!staging.exists());

    let archive = archive_with(&[("bin/wine", b"#!/bin/sh\n", 0o755)]);
    let staging = dir.path().join("staging-cancel");
    let cancel = AtomicBool::new(true);
    let result = stage_archive(archive.path(), &staging, None, &cancel);
    let error = result.as_ref().err().unwrap();
    assert!(is_cancellation(error));
    assert!(!staging.exists());
}

// ---------------------------------------------------------------------------
// Task 2: publicação
// ---------------------------------------------------------------------------

#[test]
fn publish_staged_moves_staging_into_place() {
    let dir = tempfile::tempdir().unwrap();
    let staged = dir.path().join("staged");
    let final_dir = dir.path().join("final");
    fs::create_dir_all(&staged).unwrap();
    fs::write(staged.join("wine"), b"bin").unwrap();

    publish_staged(&staged, &final_dir).unwrap();

    assert!(!staged.exists());
    assert_eq!(fs::read(final_dir.join("wine")).unwrap(), b"bin");
}

#[test]
fn publish_staged_refuses_existing_destination() {
    let dir = tempfile::tempdir().unwrap();
    let staged = dir.path().join("staged");
    let final_dir = dir.path().join("final");
    fs::create_dir_all(&staged).unwrap();
    fs::create_dir_all(&final_dir).unwrap();
    fs::write(staged.join("novo"), b"novo").unwrap();
    fs::write(final_dir.join("antigo"), b"antigo").unwrap();

    let result = publish_staged(&staged, &final_dir);
    assert!(result.is_err());
    assert!(staged.join("novo").exists(), "staging foi tocado no erro");
    assert!(final_dir.join("antigo").exists());
    assert!(!final_dir.join("novo").exists());
}

// ---------------------------------------------------------------------------
// Task 2: remoção e limpeza
// ---------------------------------------------------------------------------

#[test]
fn remove_wine_version_with_injects_trash_and_guards() {
    let (_dir, paths) = wine_paths();
    let folder = "wine-a-x86_64";
    let path = paths.wine_runners_dir().join(folder);

    let mut recorded: Option<PathBuf> = None;
    remove_wine_version_with(&paths, folder, false, |target| {
        recorded = Some(target.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert_eq!(recorded.as_deref(), Some(path.as_path()));
    assert!(path.exists(), "o Deck não pode apagar a pasta por conta própria");

    let result = remove_wine_version_with(&paths, folder, false, |_| {
        Err(LutrisError::RunnerTrash("lixeira indisponível".into()))
    });
    assert!(matches!(result, Err(LutrisError::RunnerTrash(_))));

    let result = remove_wine_version_with(&paths, folder, true, |_| Ok(()));
    assert!(matches!(result, Err(LutrisError::AlreadyRunning)));

    let result = remove_wine_version_guarded(&paths, folder, false, true, |_| Ok(()));
    assert!(matches!(result, Err(LutrisError::RunnerLutrisRunning)));

    let result = remove_wine_version_with(&paths, "../fora", false, |_| Ok(()));
    assert!(matches!(result, Err(LutrisError::InvalidPath(_))));

    let result = remove_wine_version_with(&paths, "wine-ausente-x86_64", false, |_| Ok(()));
    assert!(matches!(result, Err(LutrisError::RunnerNotFound(_))));

    symlink(&path, paths.wine_runners_dir().join("wine-link-x86_64")).unwrap();
    let result = remove_wine_version_with(&paths, "wine-link-x86_64", false, |_| Ok(()));
    assert!(matches!(result, Err(LutrisError::InvalidPath(_))));
}

#[test]
fn remove_checked_refuses_cross_device() {
    let (_dir, paths) = wine_paths();
    let folder = "wine-a-x86_64";
    let path = paths.wine_runners_dir().join(folder);

    let mut called = false;
    let result = remove_wine_version_checked(
        &paths,
        folder,
        false,
        false,
        |candidate| {
            Ok(if candidate.ends_with("Trash") { 7 } else { 9 })
        },
        |_| {
            called = true;
            Ok(())
        },
    );
    assert!(matches!(result, Err(LutrisError::RunnerTrash(_))));
    assert!(!called, "a lixeira foi chamada em cross-device");
    assert!(path.exists());

    let result = remove_wine_version_checked(&paths, folder, false, false, |_| Ok(7), |_| Ok(()));
    assert!(result.is_ok());
}

#[test]
fn same_filesystem_with_compares_devices() {
    let a = Path::new("/um");
    let b = Path::new("/dois");

    assert!(same_filesystem_with(a, b, |_| Ok(5)));
    assert!(!same_filesystem_with(a, b, |path| {
        Ok(if path == a { 5 } else { 6 })
    }));
    assert!(!same_filesystem_with(a, b, |_| {
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    }));
}

#[test]
fn cleanup_orphans_removes_only_old_temporaries() {
    let dir = tempfile::tempdir().unwrap();
    let wine = dir.path().join("wine");
    fs::create_dir_all(&wine).unwrap();

    let old_download = wine.join(".download-old");
    fs::write(&old_download, b"x").unwrap();
    let old_install = wine.join(".install-old");
    fs::create_dir_all(&old_install).unwrap();
    fs::write(old_install.join("resto"), b"x").unwrap();
    let fresh = wine.join(".download-fresh");
    fs::write(&fresh, b"x").unwrap();
    let version = wine.join("wine-z-x86_64");
    fs::create_dir_all(&version).unwrap();
    write_executable(&version.join("bin/wine"));

    set_age(&old_download, 90_000);
    set_age(&old_install, 90_000);

    cleanup_orphans(&wine, SystemTime::now()).unwrap();

    assert!(!old_download.exists());
    assert!(!old_install.exists());
    assert!(fresh.exists(), "temporário recente não pode ser apagado");
    assert!(version.join("bin/wine").exists(), "versão real foi tocada");
}

fn set_age(path: &Path, seconds: u64) {
    let time = SystemTime::now() - Duration::from_secs(seconds);
    let file = fs::OpenOptions::new().read(true).open(path).unwrap();
    file.set_times(fs::FileTimes::new().set_modified(time))
        .unwrap();
}

// ---------------------------------------------------------------------------
// Task 2: validação do install
// ---------------------------------------------------------------------------

#[test]
fn install_wine_version_validates_inputs_without_touching_disk() {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = dir.path().join("lutris-nao-criado");
    let paths = LutrisPaths {
        data_dir: data_dir.clone(),
        config_dir: None,
        db_path: data_dir.join("pga.db"),
        games_dir: None,
        runners_dir: None,
        coverart_dir: None,
        banners_dir: None,
        system_yml: None,
        flatpak: false,
    };
    let cancel = AtomicBool::new(false);

    let result = install_wine_version(&paths, "../fora", "https://x/y.tar.xz", |_| {}, &cancel);
    assert!(matches!(result, Err(LutrisError::InvalidPath(_))));
    assert!(!data_dir.exists());

    let result = install_wine_version(&paths, "wine-x-x86_64", "http://x/y.tar.xz", |_| {}, &cancel);
    assert!(matches!(result, Err(LutrisError::Config(_))));
    assert!(!data_dir.exists());

    let result = install_wine_version(&paths, "wine-x-x86_64", "https://x/y.tar.gz", |_| {}, &cancel);
    assert!(matches!(result, Err(LutrisError::Config(_))));
    assert!(!data_dir.exists());

    // Cancelamento antes de qualquer escrita de versão.
    let result = install_wine_version(&paths, "wine-x-x86_64", "https://x/y.tar.xz", |_| {}, &AtomicBool::new(true));
    assert!(is_cancellation(result.as_ref().err().unwrap()));
    assert!(!paths.wine_runners_dir().join("wine-x-x86_64").exists());
}

// Mantém `Ordering` importado para clareza do uso de flags em testes.
#[test]
fn cancel_flag_uses_relaxed_ordering() {
    let flag = AtomicBool::new(false);
    assert!(!flag.load(Ordering::Relaxed));
    flag.store(true, Ordering::Relaxed);
    assert!(flag.load(Ordering::Relaxed));
}
