use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::db::Library;
use crate::error::{LutrisError, Result};
use crate::paths::LutrisPaths;

/// Piso de espaço exigido para uma instalação (2,5 GiB), independente do
/// tamanho do download.
const MIN_REQUIRED_BYTES: u64 = 2_684_354_560;
/// Orçamento mínimo de descompressão (4 GiB), mesmo quando o download é
/// desconhecido.
const MIN_ARCHIVE_BUDGET: u64 = 4_294_967_296;
/// Idade a partir da qual temporários de instalação podem ser limpos.
const ORPHAN_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// Cabeçalho mágico de um arquivo xz.
const XZ_MAGIC: [u8; 6] = [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00];
/// Mensagem estável usada para sinalizar cancelamento.
pub const CANCELLED_MESSAGE: &str = "instalação cancelada";
const DOWNLOAD_CHUNK: usize = 64 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
const PROGRESS_BYTES: u64 = 1024 * 1024;

/// Saúde de uma pasta de runner instalada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallHealth {
    Complete,
    Incomplete,
}

/// Jogo que usa (ou pode usar) uma versão de Wine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameUsage {
    pub id: i64,
    pub name: String,
}

/// Item cru da API do lutris.net.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiWineVersion {
    pub version: String,
    pub architecture: String,
    pub url: String,
    #[serde(default)]
    pub default: bool,
}

/// Versão encontrada em `runners/wine/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledWineVersion {
    pub folder: String,
    pub version: String,
    pub architecture: String,
    pub path: PathBuf,
    pub health: InstallHealth,
    pub size_bytes: u64,
}

/// Uso por jogo, separado entre pastas gerenciáveis e sentinelas/padrão.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WineUsage {
    pub by_folder: HashMap<String, Vec<GameUsage>>,
    pub unspecified: Vec<GameUsage>,
}

/// Versão disponível (API + estado local) exibida na tela Runners.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WineVersionInfo {
    pub folder: String,
    pub version: String,
    pub architecture: String,
    pub url: Option<String>,
    pub recommended: bool,
    pub installed: bool,
    pub health: Option<InstallHealth>,
    pub path: Option<PathBuf>,
    pub size_bytes: u64,
    pub used_by: Vec<GameUsage>,
    pub unspecified_users: Vec<GameUsage>,
}

/// Pré-voo de espaço exibido antes do modal de instalação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preflight {
    pub download_bytes: Option<u64>,
    pub free_bytes: u64,
    pub required_bytes: u64,
    pub ok: bool,
}

/// Fase do progresso de instalação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RunnerPhase {
    Checking,
    Downloading,
    Extracting,
    Verifying,
}

/// Evento de progresso emitido durante a instalação.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunnerProgress {
    pub folder: String,
    pub phase: RunnerPhase,
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
    pub message: String,
}

/// Resultado final de uma instalação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RunnerDoneStatus {
    Success,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunnerDone {
    pub folder: String,
    pub status: RunnerDoneStatus,
    pub message: String,
    /// Unix ms do fim da operação; a UI usa para deduplicar o mesmo evento.
    pub finished_at: i64,
}

#[derive(Debug, Deserialize)]
struct ApiResponse {
    #[serde(default)]
    versions: Vec<ApiWineVersion>,
}

/// `true` quando o erro é o cancelamento solicitado pelo usuário.
///
/// Cancelar não é uma falha: a camada Tauri usa isto (ou a própria flag) para
/// emitir `RunnerDoneStatus::Cancelled` em vez de `Error`.
pub fn is_cancellation(error: &LutrisError) -> bool {
    matches!(error, LutrisError::Config(message) if message == CANCELLED_MESSAGE)
}

fn cancelled_error() -> LutrisError {
    LutrisError::Config(CANCELLED_MESSAGE.into())
}

fn cancelled(flag: &AtomicBool) -> bool {
    flag.load(Ordering::Relaxed)
}

/// Arquitetura que o Lutris usa para nomear as pastas do runner Wine.
fn system_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "i386",
        _ => "x86_64",
    }
}

fn api_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .https_only(true)
        .build()
}

fn transfer_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .https_only(true)
        .build()
}

/// Consulta as versões disponíveis no lutris.net.
pub fn fetch_wine_versions() -> Result<Vec<ApiWineVersion>> {
    let response = api_agent()
        .get("https://lutris.net/api/runners/wine")
        .call()
        .map_err(|error| {
            LutrisError::Config(format!("não foi possível consultar o lutris.net: {error}"))
        })?;
    let body = response.into_string().map_err(|error| {
        LutrisError::Config(format!("resposta inválida do lutris.net: {error}"))
    })?;
    parse_api_versions(&body)
}

/// Parte testável de `fetch_wine_versions` (sem rede).
#[doc(hidden)]
pub fn parse_api_versions(body: &str) -> Result<Vec<ApiWineVersion>> {
    let parsed: ApiResponse = serde_json::from_str(body)
        .map_err(|error| LutrisError::Config(format!("JSON inválido do lutris.net: {error}")))?;
    Ok(parsed.versions)
}

/// Índice da versão recomendada, seguindo a cadeia do Lutris:
/// `arch + default` → primeira `arch` → (64-bit) `default` de qualquer arch →
/// primeira.
pub fn recommended_index(versions: &[ApiWineVersion]) -> Option<usize> {
    if versions.is_empty() {
        return None;
    }
    let arch = system_arch();
    if let Some(index) = versions
        .iter()
        .position(|version| version.architecture == arch && version.default)
    {
        return Some(index);
    }
    if let Some(index) = versions
        .iter()
        .position(|version| version.architecture == arch)
    {
        return Some(index);
    }
    if arch == "x86_64" {
        if let Some(index) = versions.iter().position(|version| version.default) {
            return Some(index);
        }
    }
    Some(0)
}

/// Nome da pasta de uma versão, igual ao Lutris: `<version>-<architecture>`,
/// exceto `GE-Proton*`, que não leva sufixo.
pub fn version_folder(version: &str, architecture: &str) -> String {
    if version.starts_with("GE-Proton") || architecture.is_empty() {
        return version.to_string();
    }
    let suffix = format!("-{architecture}");
    if version.ends_with(&suffix) {
        return version.to_string();
    }
    format!("{version}{suffix}")
}

/// Normaliza versões antigas sem sufixo de arquitetura. Versões já sufixadas e
/// `GE-Proton*` ficam intactas.
pub fn normalize_wine_version(value: &str, system_architecture: &str) -> String {
    if value.starts_with("GE-Proton") || system_architecture.is_empty() {
        return value.to_string();
    }
    if value.ends_with("-i386") || value.ends_with("-x86_64") {
        return value.to_string();
    }
    format!("{value}-{system_architecture}")
}

/// Lista as versões existentes em `runners/wine/`.
///
/// Antes de listar, temporários órfãos (`.download-*`/`.install-*` com mais de
/// 24 h) são limpos. A pasta pode não existir: a lista fica vazia.
pub fn installed_wine_versions(paths: &LutrisPaths) -> Vec<InstalledWineVersion> {
    let wine_dir = paths.wine_runners_dir();
    let _ = cleanup_orphans(&wine_dir, SystemTime::now());

    let Ok(entries) = fs::read_dir(&wine_dir) else {
        return Vec::new();
    };

    let mut versions = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }

        let (version, architecture) = parse_folder_name(name);
        let health = if wine_executable_ok(&path) {
            InstallHealth::Complete
        } else {
            InstallHealth::Incomplete
        };
        versions.push(InstalledWineVersion {
            folder: name.to_string(),
            version,
            architecture,
            path: path.clone(),
            health,
            size_bytes: directory_size(&path),
        });
    }

    versions.sort_by(|a, b| a.folder.cmp(&b.folder));
    versions
}

fn parse_folder_name(folder: &str) -> (String, String) {
    if folder.starts_with("GE-Proton") {
        return (folder.to_string(), system_arch().to_string());
    }
    if let Some(version) = folder.strip_suffix("-x86_64") {
        if !version.is_empty() {
            return (version.to_string(), "x86_64".to_string());
        }
    }
    if let Some(version) = folder.strip_suffix("-i386") {
        if !version.is_empty() {
            return (version.to_string(), "i386".to_string());
        }
    }
    (folder.to_string(), system_arch().to_string())
}

/// `true` quando há um Wine executável em `bin/`, `dist/bin/` ou `files/bin/`.
///
/// Um symlink só conta quando resolve para dentro da própria pasta e o alvo é
/// um arquivo executável.
fn wine_executable_ok(folder: &Path) -> bool {
    let Ok(root) = folder.canonicalize() else {
        return false;
    };
    for relative in ["bin/wine", "dist/bin/wine", "files/bin/wine"] {
        let candidate = folder.join(relative);
        let Ok(metadata) = fs::symlink_metadata(&candidate) else {
            continue;
        };
        let resolved = if metadata.file_type().is_symlink() {
            match candidate.canonicalize() {
                Ok(resolved) => resolved,
                Err(_) => continue,
            }
        } else {
            candidate
        };
        if metadata.file_type().is_symlink() && !resolved.starts_with(&root) {
            continue;
        }
        let Ok(target) = fs::metadata(&resolved) else {
            continue;
        };
        if target.is_file() && target.permissions().mode() & 0o111 != 0 {
            return true;
        }
    }
    false
}

/// Soma o tamanho dos arquivos sem seguir symlinks.
fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let child = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&child) else {
            continue;
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            total = total.saturating_add(directory_size(&child));
        } else if file_type.is_file() {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

/// Mapeia jogos para as pastas de Wine que eles usam.
///
/// Jogos sem `wine.version`, com sentinela ou apontando para uma pasta que não
/// existe ficam em `unspecified` — nunca são atribuídos à versão recomendada.
pub fn wine_version_usage(paths: &LutrisPaths) -> Result<WineUsage> {
    let library = Library::open(paths.clone())?;
    let games = library.games()?;

    let installed: HashSet<String> = installed_wine_versions(paths)
        .into_iter()
        .filter(|version| version.health == InstallHealth::Complete)
        .map(|version| version.folder)
        .collect();

    let inherited = {
        let runner_config = paths.config_root().join("runners/wine.yml");
        wine_version_from_yaml(&runner_config)
    };

    let arch = system_arch();
    let mut usage = WineUsage::default();

    for game in games {
        if game.runner.as_deref() != Some("wine") || !game.installed {
            continue;
        }

        let explicit = game
            .config_path
            .as_deref()
            .map(Path::new)
            .and_then(wine_version_from_yaml);
        let value = match explicit.or_else(|| inherited.clone()) {
            Some(value) => value,
            None => {
                usage.unspecified.push(GameUsage {
                    id: game.id,
                    name: game.name,
                });
                continue;
            }
        };

        let value = value.trim();
        if value.is_empty() || is_special_wine_version(value) {
            usage.unspecified.push(GameUsage {
                id: game.id,
                name: game.name,
            });
            continue;
        }

        let folder = normalize_wine_version(value, arch);
        if installed.contains(&folder) {
            usage
                .by_folder
                .entry(folder)
                .or_default()
                .push(GameUsage {
                    id: game.id,
                    name: game.name,
                });
        } else {
            usage.unspecified.push(GameUsage {
                id: game.id,
                name: game.name,
            });
        }
    }

    for games in usage.by_folder.values_mut() {
        games.sort_by_key(|game| (game.name.to_lowercase(), game.id));
    }
    usage
        .unspecified
        .sort_by_key(|game| (game.name.to_lowercase(), game.id));

    Ok(usage)
}

fn wine_version_from_yaml(path: &Path) -> Option<String> {
    let value = crate::config::load_yaml(path).ok()?;
    yaml_wine_version(&value)
}

fn yaml_wine_version(value: &serde_yaml::Value) -> Option<String> {
    value
        .get("wine")
        .and_then(|wine| wine.get("version"))
        .and_then(|version| version.as_str())
        .map(str::to_string)
        .filter(|version| !version.trim().is_empty())
}

/// Sentinelas do Lutris que não correspondem a uma pasta instalada.
fn is_special_wine_version(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    lower == "ge-proton" || lower == "system" || lower == "custom" || lower.starts_with("winehq")
}

/// Espaço livre em bytes, subindo até o primeiro ancestral existente.
pub fn free_bytes(path: &Path) -> Result<u64> {
    for candidate in path.ancestors() {
        if candidate.as_os_str().is_empty() {
            continue;
        }
        match fs::metadata(candidate) {
            Ok(_) => return statvfs_free(candidate),
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Err(LutrisError::InvalidPath(format!(
        "nenhum ancestral existente para {}",
        path.display()
    )))
}

fn statvfs_free(path: &Path) -> Result<u64> {
    let c_path = c_path(path).map_err(LutrisError::Io)?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `stats` é um ponteiro válido para `statvfs` e `c_path` é um
    // CString terminado em NUL.
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), stats.as_mut_ptr()) };
    if rc != 0 {
        return Err(LutrisError::Io(io::Error::last_os_error()));
    }
    // SAFETY: `statvfs` retornou 0, então a struct foi inicializada.
    let stats = unsafe { stats.assume_init() };
    let block = if stats.f_frsize != 0 {
        stats.f_frsize
    } else {
        stats.f_bsize
    } as u64;
    (stats.f_bavail as u64)
        .checked_mul(block)
        .ok_or_else(|| LutrisError::Config("não foi possível calcular o espaço livre".into()))
}

/// Espaço necessário para uma instalação: `max(5 × download, 2,5 GiB)`.
pub fn required_space(download_bytes: Option<u64>) -> u64 {
    match download_bytes {
        Some(bytes) => bytes.saturating_mul(5).max(MIN_REQUIRED_BYTES),
        None => MIN_REQUIRED_BYTES,
    }
}

/// Orçamento de descompressão: `max(4 GiB, 4 × download)`.
#[doc(hidden)]
pub fn archive_budget(download_bytes: Option<u64>) -> u64 {
    match download_bytes {
        Some(bytes) => bytes
            .saturating_mul(4)
            .max(MIN_ARCHIVE_BUDGET),
        None => MIN_ARCHIVE_BUDGET,
    }
}

/// Tamanho do download via HEAD, quando o servidor informa.
pub fn head_size(url: &str) -> Option<u64> {
    let response = transfer_agent().head(url).call().ok()?;
    response
        .header("Content-Length")
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
}

/// Pré-voo de espaço para a tela Runners.
pub fn preflight_wine_install(paths: &LutrisPaths, url: &str) -> Result<Preflight> {
    validate_archive_url(url)?;
    let download_bytes = head_size(url);
    let required_bytes = required_space(download_bytes);
    let free_bytes = free_bytes(&paths.wine_runners_dir())?;
    Ok(Preflight {
        download_bytes,
        free_bytes,
        required_bytes,
        ok: free_bytes >= required_bytes,
    })
}

/// Extrai um `.tar.xz` para o staging, aplicando a política de segurança:
/// tipos aceitos, symlink/hardlink só dentro da raiz, orçamento de
/// descompressão, `set_mask(0o022)` e nenhum `set_preserve_permissions`.
pub fn stage_archive(
    archive: &Path,
    staging: &Path,
    expected_bytes: Option<u64>,
    cancel: &AtomicBool,
) -> Result<()> {
    stage_archive_with_budget(archive, staging, archive_budget(expected_bytes), cancel)
}

/// Parte testável de `stage_archive` com orçamento explícito.
#[doc(hidden)]
pub fn stage_archive_with_budget(
    archive: &Path,
    staging: &Path,
    budget: u64,
    cancel: &AtomicBool,
) -> Result<()> {
    prepare_staging(staging)?;
    match extract_and_verify(archive, staging, budget, cancel) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_dir_all(staging);
            Err(error)
        }
    }
}

fn prepare_staging(staging: &Path) -> Result<()> {
    match fs::symlink_metadata(staging) {
        Ok(metadata) => {
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(LutrisError::InvalidPath(format!(
                    "pasta de staging inválida: {}",
                    staging.display()
                )));
            }
            let mut entries = fs::read_dir(staging)?;
            if entries.next().is_some() {
                return Err(LutrisError::Config(
                    "a pasta de staging não está vazia".into(),
                ));
            }
            fs::set_permissions(staging, fs::Permissions::from_mode(0o700))?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = staging.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::create_dir(staging)?;
            fs::set_permissions(staging, fs::Permissions::from_mode(0o700))?;
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn extract_and_verify(
    archive: &Path,
    staging: &Path,
    budget: u64,
    cancel: &AtomicBool,
) -> Result<()> {
    if cancelled(cancel) {
        return Err(cancelled_error());
    }

    let file = fs::File::open(archive)?;
    let decoder = xz2::read::XzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    tar.set_mask(0o022);

    let root = staging.canonicalize().map_err(|error| {
        LutrisError::RunnerArchive(format!("staging inválido: {error}"))
    })?;

    let entries = tar
        .entries()
        .map_err(|error| LutrisError::RunnerArchive(format!("tar inválido: {error}")))?;

    let mut total: u64 = 0;
    for entry in entries {
        if cancelled(cancel) {
            return Err(cancelled_error());
        }
        let mut entry = entry
            .map_err(|error| LutrisError::RunnerArchive(format!("entrada inválida: {error}")))?;

        let size = entry
            .header()
            .size()
            .map_err(|error| LutrisError::RunnerArchive(format!("cabeçalho inválido: {error}")))?;
        total = total.saturating_add(size);
        if total > budget {
            return Err(LutrisError::RunnerArchive(
                "o conteúdo excede o orçamento de extração".into(),
            ));
        }

        let relative = entry
            .path()
            .map_err(|error| LutrisError::RunnerArchive(format!("caminho inválido: {error}")))?
            .into_owned();
        normalize_relative(&relative)?;

        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() {
            let target = entry
                .link_name()
                .map_err(|error| {
                    LutrisError::RunnerArchive(format!("symlink inválido: {error}"))
                })?
                .ok_or_else(|| {
                    LutrisError::RunnerArchive("symlink sem alvo no arquivo".into())
                })?;
            validate_link_target(&root, &relative, &target)?;
        } else if entry_type.is_hard_link() {
            let target = entry
                .link_name()
                .map_err(|error| {
                    LutrisError::RunnerArchive(format!("hardlink inválido: {error}"))
                })?
                .ok_or_else(|| {
                    LutrisError::RunnerArchive("hardlink sem alvo no arquivo".into())
                })?;
            validate_link_target(&root, Path::new(""), &target)?;
        } else if !entry_type.is_file() && !entry_type.is_dir() {
            return Err(LutrisError::RunnerArchive(format!(
                "tipo de entrada não suportado: {:?}",
                entry_type
            )));
        }

        let unpacked = entry.unpack_in(staging).map_err(|error| {
            LutrisError::RunnerArchive(format!(
                "falha ao extrair {}: {error}",
                relative.display()
            ))
        })?;
        if !unpacked {
            return Err(LutrisError::RunnerArchive(format!(
                "caminho inseguro no arquivo: {}",
                relative.display()
            )));
        }
    }

    // Só promove o diretório raiz quando o layout já não está no topo; um
    // arquivo cujo único item é `bin/` continua com `bin/wine` no lugar.
    if !wine_executable_ok(staging) {
        promote_single_root(staging)?;
    }
    verify_wine(staging)
}

/// Valida um caminho relativo: nada de raiz absoluta nem `..` que escape.
fn normalize_relative(path: &Path) -> Result<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(LutrisError::RunnerArchive(format!(
                        "caminho escapa da raiz: {}",
                        path.display()
                    )));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(LutrisError::RunnerArchive(format!(
                    "caminho absoluto no arquivo: {}",
                    path.display()
                )));
            }
        }
    }
    Ok(normalized)
}

/// Confere se um alvo de link permanece dentro da raiz do staging.
fn validate_link_target(root: &Path, link_path: &Path, target: &Path) -> Result<()> {
    if target.is_absolute() {
        return Err(LutrisError::RunnerArchive(format!(
            "link absoluto no arquivo: {}",
            target.display()
        )));
    }
    let base = link_path.parent().unwrap_or_else(|| Path::new(""));
    let normalized = normalize_relative(&base.join(target))?;
    let resolved = root.join(&normalized);
    if !resolved.starts_with(root) {
        return Err(LutrisError::RunnerArchive(format!(
            "link escapa da raiz: {}",
            target.display()
        )));
    }
    Ok(())
}

/// Se o arquivo tem um único diretório raiz, promove o conteúdo (como o
/// `merge_single` do Lutris).
fn promote_single_root(staging: &Path) -> Result<()> {
    let entries: Vec<_> = fs::read_dir(staging)?.flatten().collect();
    if entries.len() != 1 {
        return Ok(());
    }
    let only = entries[0].path();
    let Ok(metadata) = fs::symlink_metadata(&only) else {
        return Ok(());
    };
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Ok(());
    }

    let mut names = Vec::new();
    for entry in fs::read_dir(&only)? {
        names.push(entry?.file_name());
    }
    if names.is_empty() {
        return Ok(());
    }
    for name in names {
        fs::rename(only.join(&name), staging.join(&name))?;
    }
    fs::remove_dir(&only)?;
    Ok(())
}

fn verify_wine(staging: &Path) -> Result<()> {
    if wine_executable_ok(staging) {
        Ok(())
    } else {
        Err(LutrisError::RunnerArchive(
            "a versão não contém um Wine executável (bin/wine, dist/bin/wine ou files/bin/wine)"
                .into(),
        ))
    }
}

/// Publica o staging no caminho final, sem sobrescrever nada.
pub fn publish_staged(staged: &Path, final_dir: &Path) -> Result<()> {
    let parent = final_dir
        .parent()
        .ok_or_else(|| LutrisError::InvalidPath("destino sem pasta pai".into()))?;
    fs::create_dir_all(parent)?;

    let staged_c = c_path(staged).map_err(LutrisError::Io)?;
    let final_c = c_path(final_dir).map_err(LutrisError::Io)?;

    // SAFETY: os dois CStrings são válidos e terminados em NUL; os diretórios
    // são passados por `AT_FDCWD`.
    let rc = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            staged_c.as_ptr(),
            libc::AT_FDCWD,
            final_c.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if rc == 0 {
        sync_dir(parent)?;
        return Ok(());
    }

    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::EEXIST) => Err(LutrisError::Config(format!(
            "já existe uma versão em {}",
            final_dir.display()
        ))),
        Some(libc::ENOSYS) | Some(libc::EINVAL) => {
            // Kernel sem `RENAME_NOREPLACE`: só faz o rename se o destino
            // realmente não existir, para não sobrescrever uma corrida.
            if final_dir.symlink_metadata().is_ok() {
                return Err(LutrisError::Config(format!(
                    "já existe uma versão em {}",
                    final_dir.display()
                )));
            }
            fs::rename(staged, final_dir)?;
            sync_dir(parent)?;
            Ok(())
        }
        _ => Err(LutrisError::Io(error)),
    }
}

fn sync_dir(path: &Path) -> Result<()> {
    fs::File::open(path)?.sync_all()?;
    Ok(())
}

fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "o caminho contém um byte nulo",
        )
    })
}

/// Verifica se dois caminhos estão no mesmo filesystem, usando a função de
/// `st_dev` injetada (testável sem depender da máquina).
pub fn same_filesystem_with(
    a: &Path,
    b: &Path,
    device: impl Fn(&Path) -> io::Result<u64>,
) -> bool {
    match (device(a), device(b)) {
        (Ok(first), Ok(second)) => first == second,
        _ => false,
    }
}

fn device_of_existing(path: &Path) -> io::Result<u64> {
    for candidate in path.ancestors() {
        if candidate.as_os_str().is_empty() {
            continue;
        }
        match fs::metadata(candidate) {
            Ok(metadata) => return Ok(metadata.dev()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "nenhum ancestral existente",
    ))
}

fn trash_root_dir() -> PathBuf {
    dirs::data_dir()
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("Trash")
}

fn validate_folder(folder: &str) -> Result<()> {
    let valid = !folder.is_empty()
        && folder != "."
        && folder != ".."
        && !folder.starts_with('.')
        && folder.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'_' || byte == b'+' || byte == b'-'
        });
    if valid {
        Ok(())
    } else {
        Err(LutrisError::InvalidPath(format!(
            "nome de versão inválido: {folder}"
        )))
    }
}

fn validate_archive_url(url: &str) -> Result<()> {
    if !url.starts_with("https://") {
        return Err(LutrisError::Config(
            "a URL do runner precisa usar https://".into(),
        ));
    }
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    if !without_query.ends_with(".tar.xz") {
        return Err(LutrisError::Config(
            "o arquivo do runner precisa terminar em .tar.xz".into(),
        ));
    }
    Ok(())
}

fn ensure_dir(dir: &Path) -> Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755))?;
    if let Some(parent) = dir.parent() {
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

fn ensure_absent(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Ok(_) => Err(LutrisError::Config(format!(
            "já existe uma versão em {}; remova-a antes de instalar",
            path.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Baixa, extrai, verifica e publica uma versão.
///
/// Em erro ou cancelamento, o download e o staging são removidos; nenhuma
/// versão existente é tocada. Cancelamento é sinalizado por
/// [`is_cancellation`].
pub fn install_wine_version(
    paths: &LutrisPaths,
    folder: &str,
    url: &str,
    mut progress: impl FnMut(RunnerProgress),
    cancel: &AtomicBool,
) -> Result<()> {
    validate_folder(folder)?;
    validate_archive_url(url)?;

    let wine_dir = paths.wine_runners_dir();
    ensure_dir(&wine_dir)?;

    let final_dir = wine_dir.join(folder);
    ensure_absent(&final_dir)?;

    let pid = std::process::id();
    let archive = wine_dir.join(format!(".download-{folder}-{pid}.tar.xz"));
    let staging = wine_dir.join(format!(".install-{folder}-{pid}"));

    let result = install_inner(
        folder,
        url,
        &wine_dir,
        &final_dir,
        &archive,
        &staging,
        &mut progress,
        cancel,
    );

    let _ = fs::remove_file(&archive);
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn install_inner(
    folder: &str,
    url: &str,
    wine_dir: &Path,
    final_dir: &Path,
    archive: &Path,
    staging: &Path,
    progress: &mut impl FnMut(RunnerProgress),
    cancel: &AtomicBool,
) -> Result<()> {
    if cancelled(cancel) {
        return Err(cancelled_error());
    }

    emit_progress(
        progress,
        folder,
        RunnerPhase::Checking,
        0,
        0,
        "consultando o servidor",
    );

    let download_bytes = head_size(url);
    let required = required_space(download_bytes);
    let free = free_bytes(wine_dir)?;
    if free < required {
        return Err(LutrisError::RunnerDiskFull {
            needed: required,
            free,
        });
    }

    download_to(url, archive, download_bytes, folder, progress, cancel)?;

    if cancelled(cancel) {
        return Err(cancelled_error());
    }
    check_xz_magic(archive)?;

    // Reconferência obrigatória entre download e extração.
    let free = free_bytes(wine_dir)?;
    if free < required {
        return Err(LutrisError::RunnerDiskFull {
            needed: required,
            free,
        });
    }

    emit_progress(
        progress,
        folder,
        RunnerPhase::Extracting,
        download_bytes.unwrap_or(0),
        download_bytes.unwrap_or(0),
        "extraindo",
    );
    stage_archive(archive, staging, download_bytes, cancel)?;

    if cancelled(cancel) {
        return Err(cancelled_error());
    }

    emit_progress(
        progress,
        folder,
        RunnerPhase::Verifying,
        download_bytes.unwrap_or(0),
        download_bytes.unwrap_or(0),
        "verificando",
    );
    publish_staged(staging, final_dir)?;

    emit_progress(
        progress,
        folder,
        RunnerPhase::Verifying,
        download_bytes.unwrap_or(0),
        download_bytes.unwrap_or(0),
        "instalado",
    );
    Ok(())
}

fn emit_progress(
    progress: &mut impl FnMut(RunnerProgress),
    folder: &str,
    phase: RunnerPhase,
    downloaded: u64,
    total: u64,
    message: &str,
) {
    let percent = if total > 0 {
        (downloaded.min(total) as f64 / total as f64) * 100.0
    } else {
        0.0
    };
    progress(RunnerProgress {
        folder: folder.to_string(),
        phase,
        downloaded,
        total,
        percent,
        message: message.to_string(),
    });
}

fn download_to(
    url: &str,
    target: &Path,
    expected: Option<u64>,
    folder: &str,
    progress: &mut impl FnMut(RunnerProgress),
    cancel: &AtomicBool,
) -> Result<()> {
    let response = transfer_agent().get(url).call().map_err(|error| {
        LutrisError::Config(format!("falha ao baixar a versão do Wine: {error}"))
    })?;
    let mut reader = response.into_reader();

    let handle = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(target)?;
    let mut writer = io::BufWriter::new(handle);

    let mut buffer = [0u8; DOWNLOAD_CHUNK];
    let mut downloaded: u64 = 0;
    let mut since_emit: u64 = 0;
    let mut last_emit = Instant::now();

    emit_progress(
        progress,
        folder,
        RunnerPhase::Downloading,
        0,
        expected.unwrap_or(0),
        "baixando",
    );

    loop {
        if cancelled(cancel) {
            return Err(cancelled_error());
        }
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                return Err(LutrisError::Config(format!(
                    "o download foi interrompido: {error}"
                )));
            }
        };
        writer.write_all(&buffer[..read])?;
        downloaded = downloaded.saturating_add(read as u64);
        if let Some(total) = expected {
            if downloaded > total {
                return Err(LutrisError::RunnerArchive(
                    "a resposta do servidor excedeu o Content-Length".into(),
                ));
            }
        }

        since_emit = since_emit.saturating_add(read as u64);
        if last_emit.elapsed() >= PROGRESS_INTERVAL || since_emit >= PROGRESS_BYTES {
            emit_progress(
                progress,
                folder,
                RunnerPhase::Downloading,
                downloaded,
                expected.unwrap_or(0),
                "baixando",
            );
            last_emit = Instant::now();
            since_emit = 0;
        }
    }

    writer.flush()?;
    writer
        .into_inner()
        .map_err(|error| LutrisError::Io(error.into_error()))?
        .sync_all()?;

    if let Some(total) = expected {
        if downloaded != total {
            return Err(LutrisError::RunnerArchive(format!(
                "download incompleto: {downloaded} de {total} bytes"
            )));
        }
    }

    emit_progress(
        progress,
        folder,
        RunnerPhase::Downloading,
        downloaded,
        expected.unwrap_or(downloaded),
        "download concluído",
    );
    Ok(())
}

fn check_xz_magic(path: &Path) -> Result<()> {
    let mut file = fs::File::open(path)?;
    let mut magic = [0u8; 6];
    file.read_exact(&mut magic).map_err(|_| {
        LutrisError::RunnerArchive("o arquivo é menor que o cabeçalho xz".into())
    })?;
    if magic != XZ_MAGIC {
        return Err(LutrisError::RunnerArchive(
            "o arquivo baixado não é um .tar.xz válido".into(),
        ));
    }
    Ok(())
}

/// Valida a pasta de uma versão e devolve seu caminho dentro de `runners/wine`.
fn checked_version_dir(
    paths: &LutrisPaths,
    folder: &str,
    game_running: bool,
    lutris_running: bool,
) -> Result<PathBuf> {
    validate_folder(folder)?;
    if game_running {
        return Err(LutrisError::AlreadyRunning);
    }
    if lutris_running {
        return Err(LutrisError::RunnerLutrisRunning);
    }

    let wine_dir = paths.wine_runners_dir();
    let path = wine_dir.join(folder);
    if path.parent() != Some(wine_dir.as_path()) {
        return Err(LutrisError::InvalidPath(format!(
            "a versão escapa de {}",
            wine_dir.display()
        )));
    }

    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(LutrisError::RunnerNotFound(folder.to_string()));
        }
        Err(error) => return Err(error.into()),
    };
    if metadata.file_type().is_symlink() {
        return Err(LutrisError::InvalidPath(format!(
            "{} é um link simbólico; remova o link manualmente",
            path.display()
        )));
    }
    if !metadata.is_dir() {
        return Err(LutrisError::RunnerNotFound(folder.to_string()));
    }

    Ok(path)
}

/// Remove uma versão para a lixeira, com função de lixeira injetável.
///
/// A checagem de dispositivo fica em [`remove_wine_version`], que conhece a
/// lixeira XDG real; esta variante existe para testes e para integrações que já
/// validaram a lixeira.
pub fn remove_wine_version_with(
    paths: &LutrisPaths,
    folder: &str,
    game_running: bool,
    trash: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    remove_wine_version_guarded(paths, folder, game_running, paths.lutris_running(), trash)
}

/// Variante testável de `remove_wine_version_with` com a checagem de Lutris
/// aberto injetável.
#[doc(hidden)]
pub fn remove_wine_version_guarded(
    paths: &LutrisPaths,
    folder: &str,
    game_running: bool,
    lutris_running: bool,
    trash: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let path = checked_version_dir(paths, folder, game_running, lutris_running)?;
    trash(&path)
}

/// Variante testável com `st_dev` injetável.
#[doc(hidden)]
pub fn remove_wine_version_checked(
    paths: &LutrisPaths,
    folder: &str,
    game_running: bool,
    lutris_running: bool,
    device: impl Fn(&Path) -> io::Result<u64>,
    trash: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let path = checked_version_dir(paths, folder, game_running, lutris_running)?;
    if !same_filesystem_with(&path, &trash_root_dir(), device) {
        return Err(LutrisError::RunnerTrash(
            "a lixeira está em outro filesystem; a remoção foi recusada para não apagar a versão"
                .into(),
        ));
    }
    trash(&path)
}

/// Remove uma versão para a lixeira XDG, recusando qualquer caso em que o
/// `trash` pudesse apagar de verdade (cross-device, symlink, Lutris aberto).
pub fn remove_wine_version(
    paths: &LutrisPaths,
    folder: &str,
    game_running: bool,
) -> Result<()> {
    remove_wine_version_checked(
        paths,
        folder,
        game_running,
        paths.lutris_running(),
        device_of_existing,
        |path| {
            trash::delete(path)
                .map_err(|error| LutrisError::RunnerTrash(error.to_string()))
        },
    )
}

/// Remove temporários órfãos (`.download-*`/`.install-*`) com mais de 24 h.
/// Pastas de versão nunca são tocadas.
pub fn cleanup_orphans(wine_dir: &Path, now: SystemTime) -> Result<()> {
    let entries = match fs::read_dir(wine_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(".download-") && !name.starts_with(".install-") {
            continue;
        }
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        let age = now.duration_since(modified).unwrap_or_default();
        if age < ORPHAN_AGE {
            continue;
        }
        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
    Ok(())
}
