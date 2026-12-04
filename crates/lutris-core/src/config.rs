use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde_yaml::{Mapping, Value};

use crate::error::{LutrisError, Result};
use crate::paths::LutrisPaths;

/// Lê um YAML do Lutris.
pub fn load_yaml(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path)?;
    if text.trim().is_empty() {
        return Ok(Value::Mapping(Mapping::new()));
    }
    Ok(serde_yaml::from_str(&text)?)
}

/// Merge profundo: mapas se combinam, escalares/listas do overlay vencem.
pub fn deep_merge(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Mapping(base_map), Value::Mapping(overlay_map)) => {
            for (key, value) in overlay_map {
                match base_map.get_mut(&key) {
                    Some(existing) => deep_merge(existing, value),
                    None => {
                        base_map.insert(key, value);
                    }
                }
            }
        }
        (base_value, overlay_value) => *base_value = overlay_value,
    }
}

/// Resolve a herança real do Lutris (menor → maior precedência):
/// `system.yml` → `runners/<runner>.yml` → `games/<config>.yml`.
///
/// O merge é por arquivo. Como as seções (`system`, `game`, `<runner>`) têm
/// nomes distintos, o resultado é equivalente ao `LutrisConfig` do Lutris.
pub fn resolve_effective(
    paths: &LutrisPaths,
    runner: Option<&str>,
    game_config: Option<&Path>,
) -> Result<Value> {
    let mut effective = Value::Mapping(Mapping::new());

    if let Some(system) = &paths.system_yml {
        if system.exists() {
            deep_merge(&mut effective, load_yaml(system)?);
        }
    }

    if let Some(runner) = runner {
        if let Some(runner_config) = paths.runner_config_path(runner) {
            deep_merge(&mut effective, load_yaml(&runner_config)?);
        }
    }

    if let Some(game_config) = game_config {
        if game_config.exists() {
            deep_merge(&mut effective, load_yaml(game_config)?);
        }
    }

    Ok(effective)
}

/// Escreve um YAML com backup, arquivo temporário no mesmo diretório, fsync e
/// rename atômico. Devolve o caminho do backup (quando havia original).
///
/// Regra de ouro: nunca chamar isto com o Lutris aberto. A checagem fica na
/// camada de comando da UI; aqui a operação é sempre reversível.
pub fn atomic_write_with_backup(
    target: &Path,
    content: &[u8],
    backup_dir: &Path,
) -> Result<Option<PathBuf>> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::create_dir_all(backup_dir)?;

    // Valida antes de tocar no arquivo original.
    if !content.is_empty() {
        let parsed: Value = serde_yaml::from_slice(content)
            .map_err(|e| LutrisError::Config(format!("YAML inválido, nada foi escrito: {e}")))?;
        if !parsed.is_mapping() {
            return Err(LutrisError::Config(
                "o YAML precisa ter um mapa na raiz; nada foi escrito".into(),
            ));
        }
    }

    let backup = if target.exists() {
        let file_name = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.yml");
        let stamp = Utc::now().format("%Y%m%d-%H%M%S%.3f");
        let backup_path = backup_dir.join(format!("{file_name}.{stamp}.bak"));
        std::fs::copy(target, &backup_path)?;
        Some(backup_path)
    } else {
        None
    };

    let temp = target.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));

    {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(content)?;
        file.sync_all()?;
    }

    if let Err(error) = std::fs::rename(&temp, target) {
        let _ = std::fs::remove_file(&temp);
        return Err(error.into());
    }

    Ok(backup)
}

/// Restaura um backup de forma atômica.
pub fn restore_backup(backup: &Path, target: &Path) -> Result<()> {
    let content = std::fs::read(backup)?;
    let temp = target.with_extension(format!(
        "restore-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&content)?;
        file.sync_all()?;
    }
    std::fs::rename(&temp, target)?;
    Ok(())
}

/// Caminho padrão do journal de backups do Deck (fora do Lutris).
pub fn backup_dir() -> PathBuf {
    LutrisPaths::deck_data_dir().join("backups")
}
