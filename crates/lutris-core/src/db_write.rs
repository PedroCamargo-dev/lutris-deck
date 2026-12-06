use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags};

use crate::error::{LutrisError, Result};

const FILE_MODE: u32 = 0o600;

/// Lock exclusivo para qualquer escrita no `pga.db`.
///
/// Um `flock` de arquivo serializa add local, add ROM, importação de ROMs e o
/// sync de playtime, inclusive entre instâncias do Deck. O lock é liberado no
/// `Drop`.
pub struct WriteLock {
    _file: File,
}

impl WriteLock {
    pub fn acquire(data_dir: &Path) -> Result<Self> {
        fs::create_dir_all(data_dir)?;
        let path = lock_path(data_dir);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .mode(FILE_MODE)
            .open(&path)?;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
        if rc != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self { _file: file })
    }

    /// Variante não bloqueante usada em testes e diagnósticos.
    pub fn try_acquire(data_dir: &Path) -> Result<Option<Self>> {
        fs::create_dir_all(data_dir)?;
        let path = lock_path(data_dir);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .mode(FILE_MODE)
            .open(&path)?;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc == 0 {
            return Ok(Some(Self { _file: file }));
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::EWOULDBLOCK) {
            return Ok(None);
        }
        Err(error.into())
    }
}

impl Drop for WriteLock {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self._file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

fn lock_path(data_dir: &Path) -> PathBuf {
    data_dir.join("pga-write.lock")
}

fn sync_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}

/// Lê o `journal_mode` efetivo do banco.
pub fn journal_mode(conn: &Connection) -> Result<String> {
    let mode = conn.query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0))?;
    Ok(mode.to_lowercase())
}

/// Cria uma cópia consistente do `pga.db` com `VACUUM INTO`.
///
/// Diferente de `fs::copy`, o backup não depende do estado do WAL: o SQLite
/// materializa um banco fechado, íntegro e independente.
pub fn backup_database(db_path: &Path, backup_dir: &Path) -> Result<PathBuf> {
    if !db_path.is_file() {
        return Err(LutrisError::Config(format!(
            "pga.db não encontrado em {}",
            db_path.display()
        )));
    }
    fs::create_dir_all(backup_dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let backup = backup_dir.join(format!("pga.db-{stamp}"));
    if backup.exists() {
        return Err(LutrisError::Config(format!(
            "o backup já existe: {}",
            backup.display()
        )));
    }

    {
        let conn = Connection::open_with_flags(
            db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_secs(2))?;
        let target = backup.to_string_lossy().into_owned();
        conn.execute("VACUUM INTO ?1", [target])?;
    }

    fs::set_permissions(&backup, fs::Permissions::from_mode(FILE_MODE))?;
    File::open(&backup)?.sync_all()?;
    sync_parent(&backup)?;
    Ok(backup)
}

/// Restaura um backup validando a integridade e removendo `-wal`/`-shm`.
pub fn restore_database(db_path: &Path, backup: &Path) -> Result<()> {
    {
        let conn = Connection::open_with_flags(
            backup,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let check: String =
            conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if check != "ok" {
            return Err(LutrisError::Config(format!(
                "o backup está corrompido: {check}"
            )));
        }
    }

    let mode = fs::metadata(db_path)
        .map(|metadata| metadata.permissions().mode() & 0o777)
        .unwrap_or(FILE_MODE);
    let temp = db_path.with_file_name(format!(
        ".{}.restore.{}",
        db_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "pga.db".into()),
        std::process::id()
    ));
    fs::copy(backup, &temp)?;
    fs::set_permissions(&temp, fs::Permissions::from_mode(mode))?;
    File::open(&temp)?.sync_all()?;

    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{suffix}", db_path.display()));
        if sidecar.exists() {
            fs::remove_file(&sidecar)?;
        }
    }

    fs::rename(&temp, db_path)?;
    sync_parent(db_path)?;
    Ok(())
}
