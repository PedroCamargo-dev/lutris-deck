use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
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
///
/// O arquivo final preserva o modo do original (`0600` quando o arquivo é
/// novo) e o backup é sempre `0600`.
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
        // Um YAML só com comentários parseia como `Null`; é o mesmo estado
        // vazio que o escritor de configuração aceita.
        if !parsed.is_mapping() && !parsed.is_null() {
            return Err(LutrisError::Config(
                "o YAML precisa ter um mapa na raiz; nada foi escrito".into(),
            ));
        }
    }

    let mode = existing_mode(target).unwrap_or(0o600);

    let backup = backup_current(target, backup_dir)?;

    let temp = target.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));

    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temp)?;
        file.write_all(content)?;
        // O umask pode reduzir o modo pedido no `open`; reaplica o exato antes
        // do fsync para que a mudança de modo também seja durável.
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
        file.sync_all()?;
    }

    if let Err(error) = std::fs::rename(&temp, target) {
        let _ = std::fs::remove_file(&temp);
        return Err(error.into());
    }

    sync_parent(target)?;

    Ok(backup)
}

/// Remove um arquivo guardando antes uma cópia `0600` em `backup_dir`.
///
/// Devolve `Ok(None)` quando o alvo não existe. O diretório pai é sincronizado
/// para que a remoção seja durável.
pub fn remove_with_backup(target: &Path, backup_dir: &Path) -> Result<Option<PathBuf>> {
    let Some(backup_path) = backup_current(target, backup_dir)? else {
        return Ok(None);
    };

    // O backup já está durável em `backup_dir` (que pode não ser o pai do alvo).
    std::fs::remove_file(target)?;
    sync_parent(target)?;

    Ok(Some(backup_path))
}

/// Modo Unix (`0o777`) do arquivo, se ele existir.
fn existing_mode(path: &Path) -> Option<u32> {
    path.metadata()
        .ok()
        .map(|meta| meta.permissions().mode() & 0o777)
}

/// Copia o estado atual do alvo para `backup_dir` sem interpretar o conteúdo.
///
/// Usa o mesmo esquema durável de `atomic_write_with_backup`: o backup é sempre
/// `0600`, recebe `sync_all` e o diretório do backup é sincronizado, para que a
/// cópia esteja durável antes de qualquer substituição/remoção do original.
/// Devolve `None` quando o alvo não existe.
pub(crate) fn backup_current(target: &Path, backup_dir: &Path) -> Result<Option<PathBuf>> {
    if !target.exists() {
        return Ok(None);
    }

    std::fs::create_dir_all(backup_dir)?;
    let backup_path = backup_path_for(target, backup_dir);
    std::fs::copy(target, &backup_path)?;
    std::fs::set_permissions(&backup_path, std::fs::Permissions::from_mode(0o600))?;
    std::fs::File::open(&backup_path)?.sync_all()?;
    sync_parent(&backup_path)?;

    Ok(Some(backup_path))
}

/// Nomeia o backup como `<file>.<stamp>.bak` dentro de `backup_dir`.
///
/// O timestamp usa resolução de nanossegundos para que duas escritas no mesmo
/// milissegundo não sobrescrevam o backup anterior.
fn backup_path_for(target: &Path, backup_dir: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.yml");
    let stamp = Utc::now().format("%Y%m%d-%H%M%S%.9f");
    backup_dir.join(format!("{file_name}.{stamp}.bak"))
}

/// `fsync` do diretório pai, tornando o rename/remoção durável.
fn sync_parent(path: &Path) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    std::fs::File::open(parent)?.sync_all()?;
    Ok(())
}

/// Restaura um backup de forma atômica, sem interpretar o conteúdo.
///
/// Diferente de `atomic_write_with_backup`, não valida YAML: o objetivo é
/// devolver exatamente os bytes anteriores, inclusive arquivos só com
/// comentários ou raiz `null`. O modo atual do alvo é preservado (`0600` quando
/// ele não existe) e o diretório pai é sincronizado após o rename.
pub fn restore_backup(backup: &Path, target: &Path) -> Result<()> {
    let content = std::fs::read(backup)?;
    restore_bytes_atomic(target, &content)
}

/// Grava `content` no alvo via temp + rename, sem parsear YAML.
pub(crate) fn restore_bytes_atomic(target: &Path, content: &[u8]) -> Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mode = existing_mode(target).unwrap_or(0o600);
    let temp = target.with_extension(format!(
        "restore-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));

    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temp)?;
        file.write_all(content)?;
        // O umask pode reduzir o modo pedido no `open`; reaplica antes do fsync.
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
        file.sync_all()?;
    }

    if let Err(error) = std::fs::rename(&temp, target) {
        let _ = std::fs::remove_file(&temp);
        return Err(error.into());
    }

    sync_parent(target)?;
    Ok(())
}

/// Caminho padrão do journal de backups do Deck (fora do Lutris).
pub fn backup_dir() -> PathBuf {
    LutrisPaths::deck_data_dir().join("backups")
}
