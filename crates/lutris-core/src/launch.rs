use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::error::{LutrisError, Result};
use crate::model::{SessionRecord, SessionStats};

/// Executa o script autocontido gerado por `lutris -b`.
///
/// O script vira o processo-pai do jogo (`umu-run`/`wine`/jogo). Enquanto ele
/// vive, o jogo vive; quando ele sai, sabemos o código de saída real.
/// `process_group(0)` permite encerrar o jogo inteiro (e seus filhos) com um
/// único sinal negativo. O ambiente é limpo e reconstruído por allowlist.
pub fn spawn_script(script: &Path, log_path: &Path) -> Result<Child> {
    if !script.exists() {
        return Err(LutrisError::LaunchScript(format!(
            "script não existe: {}",
            script.display()
        )));
    }
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let stdout = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(log_path)?;
    let stderr = stdout.try_clone()?;

    let mut command = Command::new("bash");
    command
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));

    crate::env::apply(&mut command);
    command.process_group(0);

    command
        .spawn()
        .map_err(|e| LutrisError::Process(format!("não foi possível iniciar o jogo: {e}")))
}

/// Encerra o grupo do processo com SIGTERM e, se necessário, SIGKILL.
pub fn terminate_group(pid: u32, grace: Duration) -> Result<()> {
    if pid == 0 {
        return Ok(());
    }
    let group = -(pid as i32);
    // SAFETY: kill(2) com um pid de grupo válido; não há memória envolvida.
    let sent = unsafe { libc::kill(group, libc::SIGTERM) };
    if sent != 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            return Ok(());
        }
        return Err(LutrisError::Process(error.to_string()));
    }

    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        // SAFETY: sinal 0 apenas verifica existência.
        if unsafe { libc::kill(group, 0) } != 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    // SAFETY: SIGKILL no grupo que ainda existe.
    unsafe {
        libc::kill(group, libc::SIGKILL);
    }
    Ok(())
}

/// Grava a sessão no nosso próprio journal (nunca no `pga.db`).
pub fn append_session(path: &Path, record: &SessionRecord) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut line = serde_json::to_string(record)
        .map_err(|e| LutrisError::Config(format!("não foi possível serializar a sessão: {e}")))?;
    line.push('\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(line.as_bytes())?;
    file.sync_data()?;
    Ok(())
}

pub fn sessions_path() -> PathBuf {
    crate::paths::LutrisPaths::deck_data_dir().join("sessions.jsonl")
}

/// Soma o tempo que o Deck registrou para um jogo. O `pga.db` continua sendo
/// a fonte do tempo "do Lutris"; este é o tempo das sessões lançadas pelo Deck.
pub fn session_stats(path: &Path, ledger: &Path, game_id: i64) -> Result<SessionStats> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(SessionStats::default());
        }
        Err(error) => return Err(error.into()),
    };

    let mut stats = SessionStats::default();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(record) = serde_json::from_str::<SessionRecord>(line) else {
            continue;
        };
        if record.game_id != game_id {
            continue;
        }
        stats.total_ms = stats.total_ms.saturating_add(record.duration_ms);
        stats.count = stats.count.saturating_add(1);
        if stats
            .last
            .as_ref()
            .map_or(true, |last| record.ended_at >= last.ended_at)
        {
            stats.last = Some(record);
        }
    }

    let pending_ms = crate::playtime::pending_sessions(path, ledger)?
        .iter()
        .filter(|record| record.game_id == game_id)
        .map(|record| record.duration_ms)
        .fold(0u64, u64::saturating_add);
    stats.pending_ms = pending_ms;
    stats.synced_ms = stats.total_ms.saturating_sub(pending_ms);
    Ok(stats)
}
