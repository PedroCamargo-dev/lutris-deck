use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::cli::LutrisCli;
use crate::db::Library;
use crate::env;
use crate::error::{LutrisError, Result};
use crate::model::Game;
use crate::paths::LutrisPaths;
use crate::roms;

const ADD_GAME_PY: &str = include_str!("add_game.py");
const ROM_IMPORT_PY: &str = include_str!("rom_import.py");
const ROM_ADD_PY: &str = include_str!("rom_add.py");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RomImportResult {
    pub file: String,
    pub name: Option<String>,
    pub platform: Option<String>,
    pub id: Option<i64>,
    pub error: Option<String>,
    #[serde(default)]
    pub suggested_name: Option<String>,
    #[serde(default)]
    pub suggested_platform: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LutrisSearchResult {
    pub name: String,
    pub slug: String,
    pub year: Option<i64>,
    pub platforms: Vec<String>,
    pub cover_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    results: Vec<SearchGame>,
}

#[derive(Debug, Deserialize)]
struct SearchGame {
    name: String,
    slug: String,
    year: Option<i64>,
    coverart: Option<String>,
    #[serde(default)]
    platforms: Vec<SearchPlatform>,
}

#[derive(Debug, Deserialize)]
struct SearchPlatform {
    name: String,
}

/// Busca instaladores no site do Lutris.
pub fn search_lutris(query: &str) -> Result<Vec<LutrisSearchResult>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!(
        "https://lutris.net/api/games?search={}",
        url_encode(query)
    );
    let response = ureq::get(&url)
        .call()
        .map_err(|error| LutrisError::Config(format!("busca no Lutris falhou: {error}")))?;
    let body = response
        .into_string()
        .map_err(|error| LutrisError::Config(format!("resposta inválida do Lutris: {error}")))?;
    parse_search_results(&body)
}

fn parse_search_results(body: &str) -> Result<Vec<LutrisSearchResult>> {
    let response: SearchResponse = serde_json::from_str(body)
        .map_err(|error| LutrisError::Config(format!("JSON inválido do Lutris: {error}")))?;
    Ok(response
        .results
        .into_iter()
        .map(|game| LutrisSearchResult {
            name: game.name,
            slug: game.slug,
            year: game.year,
            platforms: game.platforms.into_iter().map(|p| p.name).collect(),
            cover_url: game.coverart.filter(|url| !url.is_empty()),
        })
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsInstallerInput {
    pub name: String,
    pub slug: Option<String>,
    pub preset: String,
    pub locale: String,
}

/// Gera um instalador YAML e manda o Lutris executá-lo.
pub fn install_windows_exe(
    paths: &LutrisPaths,
    input: &WindowsInstallerInput,
    cache_dir: &Path,
) -> Result<PathBuf> {
    let yaml = build_windows_installer_yaml(input)?;
    std::fs::create_dir_all(cache_dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let path = cache_dir.join(format!("windows-installer-{stamp}.yml"));
    {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(yaml.as_bytes())?;
        file.sync_all()?;
    }
    install_script(paths, &path)?;
    Ok(path)
}

fn build_windows_installer_yaml(input: &WindowsInstallerInput) -> Result<String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(LutrisError::Config("informe o nome do jogo".into()));
    }
    let slug = input
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|slug| !slug.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| slugify(name));
    if slug.is_empty() {
        return Err(LutrisError::Config("identificador inválido".into()));
    }
    let arch = if input.preset.starts_with("win98") || input.preset.starts_with("winxp") {
        "win32"
    } else {
        "win64"
    };
    let win_ver = input.preset.split('-').next().unwrap_or("win10");
    let winetricks = if win_ver == "win10" {
        serde_json::Value::Null
    } else {
        serde_json::json!({"task": {"name": "winetricks", "app": win_ver, "arch": arch}})
    };
    let mut installer = vec![
        serde_json::json!({"task": {"name": "wineexec", "executable": "setupfile", "arch": arch}}),
    ];
    if !winetricks.is_null() {
        installer.insert(0, winetricks);
    }
    let locale = if input.locale.trim().is_empty() {
        "en_US.UTF-8"
    } else {
        input.locale.trim()
    };
    let payload = serde_json::json!({
        "name": name,
        "version": "Setup file",
        "slug": format!("{slug}-setup"),
        "game_slug": slug,
        "runner": "wine",
        "script": {
            "game": {"exe": "WIN32_xXx_", "prefix": "$GAMEDIR"},
            "files": [{"setupfile": "N/A:Selecione o instalador"}],
            "installer": installer,
            "system": {"env": {"LC_ALL": locale}}
        }
    });
    serde_yaml::to_string(&payload)
        .map_err(|error| LutrisError::Config(format!("não foi possível gerar o YAML: {error}")))
}

/// Executa um script YAML no Lutris.
pub fn install_script(paths: &LutrisPaths, path: &Path) -> Result<()> {
    if !path.is_file() {
        return Err(LutrisError::Config(format!(
            "script não encontrado: {}",
            path.display()
        )));
    }
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if extension != "yml" && extension != "yaml" {
        return Err(LutrisError::Config(
            "o script precisa ser .yml ou .yaml".into(),
        ));
    }
    LutrisCli::detect(paths)?
        .command()
        .arg("-i")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| LutrisError::Process(format!("não foi possível abrir o instalador: {error}")))
}

fn url_encode(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                output.push(byte as char)
            }
            b' ' => output.push('+'),
            _ => output.push_str(&format!("%{byte:02X}")),
        }
    }
    output
}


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

/// Dados do formulário “Adicionar ROM manualmente”.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RomManualInput {
    pub file: String,
    pub name: String,
    pub platform: String,
}

#[derive(Debug, Deserialize)]
struct AddedRom {
    id: i64,
    slug: String,
    configpath: String,
}

#[derive(Debug, Deserialize)]
struct HelperError {
    error: String,
}

fn helper_failure(stdout: &str, stderr: &str) -> String {
    if let Ok(parsed) = serde_json::from_str::<HelperError>(stdout.trim()) {
        return parsed.error;
    }
    stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_else(|| stdout.trim())
        .to_string()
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
    validate(input)?;
    let before = snapshot_configs(paths);
    let result = with_pga_backup(paths, backup_dir, || helper(input));
    if result.is_err() {
        cleanup_configs_after(paths, &before);
    }
    result
}

/// Adiciona uma ROM manualmente, sem checksum, usando o instalador padrão da
/// plataforma. Sempre há backup, Lutris fechado e rollback em falha.
pub fn add_rom_game(paths: &LutrisPaths, input: &RomManualInput) -> Result<Game> {
    if paths.lutris_running() {
        return Err(LutrisError::LutrisRunningConfig);
    }
    let backup_dir = LutrisPaths::deck_data_dir().join("backups");
    add_rom_game_with(paths, input, &backup_dir, |input| {
        let added = run_add_rom_helper(paths, input)?;
        Library::open(paths.clone())?.game(added.id)
    })
}

/// Parte testável: valida, faz backup, executa o helper e restaura em erro.
#[doc(hidden)]
pub fn add_rom_game_with<T>(
    paths: &LutrisPaths,
    input: &RomManualInput,
    backup_dir: &Path,
    helper: impl FnOnce(&RomManualInput) -> Result<T>,
) -> Result<T> {
    validate_rom(input)?;
    let before = snapshot_configs(paths);
    let result = with_pga_backup(paths, backup_dir, || helper(input));
    if result.is_err() {
        cleanup_configs_after(paths, &before);
    }
    result
}

fn validate_rom(input: &RomManualInput) -> Result<()> {
    let file = Path::new(input.file.trim());
    if !file.is_file() {
        return Err(LutrisError::Config(format!(
            "o arquivo da ROM não existe: {}",
            file.display()
        )));
    }
    let name = input.name.trim();
    if name.is_empty() || slugify(name).is_empty() {
        return Err(LutrisError::Config("informe o nome do jogo".into()));
    }
    if roms::find_rom_platform(input.platform.trim()).is_none() {
        return Err(LutrisError::Config(format!(
            "plataforma sem instalador padrão: {}",
            input.platform.trim()
        )));
    }
    Ok(())
}

/// Importa ROMs de uma pasta usando hash + catálogo do Lutris.
///
/// Cada arquivo é independente: um ROM não reconhecido vira uma entrada de
/// erro, sem derrubar o lote. O `pga.db` só é restaurado se o helper inteiro
/// falhar (erro de processo/JSON); importações parciais são mantidas.
pub fn import_roms(paths: &LutrisPaths, directory: &Path) -> Result<Vec<RomImportResult>> {
    if paths.lutris_running() {
        return Err(LutrisError::LutrisRunningConfig);
    }
    if !directory.is_dir() {
        return Err(LutrisError::Config(format!(
            "pasta de ROMs não encontrada: {}",
            directory.display()
        )));
    }
    let before = snapshot_configs(paths);
    let backup_dir = LutrisPaths::deck_data_dir().join("backups");
    let mut result = with_pga_backup(paths, &backup_dir, || run_rom_helper(paths, directory));
    if let Ok(results) = result.as_mut() {
        annotate_rom_suggestions(results);
    }
    if result.is_err() {
        cleanup_configs_after(paths, &before);
    }
    result
}

fn annotate_rom_suggestions(results: &mut [RomImportResult]) {
    for result in results.iter_mut() {
        if result.error.is_none() {
            continue;
        }
        let inspection = roms::inspect_rom(Path::new(&result.file));
        result.suggested_name = Some(inspection.name);
        result.suggested_platform = inspection.platform;
    }
}

fn snapshot_configs(paths: &LutrisPaths) -> Vec<PathBuf> {
    let dir = paths.config_root().join("games");
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries.flatten().map(|entry| entry.path()).collect()
}

fn cleanup_configs_after(paths: &LutrisPaths, before: &[PathBuf]) {
    let dir = paths.config_root().join("games");
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !before.contains(&path) {
            let _ = fs::remove_file(path);
        }
    }
}

fn run_rom_helper(paths: &LutrisPaths, directory: &Path) -> Result<Vec<RomImportResult>> {
    let mut command = Command::new("python3");
    command
        .arg("-I")
        .arg("-c")
        .arg(ROM_IMPORT_PY)
        .arg(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    env::apply(&mut command);
    command.env("XDG_DATA_HOME", xdg_data_home(paths));
    command.env("XDG_CONFIG_HOME", xdg_config_home(paths));

    let output = command.output().map_err(|error| {
        LutrisError::Config(format!("não foi possível executar o importador: {error}"))
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(LutrisError::Config(format!(
            "o Lutris não importou as ROMs: {}",
            stderr.lines().last().unwrap_or(stdout.trim())
        )));
    }
    serde_json::from_str(stdout.trim()).map_err(|error| {
        LutrisError::Config(format!("resposta inválida do importador: {error}"))
    })
}

fn validate(input: &NewGameInput) -> Result<()> {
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
    Ok(())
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

fn build_rom_add_payload(input: &RomManualInput) -> Result<serde_json::Value> {
    let platform = roms::find_rom_platform(input.platform.trim()).ok_or_else(|| {
        LutrisError::Config(format!(
            "plataforma sem instalador padrão: {}",
            input.platform.trim()
        ))
    })?;
    Ok(serde_json::json!({
        "file": input.file.trim(),
        "name": input.name.trim(),
        "platform": platform.id,
        "platform_label": platform.label,
    }))
}

fn run_add_rom_helper(paths: &LutrisPaths, input: &RomManualInput) -> Result<AddedRom> {
    let payload = build_rom_add_payload(input)?;
    let payload = serde_json::to_string(&payload)
        .map_err(|error| LutrisError::Config(format!("entrada inválida: {error}")))?;
    let mut command = Command::new("python3");
    command
        .arg("-I")
        .arg("-c")
        .arg(ROM_ADD_PY)
        .arg(payload)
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
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(LutrisError::Config(format!(
            "o Lutris não adicionou a ROM (código {}): {}",
            output.status.code().unwrap_or(-1),
            helper_failure(&stdout, &stderr)
        )));
    }
    let parsed: AddedRom = match serde_json::from_str(stdout.trim()) {
        Ok(parsed) => parsed,
        Err(error) => {
            return Err(LutrisError::Config(format!(
                "o Lutris não adicionou a ROM: {error}: {}",
                helper_failure(&stdout, &stderr)
            )));
        }
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_results_and_platform_names() {
        let body = r#"{"results":[{"name":"God of War","slug":"god-of-war","year":2018,"coverart":"https://img/cover.jpg","platforms":[{"name":"PC"},{"name":"PlayStation 4"}]}]}"#;
        let results = parse_search_results(body).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "God of War");
        assert_eq!(results[0].slug, "god-of-war");
        assert_eq!(results[0].platforms, vec!["PC", "PlayStation 4"]);
        assert_eq!(results[0].cover_url.as_deref(), Some("https://img/cover.jpg"));
    }

    #[test]
    fn windows_yaml_contains_setup_and_wine_preset() {
        let yaml = build_windows_installer_yaml(&WindowsInstallerInput {
            name: "My Game".into(),
            slug: None,
            preset: "win7".into(),
            locale: "pt_BR.UTF-8".into(),
        })
        .unwrap();
        assert!(yaml.contains("setupfile"));
        assert!(yaml.contains("wineexec"));
        assert!(yaml.contains("winetricks"));
        assert!(yaml.contains("my-game-setup"));
        assert!(yaml.contains("pt_BR.UTF-8"));
    }

    #[test]
    fn annotates_failed_imports_with_suggestions() {
        let mut results = vec![
            RomImportResult {
                file: "/roms/Game (USA).sfc".into(),
                name: None,
                platform: None,
                id: None,
                error: Some("hash não reconhecido".into()),
                suggested_name: None,
                suggested_platform: None,
            },
            RomImportResult {
                file: "/roms/ok.bin".into(),
                name: Some("Ok".into()),
                platform: Some("Bin".into()),
                id: Some(1),
                error: None,
                suggested_name: None,
                suggested_platform: None,
            },
        ];

        annotate_rom_suggestions(&mut results);

        assert_eq!(results[0].suggested_name.as_deref(), Some("Game"));
        assert_eq!(results[0].suggested_platform.as_deref(), Some("snes"));
        assert_eq!(results[1].suggested_name, None);
        assert_eq!(results[1].suggested_platform, None);
    }

    #[test]
    fn rom_add_payload_carries_platform_label() {
        let input = RomManualInput {
            file: "/roms/game.sfc".into(),
            name: "Game".into(),
            platform: "snes".into(),
        };
        let payload = build_rom_add_payload(&input).unwrap();
        assert_eq!(payload["platform"], "snes");
        assert_eq!(payload["platform_label"], "Super Nintendo (SNES)");
    }

    #[test]
    fn helper_failure_prefers_json_error_on_stdout() {
        let stdout = r#"{"error": "já existe um jogo com o identificador 'test-game'"}"#;
        let stderr = "2026-12-06 10:11:18,364: Invalid glxinfo received";
        assert_eq!(
            helper_failure(stdout, stderr),
            "já existe um jogo com o identificador 'test-game'"
        );
    }

    #[test]
    fn helper_failure_falls_back_to_last_stderr_line() {
        assert_eq!(helper_failure("not json", "warning\npython error"), "python error");
    }
}
