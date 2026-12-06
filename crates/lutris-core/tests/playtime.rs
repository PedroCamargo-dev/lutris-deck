use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use lutris_core::model::SessionRecord;
use lutris_core::paths::LutrisPaths;
use lutris_core::playtime;
use rusqlite::Connection;

fn paths_at(root: &Path) -> LutrisPaths {
    let lutris = root.join("lutris");
    std::fs::create_dir_all(lutris.join("games")).unwrap();
    let db = Connection::open(lutris.join("pga.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE games (
             id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT,
             platform TEXT, year INTEGER, directory TEXT, playtime REAL,
             lastplayed INTEGER, installed INTEGER, installed_at INTEGER,
             service TEXT, configpath TEXT
         );
         INSERT INTO games (id, name, slug, runner, playtime, lastplayed, installed)
             VALUES (1, 'Alpha', 'alpha', 'wine', 0.5, 100, 1);
         INSERT INTO games (id, name, slug, runner, playtime, lastplayed, installed)
             VALUES (2, 'Beta', 'beta', 'linux', 0.0, NULL, 0);",
    )
    .unwrap();
    drop(db);
    LutrisPaths {
        data_dir: lutris.clone(),
        config_dir: Some(lutris.clone()),
        db_path: lutris.join("pga.db"),
        games_dir: Some(lutris.join("games")),
        runners_dir: None,
        coverart_dir: None,
        banners_dir: None,
        system_yml: None,
        flatpak: false,
    }
}

fn record(game_id: i64, started_at: i64, ended_at: i64, duration_ms: u64) -> SessionRecord {
    SessionRecord {
        game_id,
        game_name: format!("Game {game_id}"),
        started_at,
        ended_at,
        duration_ms,
        exit_code: Some(0),
        log_path: Some(format!("/tmp/{game_id}-{ended_at}.log")),
    }
}

fn write_sessions(path: &Path, records: &[SessionRecord]) {
    let mut text = String::new();
    for record in records {
        text.push_str(&serde_json::to_string(record).unwrap());
        text.push('\n');
    }
    std::fs::write(path, text).unwrap();
}

fn playtime_hours(db: &Path, id: i64) -> f64 {
    let conn = Connection::open(db).unwrap();
    conn.query_row("SELECT playtime FROM games WHERE id = ?1", [id], |row| {
        row.get(0)
    })
    .unwrap()
}

fn lastplayed(db: &Path, id: i64) -> Option<i64> {
    let conn = Connection::open(db).unwrap();
    conn.query_row("SELECT lastplayed FROM games WHERE id = ?1", [id], |row| {
        row.get(0)
    })
    .unwrap()
}

fn applied_count(ledger: &Path) -> i64 {
    if !ledger.exists() {
        return 0;
    }
    let conn = Connection::open(ledger).unwrap();
    conn.query_row("SELECT COUNT(*) FROM applied_sessions", [], |row| row.get(0))
        .unwrap()
}

fn backups(dir: &Path) -> Vec<PathBuf> {
    match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
        Err(_) => Vec::new(),
    }
}

#[test]
fn pending_skips_applied_and_duplicate_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions.jsonl");
    let ledger = dir.path().join("ledger.db");
    let first = record(1, 10, 20, 1000);
    write_sessions(&sessions, &[first.clone(), record(1, 30, 40, 2000), first.clone()]);

    // Marca a primeira sessão como aplicada no formato do ledger.
    playtime::sync(
        &paths_at(dir.path()),
        &sessions,
        &ledger,
        &dir.path().join("backups"),
        false,
    )
    .unwrap();
    assert_eq!(applied_count(&ledger), 2, "sessão duplicada conta uma vez");
    let pending = playtime::pending_sessions(&sessions, &ledger).unwrap();
    assert!(pending.is_empty());

    let dir2 = tempfile::tempdir().unwrap();
    let sessions2 = dir2.path().join("sessions.jsonl");
    write_sessions(&sessions2, &[first]);
    assert_eq!(
        playtime::pending_sessions(&sessions2, &dir2.path().join("none.db"))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn preview_reports_db_pending_and_new_totals() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let sessions = dir.path().join("sessions.jsonl");
    write_sessions(
        &sessions,
        &[record(1, 10, 20, 3_600_000), record(99, 30, 40, 5000)],
    );

    let preview = playtime::preview(&paths, &sessions, &dir.path().join("none.db")).unwrap();
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].game_id, 1);
    assert_eq!(preview[0].db_seconds, 1800.0);
    assert_eq!(preview[0].pending_ms, 3_600_000);
    assert_eq!(preview[0].new_seconds, 5400.0);
    assert_eq!(preview[0].last_ended_at, Some(20));
}

#[test]
fn sync_writes_hours_and_lastplayed_once() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let sessions = dir.path().join("sessions.jsonl");
    let ledger = dir.path().join("ledger.db");
    let backup_dir = dir.path().join("backups");
    write_sessions(&sessions, &[record(1, 10, 2000, 3_600_000)]);

    let first = playtime::sync(&paths, &sessions, &ledger, &backup_dir, false).unwrap();
    assert_eq!(first.games, 1);
    assert_eq!(first.sessions, 1);
    assert_eq!(first.added_ms, 3_600_000);
    assert_eq!(playtime_hours(&paths.db_path, 1), 1.5);
    assert_eq!(lastplayed(&paths.db_path, 1), Some(2000));
    assert_eq!(
        std::fs::metadata(&ledger).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(applied_count(&ledger), 1);

    let backups_before = backups(&backup_dir).len();
    let second = playtime::sync(&paths, &sessions, &ledger, &backup_dir, false).unwrap();
    assert_eq!(second, playtime::PlaytimeSyncResult::default());
    assert_eq!(backups(&backup_dir).len(), backups_before);
    assert_eq!(playtime_hours(&paths.db_path, 1), 1.5);
}

#[test]
fn sync_records_skipped_sessions_without_touching_pga() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let sessions = dir.path().join("sessions.jsonl");
    let ledger = dir.path().join("ledger.db");
    let backup_dir = dir.path().join("backups");
    write_sessions(&sessions, &[record(99, 10, 20, 5000)]);

    let result = playtime::sync(&paths, &sessions, &ledger, &backup_dir, false).unwrap();
    assert_eq!(result.skipped_sessions, 1);
    assert_eq!(result.sessions, 0);
    assert!(backups(&backup_dir).is_empty());
    assert_eq!(applied_count(&ledger), 1);
    assert_eq!(playtime_hours(&paths.db_path, 1), 0.5);

    let again = playtime::sync(&paths, &sessions, &ledger, &backup_dir, false).unwrap();
    assert_eq!(again, playtime::PlaytimeSyncResult::default());
}

#[test]
fn sync_rolls_back_on_update_failure() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let sessions = dir.path().join("sessions.jsonl");
    let ledger = dir.path().join("ledger.db");
    let backup_dir = dir.path().join("backups");
    write_sessions(&sessions, &[record(1, 10, 20, 3_600_000)]);
    {
        let conn = Connection::open(&paths.db_path).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER abort_update BEFORE UPDATE ON games
             BEGIN SELECT RAISE(ABORT, 'boom'); END;",
        )
        .unwrap();
    }

    let error = playtime::sync(&paths, &sessions, &ledger, &backup_dir, false).unwrap_err();
    assert!(error.to_string().contains("boom"), "{error}");
    assert_eq!(playtime_hours(&paths.db_path, 1), 0.5);
    assert_eq!(lastplayed(&paths.db_path, 1), Some(100));
    assert_eq!(applied_count(&ledger), 0);
}

#[test]
fn sync_refuses_wal_and_game_running() {
    let dir = tempfile::tempdir().unwrap();
    let paths = paths_at(dir.path());
    let sessions = dir.path().join("sessions.jsonl");
    let ledger = dir.path().join("ledger.db");
    let backup_dir = dir.path().join("backups");
    write_sessions(&sessions, &[record(1, 10, 20, 1000)]);

    let error = playtime::sync(&paths, &sessions, &ledger, &backup_dir, true).unwrap_err();
    assert_eq!(error.code(), "playtime_game_running");

    {
        let conn = Connection::open(&paths.db_path).unwrap();
        let mode: String = conn
            .query_row("PRAGMA journal_mode=wal", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }
    let error = playtime::sync(&paths, &sessions, &ledger, &backup_dir, false).unwrap_err();
    assert_eq!(error.code(), "playtime_journal_mode_unsupported");
    assert!(backups(&backup_dir).is_empty());
}
