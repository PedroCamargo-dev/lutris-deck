use std::os::unix::fs::PermissionsExt;

use lutris_core::db_write;
use rusqlite::Connection;

fn fixture(dir: &std::path::Path) -> std::path::PathBuf {
    let db = dir.join("pga.db");
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch(
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, playtime REAL);
         INSERT INTO games (id, name, playtime) VALUES (1, 'Alpha', 0.5);",
    )
    .unwrap();
    db
}

#[test]
fn backup_is_a_consistent_private_copy() {
    let dir = tempfile::tempdir().unwrap();
    let db = fixture(dir.path());
    let backups = dir.path().join("backups");
    let backup = db_write::backup_database(&db, &backups).unwrap();

    assert_eq!(
        std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let conn = Connection::open(&backup).unwrap();
    let hours: f64 = conn
        .query_row("SELECT playtime FROM games WHERE id = 1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(hours, 0.5);
}

#[test]
fn restore_validates_and_removes_sidecars() {
    let dir = tempfile::tempdir().unwrap();
    let db = fixture(dir.path());
    let backups = dir.path().join("backups");
    let backup = db_write::backup_database(&db, &backups).unwrap();

    {
        let conn = Connection::open(&db).unwrap();
        conn.execute("UPDATE games SET playtime = 9.0 WHERE id = 1", [])
            .unwrap();
    }
    std::fs::write(format!("{}-wal", db.display()), b"stale").unwrap();
    std::fs::write(format!("{}-shm", db.display()), b"stale").unwrap();

    db_write::restore_database(&db, &backup).unwrap();

    assert!(!std::path::Path::new(&format!("{}-wal", db.display())).exists());
    assert!(!std::path::Path::new(&format!("{}-shm", db.display())).exists());
    let conn = Connection::open(&db).unwrap();
    let hours: f64 = conn
        .query_row("SELECT playtime FROM games WHERE id = 1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(hours, 0.5);
}

#[test]
fn restore_rejects_a_corrupt_backup() {
    let dir = tempfile::tempdir().unwrap();
    let db = fixture(dir.path());
    let corrupt = dir.path().join("corrupt.db");
    std::fs::write(&corrupt, b"not a database").unwrap();

    assert!(db_write::restore_database(&db, &corrupt).is_err());
}

#[test]
fn write_lock_is_exclusive() {
    let dir = tempfile::tempdir().unwrap();
    let first = db_write::WriteLock::acquire(dir.path()).unwrap();
    assert!(db_write::WriteLock::try_acquire(dir.path()).unwrap().is_none());
    drop(first);
    assert!(db_write::WriteLock::try_acquire(dir.path()).unwrap().is_some());
}
