use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{LutrisError, Result};
use crate::paths::LutrisPaths;

/// Como chamar o Lutris: binário nativo ou Flatpak.
#[derive(Debug, Clone)]
pub enum LutrisCli {
    Native(PathBuf),
    Flatpak,
}

/// Inicia um processo de vida curta e o colhe numa thread separada.
///
/// `spawn()` sem `wait()` deixa zumbis; um zumbi chamado `lutris` já foi
/// confundido com o cliente aberto e bloqueou o Deck inteiro. O `wait` não
/// atrasa o comando: a thread só espera o filho terminar.
pub fn spawn_detached(mut command: Command, what: &str) -> Result<()> {
    let mut child = command
        .spawn()
        .map_err(|error| LutrisError::Process(format!("não foi possível abrir {what}: {error}")))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

impl LutrisCli {
    pub fn detect(paths: &LutrisPaths) -> Result<Self> {
        if let Some(bin) = std::env::var_os("LUTRIS_DECK_LUTRIS_BIN") {
            let bin = PathBuf::from(bin);
            if bin.exists() {
                return Ok(Self::Native(bin));
            }
        }

        if paths.flatpak && command_exists("flatpak") {
            return Ok(Self::Flatpak);
        }

        if let Some(bin) = find_in_path("lutris")
            .or_else(|| Some(PathBuf::from("/usr/bin/lutris")).filter(|p| p.exists()))
            .or_else(|| Some(PathBuf::from("/usr/games/lutris")).filter(|p| p.exists()))
        {
            return Ok(Self::Native(bin));
        }

        Err(LutrisError::LutrisNotFound)
    }

    pub fn command(&self) -> Command {
        let mut cmd = match self {
            Self::Native(bin) => Command::new(bin),
            Self::Flatpak => {
                let mut cmd = Command::new("flatpak");
                cmd.args(["run", "net.lutris.Lutris"]);
                cmd
            }
        };
        crate::env::apply(&mut cmd);
        cmd
    }

    pub fn display_name(&self) -> String {
        match self {
            Self::Native(bin) => bin.to_string_lossy().into_owned(),
            Self::Flatpak => "flatpak run net.lutris.Lutris".into(),
        }
    }

    /// `lutris -b <id>` escreve `<slug>.sh` no diretório atual. Esse script é
    /// autocontido e roda o jogo sem o cliente — é o que supervisionamos.
    pub fn generate_script(&self, game_id: i64, work_dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(work_dir)?;
        let output = self
            .command()
            .arg("-b")
            .arg(game_id.to_string())
            .current_dir(work_dir)
            .output()
            .map_err(|e| LutrisError::LaunchScript(format!("não foi possível chamar o Lutris: {e}")))?;

        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            return Err(LutrisError::LaunchScript(format!(
                "o Lutris saiu com {}.\n{}\n{}",
                output.status, stdout, stderr
            )));
        }

        let script = newest_script(work_dir).ok_or_else(|| {
            LutrisError::LaunchScript(format!(
                "o Lutris não gerou nenhum .sh.\n{}\n{}",
                stdout, stderr
            ))
        })?;
        Ok(script)
    }

    pub fn version(&self) -> Option<String> {
        let output = self.command().arg("--version").output().ok()?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        text.lines()
            .rev()
            .find_map(|line| {
                let idx = line.find("lutris-")?;
                let version = line[idx + "lutris-".len()..]
                    .split_whitespace()
                    .next()
                    .unwrap_or_default();
                (!version.is_empty()).then(|| version.to_string())
            })
            .or_else(|| {
                let first = text.lines().find(|l| !l.trim().is_empty())?;
                Some(first.trim().to_string())
            })
    }

    /// Abre a interface GTK do Lutris (fallback explícito para o que o Deck não cobre).
    pub fn open_app(&self) -> Result<()> {
        let mut command = self.command();
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        spawn_detached(command, "o Lutris")
    }

    /// Abre um instalador interativo na janela do Lutris.
    pub fn open_installer(&self, slug: &str) -> Result<()> {
        let mut command = self.command();
        command
            .arg(format!("lutris:install/{slug}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        spawn_detached(command, "o instalador")
    }
}

fn newest_script(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("sh"))
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

fn find_in_path(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(bin))
        .find(|candidate| candidate.is_file())
}

fn command_exists(bin: &str) -> bool {
    find_in_path(bin).is_some()
}
