use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use serde::Serialize;

use crate::error::{LutrisError, Result};
use crate::paths::LutrisPaths;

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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiWineVersion {
    pub version: String,
    pub architecture: String,
    pub url: String,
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
}

fn not_implemented() -> LutrisError {
    LutrisError::Config("módulo de runners ainda não implementado".into())
}

/// Consulta as versões disponíveis no lutris.net.
pub fn fetch_wine_versions() -> Result<Vec<ApiWineVersion>> {
    Err(not_implemented())
}

/// Índice da versão recomendada, seguindo a cadeia do Lutris.
pub fn recommended_index(_versions: &[ApiWineVersion]) -> Option<usize> {
    None
}

/// Lista as versões existentes em `runners/wine/`.
pub fn installed_wine_versions(_paths: &LutrisPaths) -> Vec<InstalledWineVersion> {
    Vec::new()
}

/// Mapeia jogos para as pastas de Wine que eles usam.
pub fn wine_version_usage(_paths: &LutrisPaths) -> Result<WineUsage> {
    Ok(WineUsage::default())
}

/// Espaço livre em bytes, subindo até o primeiro ancestral existente.
pub fn free_bytes(_path: &Path) -> Result<u64> {
    Err(not_implemented())
}

/// Espaço necessário para uma instalação.
pub fn required_space(_download_bytes: Option<u64>) -> u64 {
    0
}

/// Tamanho do download via HEAD, quando o servidor informa.
pub fn head_size(_url: &str) -> Option<u64> {
    None
}

/// Pré-voo de espaço para a tela Runners.
pub fn preflight_wine_install(_paths: &LutrisPaths, _url: &str) -> Result<Preflight> {
    Err(not_implemented())
}

/// Extrai um `.tar.xz` para o staging, aplicando a política de segurança.
pub fn stage_archive(
    _archive: &Path,
    _staging: &Path,
    _expected_bytes: Option<u64>,
    _cancel: &AtomicBool,
) -> Result<()> {
    Err(not_implemented())
}

/// Publica o staging no caminho final, sem sobrescrever.
pub fn publish_staged(_staged: &Path, _final_dir: &Path) -> Result<()> {
    Err(not_implemented())
}

/// Verifica se dois caminhos estão no mesmo filesystem.
pub fn same_filesystem_with(
    _a: &Path,
    _b: &Path,
    _device: impl Fn(&Path) -> std::io::Result<u64>,
) -> bool {
    false
}

/// Baixa, extrai, verifica e publica uma versão.
pub fn install_wine_version(
    _paths: &LutrisPaths,
    _folder: &str,
    _url: &str,
    _progress: impl FnMut(RunnerProgress),
    _cancel: &AtomicBool,
) -> Result<()> {
    Err(not_implemented())
}

/// Remove uma versão para a lixeira, com função de lixeira injetável.
pub fn remove_wine_version_with(
    _paths: &LutrisPaths,
    _folder: &str,
    _game_running: bool,
    _trash: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    Err(not_implemented())
}

/// Remove uma versão para a lixeira XDG.
pub fn remove_wine_version(
    _paths: &LutrisPaths,
    _folder: &str,
    _game_running: bool,
) -> Result<()> {
    Err(not_implemented())
}

/// Nome da pasta de uma versão, igual ao Lutris.
pub fn version_folder(_version: &str, _architecture: &str) -> String {
    String::new()
}

/// Normaliza versões antigas sem sufixo de arquitetura.
pub fn normalize_wine_version(_value: &str, _system_arch: &str) -> String {
    String::new()
}

/// Remove temporários órfãos com mais de 24 h.
pub fn cleanup_orphans(_wine_dir: &Path, _now: SystemTime) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_compiles() {
        let _ = InstallHealth::Complete;
    }
}
