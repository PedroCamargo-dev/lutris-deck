use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::db::Library;
use crate::env;
use crate::error::{LutrisError, Result};
use crate::model::Game;
use crate::paths::LutrisPaths;

const ADD_GAME_PY: &str = include_str!("add_game.py");

/// Dados do formulário "Adicionar jogo instalado localmente".
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGameInput {
    pub name: String,
    pub runner: String,
    pub executable: String,
    pub directory: String,
    pub args: Option<String>,
    pub prefix: Option<String>,
    pub year: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct AddedGame {
    id: i64,
    slug: String,
    configpath: String,
}

/// Adiciona um jogo local usando os módulos do Lutris.
///
/// O Deck só escreve no `pga.db` por este caminho e pelo importador de ROMs.
/// Sempre há backup, Lutris fechado e rollback em falha.
pub fn add_local_game(paths: &LutrisPaths, input: &NewGameInput) -> Result<Game> {
    if paths.lutris_running() {
        return Err(LutrisError::LutrisRunningConfig);
    }
    let backup_dir = LutrisPaths::deck_data_dir().join("backups");
    add_local_game_with(paths, input, &backup_dir, |input| {
        let added = run_add_game_helper(paths, input)?;
        Library::open(paths.clone())?.game(added.id)
    })
}

/// Parte testável: valida, faz backup, executa o helper e restaura em erro.
#[doc(hidden)]
pub fn add_local_game_with<T>(
    paths: &LutrisPaths,
    input: &NewGameInput,
    backup_dir: &Path,
    helper: impl FnOnce(&NewGameInput) -> Result<T>,
) -> Result<T> {
    let slug = validate(input)?;
    let result = with_pga_backup(paths, backup_dir, || helper(input));
    if result.is_err() {
        cleanup_game_configs(paths, &slug);
    }
    result
}

fn validate(input: &NewGameInput) -> Result<String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(LutrisError::Config("informe o nome do jogo".into()));
    }
    if input.runner != "wine" && input.runner != "linux" {
        return Err(LutrisError::Config(
            "o runner precisa ser wine ou linux".into(),
        ));
    }
    let executable = Path::new(input.executable.trim());
    if !executable.is_file() {
        return Err(LutrisError::Config(format!(
            "o executável não existe: {}",
            executable.display()
        )));
    }
    let directory = Path::new(input.directory.trim());
    if !directory.is_dir() {
        return Err(LutrisError::Config(format!(
            "o diretório de trabalho não existe: {}",
            directory.display()
        )));
    }
    if input.runner == "wine" {
        if let Some(prefix) = input.prefix.as_deref().filter(|p| !p.trim().is_empty()) {
            if !Path::new(prefix).is_dir() {
                return Err(LutrisError::Config(format!(
                    "o prefixo Wine não existe: {prefix}"
                )));
            }
        }
    }
    let slug = slugify(name);
    if slug.is_empty() {
        return Err(LutrisError::Config(
            "não foi possível gerar o identificador do jogo".into(),
        ));
    }
    Ok(slug)
}

fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut dash = false;
    for character in name.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
            dash = false;
        } else if !dash && !slug.is_empty() {
            slug.push('-');
            dash = true;
        }
    }
    slug.trim_matches('-').to_string()
}

fn with_pga_backup<T>(
    paths: &LutrisPaths,
    backup_dir: &Path,
    operation: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let backup = backup_database(paths, backup_dir)?;
    match operation() {
        Ok(value) => Ok(value),
        Err(error) => match restore_database(paths, &backup) {
            Ok(()) => Err(error),
            Err(restore_error) => Err(LutrisError::Config(format!(
                "{error}; também falhou ao restaurar o pga.db: {restore_error}"
            ))),
        },
    }
}

fn backup_database(paths: &LutrisPaths, backup_dir: &Path) -> Result<PathBuf> {
    if !paths.db_path.is_file() {
        return Err(LutrisError::Config(format!(
            "pga.db não encontrado em {}",
            paths.db_path.display()
        )));
    }
    fs::create_dir_all(backup_dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let backup = backup_dir.join(format!("pga.db-{stamp}"));
    fs::copy(&paths.db_path, &backup)?;
    fs::set_permissions(&backup, fs::Permissions::from_mode(0o600))?;
    fs::File::open(&backup)?.sync_all()?;
    sync_parent(&backup)?;
    Ok(backup)
}

fn restore_database(paths: &LutrisPaths, backup: &Path) -> Result<()> {
    let mode = fs::metadata(&paths.db_path)
        .map(|metadata| metadata.permissions().mode() & 0o777)
        .unwrap_or(0o600);
    fs::copy(backup, &paths.db_path)?;
    fs::set_permissions(&paths.db_path, fs::Permissions::from_mode(mode))?;
    fs::File::open(&paths.db_path)?.sync_all()?;
    sync_parent(&paths.db_path)?;
    Ok(())
}

fn sync_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}

fn cleanup_game_configs(paths: &LutrisPaths, slug: &str) {
    let dir = paths.config_root().join("games");
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&format!("{slug}-")) && name.ends_with(".yml") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn run_add_game_helper(paths: &LutrisPaths, input: &NewGameInput) -> Result<AddedGame> {
    let payload = serde_json::to_vec(input)
        .map_err(|error| LutrisError::Config(format!("entrada inválida: {error}")))?;
    let mut command = Command::new("python3");
    command
        .arg("-I")
        .arg("-c")
        .arg(ADD_GAME_PY)
        .arg(String::from_utf8_lossy(&payload).into_owned())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    env::apply(&mut command);
    command.env("XDG_DATA_HOME", xdg_data_home(paths));
    command.env("XDG_CONFIG_HOME", xdg_config_home(paths));

    let output = command
        .output()
        .map_err(|error| LutrisError::Config(format!("não foi possível executar o Python: {error}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: AddedGame = match serde_json::from_str(stdout.trim()) {
        Ok(parsed) => parsed,
        Err(error) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.lines().last().unwrap_or(stdout.trim());
            return Err(LutrisError::Config(format!(
                "o Lutris não adicionou o jogo: {error}: {detail}"
            )));
        }
    };
    if !output.status.success() {
        return Err(LutrisError::Config(format!(
            "o Lutris não adicionou o jogo (código {}): {}",
            output.status.code().unwrap_or(-1),
            stdout.trim()
        )));
    }
    if parsed.slug.is_empty() || parsed.configpath.is_empty() {
        return Err(LutrisError::Config(
            "o Lutris devolveu uma resposta incompleta".into(),
        ));
    }
    Ok(parsed)
}

fn xdg_data_home(paths: &LutrisPaths) -> PathBuf {
    paths
        .data_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| paths.data_dir.clone())
}

fn xdg_config_home(paths: &LutrisPaths) -> PathBuf {
    paths
        .config_dir
        .as_ref()
        .and_then(|path| path.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| xdg_data_home(paths))
}
