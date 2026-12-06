use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::db::Library;
use crate::db_write;
use crate::error::{LutrisError, Result};
use crate::model::SessionRecord;
use crate::paths::LutrisPaths;

const FILE_MODE: u32 = 0o600;

/// Uma linha da prévia de sincronização.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaytimePreview {
    pub game_id: i64,
    pub name: String,
    /// Tempo que o Lutris já tem (segundos), incluindo syncs anteriores.
    pub db_seconds: f64,
    /// Tempo pendente no journal do Deck (milissegundos).
    pub pending_ms: u64,
    /// Como ficaria o total depois do sync (segundos).
    pub new_seconds: f64,
    pub last_ended_at: Option<i64>,
}

/// Resultado de um sync.
#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlaytimeSyncResult {
    pub games: usize,
    pub sessions: usize,
    pub added_ms: u64,
    pub skipped_sessions: usize,
}

#[derive(Default)]
struct Group {
    pending_ms: u64,
    last_ended_at: i64,
    sessions: Vec<PendingSession>,
}

struct PendingSession {
    hash: String,
    ended_at: i64,
    duration_ms: u64,
}

/// Lê o journal do Deck e remove o que já está no ledger.
///
/// A identidade é um hash estável de `(game_id, started_at, ended_at,
/// duration_ms, log_path)`, então sessões idênticas contam uma vez só e um
/// relógio que voltou não faz o Deck reaplicar nada.
pub fn pending_sessions(sessions: &Path, ledger: &Path) -> Result<Vec<SessionRecord>> {
    let applied = applied_hashes(ledger)?;
    let text = match fs::read_to_string(sessions) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };

    let mut seen = HashSet::new();
    let mut pending = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(record) = serde_json::from_str::<SessionRecord>(line) else {
            continue;
        };
        let hash = session_hash(&record);
        if applied.contains(&hash) || !seen.insert(hash) {
            continue;
        }
        pending.push(record);
    }
    Ok(pending)
}

/// Prévia por jogo, sem escrever em nada.
pub fn preview(
    paths: &LutrisPaths,
    sessions: &Path,
    ledger: &Path,
) -> Result<Vec<PlaytimePreview>> {
    let library = Library::open(paths.clone())?;
    let games = library.games()?;
    let mut totals: HashMap<i64, (u64, i64)> = HashMap::new();
    for record in pending_sessions(sessions, ledger)? {
        let entry = totals.entry(record.game_id).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(record.duration_ms);
        entry.1 = entry.1.max(record.ended_at);
    }

    let mut preview = Vec::new();
    for game in games {
        let Some((pending_ms, last_ended_at)) = totals.get(&game.id).copied() else {
            continue;
        };
        let db_seconds = game.playtime_seconds;
        preview.push(PlaytimePreview {
            game_id: game.id,
            name: game.name,
            db_seconds,
            pending_ms,
            new_seconds: db_seconds + pending_ms as f64 / 1000.0,
            last_ended_at: Some(last_ended_at),
        });
    }
    preview.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(preview)
}

/// Sincroniza o journal para `games.playtime`/`games.lastplayed`.
///
/// Sem pendências, devolve zero **sem** backup nem transação. Sessões de jogos
/// removidos viram `skipped_sessions` e não bloqueiam o resto.
pub fn sync(
    paths: &LutrisPaths,
    sessions: &Path,
    ledger: &Path,
    backup_dir: &Path,
    game_running: bool,
) -> Result<PlaytimeSyncResult> {
    if paths.lutris_running() {
        return Err(LutrisError::PlaytimeLutrisRunning);
    }
    if game_running {
        return Err(LutrisError::PlaytimeGameRunning);
    }

    let pending = pending_sessions(sessions, ledger)?;
    if pending.is_empty() {
        return Ok(PlaytimeSyncResult::default());
    }

    let games = Library::open(paths.clone())?.games()?;
    let known: HashSet<i64> = games.iter().map(|game| game.id).collect();
    let mut groups: HashMap<i64, Group> = HashMap::new();
    let mut skipped = Vec::new();
    for record in pending {
        let hash = session_hash(&record);
        if !known.contains(&record.game_id) {
            skipped.push(hash);
            continue;
        }
        let group = groups.entry(record.game_id).or_default();
        group.pending_ms = group.pending_ms.saturating_add(record.duration_ms);
        group.last_ended_at = group.last_ended_at.max(record.ended_at);
        group.sessions.push(PendingSession {
            hash,
            ended_at: record.ended_at,
            duration_ms: record.duration_ms,
        });
    }

    if groups.is_empty() {
        let skipped_sessions = skipped.len();
        mark_skipped(ledger, &skipped)?;
        return Ok(PlaytimeSyncResult {
            skipped_sessions,
            ..PlaytimeSyncResult::default()
        });
    }

    let _lock = db_write::WriteLock::acquire(&LutrisPaths::deck_data_dir())?;

    check_journal_mode(&paths.db_path)?;
    if ledger.exists() {
        check_journal_mode(ledger)?;
    }

    let backup = db_write::backup_database(&paths.db_path, backup_dir)?;
    ensure_ledger(ledger)?;

    let mut result = PlaytimeSyncResult::default();
    let outcome = apply(paths, ledger, &groups, &mut result);
    match outcome {
        Ok(()) => {
            result.skipped_sessions = skipped.len();
            Ok(result)
        }
        Err(error) => {
            // A transação já foi desfeita ao dropar a conexão; o backup cobre
            // qualquer escrita parcial que tenha escapado.
            match db_write::restore_database(&paths.db_path, &backup) {
                Ok(()) => Err(error),
                Err(restore_error) => Err(LutrisError::Config(format!(
                    "{error}; também falhou ao restaurar o pga.db: {restore_error}"
                ))),
            }
        }
    }
}

fn apply(
    paths: &LutrisPaths,
    ledger: &Path,
    groups: &HashMap<i64, Group>,
    result: &mut PlaytimeSyncResult,
) -> Result<()> {
    let mut conn = Connection::open_with_flags(
        &paths.db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(2))?;
    conn.execute("ATTACH DATABASE ?1 AS deck", [ledger.to_string_lossy()])?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (game_id, group) in groups {
        let hours = group.pending_ms as f64 / 3_600_000.0;
        let changed = tx.execute(
            "UPDATE games SET playtime = COALESCE(playtime, 0) + ?1,
                              lastplayed = MAX(COALESCE(lastplayed, 0), ?2)
             WHERE id = ?3",
            params![hours, group.last_ended_at, game_id],
        )?;
        if changed == 0 {
            for session in &group.sessions {
                insert_applied(&tx, session, *game_id, true)?;
            }
            result.skipped_sessions += group.sessions.len();
            continue;
        }

        tx.execute(
            "INSERT INTO deck.playtime_sync (game_id, synced_ms, last_ended_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(game_id) DO UPDATE SET
               synced_ms = playtime_sync.synced_ms + excluded.synced_ms,
               last_ended_at = MAX(playtime_sync.last_ended_at, excluded.last_ended_at)",
            params![game_id, group.pending_ms as i64, group.last_ended_at],
        )?;
        for session in &group.sessions {
            insert_applied(&tx, session, *game_id, false)?;
        }
        result.games += 1;
        result.sessions += group.sessions.len();
        result.added_ms = result.added_ms.saturating_add(group.pending_ms);
    }
    tx.commit()?;
    let _ = conn.execute_batch("DETACH DATABASE deck");
    Ok(())
}

fn insert_applied(
    tx: &rusqlite::Transaction<'_>,
    session: &PendingSession,
    game_id: i64,
    skipped: bool,
) -> Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO deck.applied_sessions
             (hash, game_id, ended_at, duration_ms, skipped)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            session.hash,
            game_id,
            session.ended_at,
            session.duration_ms as i64,
            skipped as i64
        ],
    )?;
    Ok(())
}

fn mark_skipped(ledger: &Path, hashes: &[String]) -> Result<()> {
    if hashes.is_empty() {
        return Ok(());
    }
    let mut conn = open_ledger(ledger)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for hash in hashes {
        tx.execute(
            "INSERT OR IGNORE INTO applied_sessions (hash, game_id, ended_at, duration_ms, skipped)
             VALUES (?1, 0, 0, 0, 1)",
            [hash],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn applied_hashes(ledger: &Path) -> Result<HashSet<String>> {
    if !ledger.exists() {
        return Ok(HashSet::new());
    }
    let conn = Connection::open_with_flags(
        ledger,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(2))?;
    if !table_exists(&conn, "applied_sessions")? {
        return Ok(HashSet::new());
    }
    let mut stmt = conn.prepare("SELECT hash FROM applied_sessions")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut hashes = HashSet::new();
    for hash in rows {
        hashes.insert(hash?);
    }
    Ok(hashes)
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [table],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn check_journal_mode(path: &Path) -> Result<()> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mode = db_write::journal_mode(&conn)?;
    if mode == "wal" {
        return Err(LutrisError::PlaytimeJournalModeUnsupported(
            path.to_string_lossy().into_owned(),
        ));
    }
    Ok(())
}

fn open_ledger(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let existed = path.exists();
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(2))?;
    if !existed {
        fs::set_permissions(path, fs::Permissions::from_mode(FILE_MODE))?;
    }
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS playtime_sync (
             game_id INTEGER PRIMARY KEY,
             synced_ms INTEGER NOT NULL DEFAULT 0,
             last_ended_at INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE IF NOT EXISTS applied_sessions (
             hash TEXT PRIMARY KEY,
             game_id INTEGER NOT NULL,
             ended_at INTEGER NOT NULL,
             duration_ms INTEGER NOT NULL,
             skipped INTEGER NOT NULL DEFAULT 0
         );",
    )?;
    Ok(conn)
}

fn ensure_ledger(path: &Path) -> Result<()> {
    let conn = open_ledger(path)?;
    let mode = db_write::journal_mode(&conn)?;
    if mode == "wal" {
        return Err(LutrisError::PlaytimeJournalModeUnsupported(
            path.to_string_lossy().into_owned(),
        ));
    }
    conn.execute_batch("PRAGMA journal_mode=delete;")?;
    Ok(())
}

fn session_hash(record: &SessionRecord) -> String {
    let mut hasher = Sha256::new();
    hasher.update(record.game_id.to_le_bytes());
    hasher.update(record.started_at.to_le_bytes());
    hasher.update(record.ended_at.to_le_bytes());
    hasher.update(record.duration_ms.to_le_bytes());
    hasher.update(record.log_path.as_deref().unwrap_or("").as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Caminho padrão do ledger, usado pela casca Tauri.
pub fn ledger_path() -> PathBuf {
    LutrisPaths::deck_data_dir().join("playtime-sync.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_and_distinguishes_sessions() {
        let record = record(1, 10, 20, 1000, Some("/tmp/a"));
        assert_eq!(session_hash(&record), session_hash(&record.clone()));
        let mut other = record.clone();
        other.duration_ms = 1001;
        assert_ne!(session_hash(&record), session_hash(&other));
    }

    fn record(
        game_id: i64,
        started_at: i64,
        ended_at: i64,
        duration_ms: u64,
        log_path: Option<&str>,
    ) -> SessionRecord {
        SessionRecord {
            game_id,
            game_name: "Game".into(),
            started_at,
            ended_at,
            duration_ms,
            exit_code: None,
            log_path: log_path.map(|path| path.to_string()),
        }
    }
}
