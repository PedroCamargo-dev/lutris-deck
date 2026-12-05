//! Tipos de configuração, proveniência e montagem da `ConfigView`.
//!
//! A `ConfigView` é o retrato que a UI consome: para cada opção do schema, o
//! valor efetivo, de qual camada ele veio (`system.yml` → runner → arquivo
//! local) e o que está definido apenas no arquivo em edição.
//!
//! Regras que vêm do Lutris e não podem ser simplificadas:
//! - `env` (só em `system:`) é mesclado **por chave** entre as camadas;
//! - `overrides` é um mapa inteiro: a camada mais alta que o define vence;
//! - a seção `game` só existe no arquivo do jogo; nunca é herdada.

use std::collections::BTreeMap;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_yaml::Mapping;
use sha2::{Digest, Sha256};

use crate::config::{
    atomic_write_with_backup, backup_current, remove_with_backup, restore_backup,
    restore_bytes_atomic,
};
use crate::db::Library;
use crate::error::{LutrisError, Result};
use crate::paths::{LutrisPaths, is_valid_runner_slug};
use crate::schema::SchemaResponse;

/// Escopo de configuração que a UI pode abrir.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConfigScope {
    System,
    Runner { runner: String },
    Game { game_id: i64 },
}

/// Nível do arquivo que está sendo editado (dita a precedência local).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ConfigLevel {
    System,
    Runner,
    Game,
}

/// Alvo já resolvido pelo backend: caminho a editar e as camadas herdadas.
#[derive(Debug, Clone)]
pub struct ConfigTarget {
    pub scope: ConfigScope,
    pub path: PathBuf,
    pub level: ConfigLevel,
    pub runner: Option<String>,
    pub runner_path: Option<PathBuf>,
    pub system_path: PathBuf,
    pub sections: Vec<String>,
}

/// Conteúdo já lido das três camadas para o alvo.
#[derive(Debug, Clone, Default)]
pub struct ConfigLayers {
    pub system: Mapping,
    pub runner: Mapping,
    pub local: Mapping,
    pub exists: bool,
    pub hash: String,
}

/// Camada de onde veio o valor efetivo.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Game,
    Runner,
    System,
    Default,
    Unset,
}

/// Uma opção de escolha vinda do schema do runner.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub value: Value,
    pub label: String,
}

/// Definição de uma opção, extraída do schema (`gog.yml`, `wine.yml`...).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OptionDef {
    pub section: String,
    pub option: String,
    pub kind: String,
    pub label: String,
    pub help: String,
    pub group: String,
    pub default: Option<Value>,
    pub choices: Option<Vec<Choice>>,
    pub advanced: bool,
    pub dynamic_default: bool,
    pub dynamic_choices: bool,
}

/// Definição + valor efetivo + proveniência de uma opção.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigEntry {
    pub section: String,
    pub option: String,
    pub kind: String,
    pub label: String,
    pub help: String,
    pub group: String,
    pub advanced: bool,
    pub effective: Option<Value>,
    pub origin: Origin,
    pub local: Option<Value>,
    pub overridden: bool,
    pub effective_origins: Option<BTreeMap<String, Origin>>,
    pub choices: Option<Vec<Choice>>,
    pub dynamic_default: bool,
    pub dynamic_choices: bool,
}

/// Entradas agrupadas na ordem em que o schema as apresenta.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigGroup {
    pub name: String,
    pub entries: Vec<ConfigEntry>,
}

/// Visão completa de um alvo de configuração.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    pub scope: ConfigScope,
    pub target_path: String,
    pub runner: Option<String>,
    pub exists: bool,
    pub hash: String,
    pub degraded: bool,
    pub note: Option<String>,
    pub groups: Vec<ConfigGroup>,
}

/// Mudança pedida pela UI (antes da aplicação no YAML).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigChange {
    pub section: String,
    pub key: String,
    pub subkey: Option<String>,
    pub value: Option<Value>,
    #[serde(default)]
    pub remove: bool,
}

/// Mudança registrada no journal, com valor anterior e posterior.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JournalChange {
    pub section: String,
    pub key: String,
    pub subkey: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub remove: bool,
}

/// Entrada do journal de escritas, usada para desfazer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntry {
    pub id: String,
    pub at: i64,
    pub scope: String,
    pub target_path: String,
    pub kind: String,
    pub changes: Vec<JournalChange>,
    pub backup: Option<String>,
    pub created: bool,
    pub result_hash: String,
    pub undoes: Option<String>,
}

/// Conteúdo cru de um YAML, para o editor avançado.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RawConfig {
    pub path: String,
    pub exists: bool,
    pub hash: String,
    pub text: String,
}

/// Resultado de uma escrita: entrada do journal e a view já recalculada.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigApplyResult {
    pub entry: JournalEntry,
    pub view: ConfigView,
}

/// SHA-256 em hexadecimal minúsculo, usado para detectar edições concorrentes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Resolve o escopo pedido pela UI no arquivo que será editado.
///
/// Esta é a única porta de entrada para escrita: todo caminho devolvido aqui já
/// passou pelas raízes permitidas e pela recusa de links simbólicos. Um
/// `configpath` vindo do `pga.db` é dado não confiável e precisa morrer aqui,
/// antes de qualquer leitura ou gravação.
pub fn resolve_target(paths: &LutrisPaths, scope: &ConfigScope) -> Result<ConfigTarget> {
    match scope {
        ConfigScope::System => {
            let path = system_target(paths)?;
            Ok(ConfigTarget {
                scope: scope.clone(),
                path: path.clone(),
                level: ConfigLevel::System,
                runner: None,
                runner_path: None,
                system_path: path,
                sections: vec!["system".into()],
            })
        }
        ConfigScope::Runner { runner } => {
            let path = runner_target(paths, runner)?;
            let system_path = system_target(paths)?;
            Ok(ConfigTarget {
                scope: scope.clone(),
                path: path.clone(),
                level: ConfigLevel::Runner,
                runner: Some(runner.clone()),
                runner_path: Some(path),
                system_path,
                sections: vec![runner.clone(), "system".into()],
            })
        }
        ConfigScope::Game { game_id } => {
            let game = Library::open(paths.clone())?.game(*game_id)?;
            let config_path = game.config_path.as_deref().ok_or_else(|| {
                LutrisError::ConfigNotFound(format!(
                    "o jogo {game_id} (\"{}\") não tem arquivo de configuração",
                    game.name
                ))
            })?;
            let path = game_config_path(paths, config_path)?;
            let runner = game.runner.clone();
            // A config do runner é só uma camada de leitura: se ela não estiver
            // sob `config_root`, o alvo continua válido sem a camada.
            let runner_path = runner
                .as_deref()
                .and_then(|runner| paths.runner_config_target(runner))
                .and_then(|path| ensure_inside(&paths.config_root(), &path).ok());
            let system_path = system_target(paths)?;

            let mut sections = vec!["game".to_string()];
            if let Some(runner) = &runner {
                sections.push(runner.clone());
            }
            sections.push("system".to_string());

            Ok(ConfigTarget {
                scope: scope.clone(),
                path,
                level: ConfigLevel::Game,
                runner,
                runner_path,
                system_path,
                sections,
            })
        }
    }
}

/// Raízes de onde o `system.yml` pode ser lido.
///
/// O Lutris mantém o arquivo em `CONFIG_DIR`, mas quando `CONFIG_DIR` existe e
/// ainda assim o arquivo foi descoberto em `DATA_DIR`, ele é legítimo. Fora
/// dessas duas raízes nada é aceito.
fn config_roots(paths: &LutrisPaths) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    push_unique(&mut roots, paths.config_root());
    push_unique(&mut roots, paths.data_dir.clone());
    roots
}

/// Raízes de onde a config de um jogo pode vir: sempre uma pasta `games/`.
///
/// Comparar somente com `config_root` aceitaria `pga.db` (e qualquer outro
/// arquivo do Lutris) como configuração de jogo. Exigir uma raiz `games/`
/// fecha esse caminho.
fn game_roots(paths: &LutrisPaths) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = &paths.games_dir {
        push_unique(&mut roots, dir.clone());
    }
    push_unique(&mut roots, paths.config_root().join("games"));
    push_unique(&mut roots, paths.data_dir.join("games"));
    roots
}

fn push_unique(roots: &mut Vec<PathBuf>, root: PathBuf) {
    if !roots.contains(&root) {
        roots.push(root);
    }
}

/// Valida o `configpath` de um jogo, que é dado não confiável vindo do `pga.db`.
///
/// Além das raízes `games/`, o arquivo precisa ser YAML: um `configpath` que
/// canonicamente cai no `pga.db` (por exemplo, com `games/` apontando para
/// `DATA_DIR`) não pode virar alvo de escrita, mesmo estando "dentro" de uma
/// raiz. Os YAMLs do Lutris usam `.yml`/`.yaml`.
fn game_config_path(paths: &LutrisPaths, config_path: &str) -> Result<PathBuf> {
    let path = ensure_inside_any(&game_roots(paths), Path::new(config_path))?;

    let is_yaml = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("yml") || extension.eq_ignore_ascii_case("yaml")
        });
    if !is_yaml {
        return Err(outside_roots(&path));
    }

    let db = std::fs::canonicalize(&paths.db_path).unwrap_or_else(|_| paths.db_path.clone());
    if path == db || path == paths.db_path {
        return Err(outside_roots(&path));
    }

    Ok(path)
}

/// Destino do `system.yml`, validado contra as raízes permitidas.
fn system_target(paths: &LutrisPaths) -> Result<PathBuf> {
    let path = paths.system_yml_target();
    if path.file_name().and_then(|name| name.to_str()) != Some("system.yml") {
        return Err(outside_roots(&path));
    }
    ensure_inside_any(&config_roots(paths), &path)
}

/// Destino do `<runner>.yml`, exigindo a pasta `runners/`.
fn runner_target(paths: &LutrisPaths, runner: &str) -> Result<PathBuf> {
    if !is_valid_runner_slug(runner) {
        return Err(outside_roots(Path::new(runner)));
    }
    let path = paths
        .runner_config_target(runner)
        .ok_or_else(|| outside_roots(Path::new(runner)))?;
    if path
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        != Some("runners")
    {
        return Err(outside_roots(&path));
    }
    ensure_inside(&paths.config_root(), &path)
}

fn ensure_inside(root: &Path, path: &Path) -> Result<PathBuf> {
    ensure_inside_any(&[root.to_path_buf()], path)
}

/// Confere que `path` está sob uma das `roots`, devolvendo o caminho canônico.
///
/// Para alvos existentes o link simbólico é recusado **antes** de resolver o
/// caminho, e a comparação usa os dois lados canônicos. Para alvos ainda
/// inexistentes (YAML que a UI vai criar) o ancestral existente mais próximo é
/// canonicalizado e os componentes restantes são acrescentados, de modo que o
/// caminho devolvido já seja o mesmo que `resolve_target` verá depois da
/// criação (journal e undo comparam caminhos canônicos). `..` é rejeitado.
/// Qualquer outro erro vira `InvalidPath`: o chamador nunca recebe um caminho
/// que não pôde ser verificado.
fn ensure_inside_any(roots: &[PathBuf], path: &Path) -> Result<PathBuf> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(LutrisError::ConfigSymlink);
            }
            let canonical = std::fs::canonicalize(path).map_err(|error| {
                LutrisError::InvalidPath(format!("{}: {error}", path.display()))
            })?;
            let allowed = roots.iter().any(|root| {
                std::fs::canonicalize(root)
                    .map(|root| canonical.starts_with(root))
                    .unwrap_or(false)
            });
            if allowed {
                Ok(canonical)
            } else {
                Err(outside_roots(path))
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if path
                .components()
                .any(|component| matches!(component, Component::ParentDir))
            {
                return Err(outside_roots(path));
            }
            let canonical = canonicalize_missing(path)?;
            let allowed = roots.iter().any(|root| {
                std::fs::canonicalize(root)
                    .map(|root| canonical.starts_with(root))
                    .unwrap_or_else(|_| canonical.starts_with(root) || path.starts_with(root))
            });
            if allowed {
                Ok(canonical)
            } else {
                Err(outside_roots(path))
            }
        }
        Err(error) => Err(LutrisError::InvalidPath(format!(
            "{}: {error}",
            path.display()
        ))),
    }
}

/// Canonicaliza um caminho que ainda não existe: resolve o ancestral existente
/// mais próximo e reanexa os componentes ausentes, na ordem original.
///
/// O ancestral pode ser um link simbólico de raiz (caso suportado pelo Deck); o
/// que importa é que a parte que já existe seja resolvida, para que a escrita e
/// as consultas ao journal usem exatamente o mesmo caminho depois da criação.
fn canonicalize_missing(path: &Path) -> Result<PathBuf> {
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut current = path;

    loop {
        match std::fs::symlink_metadata(current) {
            Ok(_) => {
                let mut canonical = std::fs::canonicalize(current).map_err(|error| {
                    LutrisError::InvalidPath(format!("{}: {error}", current.display()))
                })?;
                for component in missing.iter().rev() {
                    canonical.push(component);
                }
                return Ok(canonical);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let name = current
                    .file_name()
                    .map(|name| name.to_os_string())
                    .ok_or_else(|| outside_roots(path))?;
                missing.push(name);
                current = current.parent().ok_or_else(|| outside_roots(path))?;
            }
            Err(error) => {
                return Err(LutrisError::InvalidPath(format!(
                    "{}: {error}",
                    current.display()
                )));
            }
        }
    }
}

fn outside_roots(path: &Path) -> LutrisError {
    LutrisError::InvalidPath(format!(
        "{} não está dentro de uma raiz de configuração permitida",
        path.display()
    ))
}

/// Lê as três camadas do alvo: `system.yml`, config do runner e arquivo local.
///
/// `exists`/`hash` descrevem apenas o arquivo local, que é o que a UI edita e o
/// que o hash esperado protege. Arquivo ausente vira mapa vazio e hash de
/// `b""`, permitindo criar o YAML pelo mesmo contrato.
pub fn read_layers(target: &ConfigTarget) -> Result<ConfigLayers> {
    let (exists, local_bytes) = read_target(target)?;
    let mut layers = ConfigLayers {
        local: parse_root(&local_bytes)?,
        exists,
        hash: sha256_hex(&local_bytes),
        ..ConfigLayers::default()
    };

    if let Some(runner_path) = &target.runner_path {
        layers.runner = load_mapping(runner_path)?;
    }
    layers.system = load_mapping(&target.system_path)?;

    Ok(layers)
}

/// Lê um YAML de camada herdada: ausente/vazio/`null` vira mapa vazio.
fn load_mapping(path: &Path) -> Result<Mapping> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(LutrisError::ConfigSymlink);
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Mapping::new()),
        Err(error) => return Err(error.into()),
    }

    match std::fs::read(path) {
        Ok(bytes) => parse_root(&bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Mapping::new()),
        Err(error) => Err(error.into()),
    }
}

/// Opções do schema que pertencem ao nível editado.
///
/// Um runner desconhecido não invalida o alvo: sobra o catálogo de sistema.
pub fn pick_defs(
    schema: &SchemaResponse,
    level: ConfigLevel,
    runner: Option<&str>,
) -> Vec<OptionDef> {
    let mut defs = Vec::new();
    if let Some(schema_runner) = runner.and_then(|runner| {
        schema
            .runners
            .iter()
            .find(|schema_runner| schema_runner.slug == runner)
    }) {
        match level {
            ConfigLevel::System => {}
            ConfigLevel::Runner => defs.extend(schema_runner.runner.iter().cloned()),
            ConfigLevel::Game => {
                defs.extend(schema_runner.game.iter().cloned());
                defs.extend(schema_runner.runner.iter().cloned());
            }
        }
    }
    defs.extend(schema.system.iter().cloned());
    defs
}

/// Defaults efetivos do sistema, com o override do runner por cima.
pub fn defaults_for(schema: &SchemaResponse, runner: Option<&str>) -> BTreeMap<String, Value> {
    let mut defaults = schema.system_defaults.clone();
    if let Some(overrides) = runner.and_then(|runner| schema.system_defaults_by_runner.get(runner))
    {
        defaults.extend(overrides.clone());
    }
    defaults
}

/// Executa `f` segurando um lock exclusivo não bloqueante no arquivo dado.
///
/// O lock é do processo (flock), não um mutex: duas instâncias do Deck, ou um
/// segundo comando na mesma instância, não escrevem o mesmo YAML ao mesmo
/// tempo. O arquivo `0600` só marca a posse; o drop do `File` libera o lock.
pub fn with_config_lock<T>(lock_path: &Path, f: impl FnOnce() -> Result<T>) -> Result<T> {
    if let Some(parent) = lock_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }

    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(lock_path)?;
    // O umask pode reduzir o modo pedido na criação; reaplicar é best-effort.
    let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));

    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if locked != 0 {
        let error = std::io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::EWOULDBLOCK) => Err(LutrisError::ConfigLocked),
            _ => Err(error.into()),
        };
    }

    let result = f();
    drop(file);
    result
}

/// Monta a `ConfigView` de um alvo a partir do schema e das camadas lidas.
pub fn build_view(
    target: &ConfigTarget,
    defs: &[OptionDef],
    defaults: &BTreeMap<String, Value>,
    layers: &ConfigLayers,
) -> Result<ConfigView> {
    let mut groups: Vec<ConfigGroup> = Vec::new();

    for def in defs {
        let entry = build_entry(def, target, defaults, layers);
        match groups.iter_mut().find(|group| group.name == def.group) {
            Some(group) => group.entries.push(entry),
            None => groups.push(ConfigGroup {
                name: def.group.clone(),
                entries: vec![entry],
            }),
        }
    }

    Ok(ConfigView {
        scope: target.scope.clone(),
        target_path: target.path.to_string_lossy().into_owned(),
        runner: target.runner.clone(),
        exists: layers.exists,
        hash: layers.hash.clone(),
        degraded: false,
        note: None,
        groups,
    })
}

fn build_entry(
    def: &OptionDef,
    target: &ConfigTarget,
    defaults: &BTreeMap<String, Value>,
    layers: &ConfigLayers,
) -> ConfigEntry {
    // `local` e `overridden` refletem somente o arquivo em edição. Para `env`,
    // um mapa vazio não define chave alguma e conta como ausente.
    let is_env = def.section == "system" && def.option == "env";
    let local = if is_env {
        env_local(layers)
    } else {
        option_value(&layers.local, &def.section, &def.option).map(yaml_to_json)
    };

    let (effective, origin, effective_origins) = if is_env {
        match env_effective(target, layers) {
            Some((effective, origin, origins)) => (Some(effective), origin, Some(origins)),
            None => default_effective(def, defaults),
        }
    } else {
        // `overrides` cai aqui de propósito: escolher o mapa inteiro da
        // camada mais alta é exatamente a regra dele (não há merge).
        effective_from_layers(def, target, layers, defaults)
    };

    ConfigEntry {
        section: def.section.clone(),
        option: def.option.clone(),
        kind: def.kind.clone(),
        label: def.label.clone(),
        help: def.help.clone(),
        group: def.group.clone(),
        advanced: def.advanced,
        effective,
        origin,
        local: local.clone(),
        overridden: local.is_some(),
        effective_origins,
        choices: def.choices.clone(),
        dynamic_default: def.dynamic_default,
        dynamic_choices: def.dynamic_choices,
    }
}

/// Camadas que podem definir uma opção, da mais alta para a mais baixa.
fn layer_stack<'a>(
    target: &ConfigTarget,
    layers: &'a ConfigLayers,
    section: &str,
) -> Vec<(Origin, &'a Mapping)> {
    let local = (local_origin(target.level), &layers.local);
    match section {
        "game" => vec![local],
        "system" => vec![
            local,
            (Origin::Runner, &layers.runner),
            (Origin::System, &layers.system),
        ],
        _ => vec![local, (Origin::Runner, &layers.runner)],
    }
}

fn local_origin(level: ConfigLevel) -> Origin {
    match level {
        ConfigLevel::System => Origin::System,
        ConfigLevel::Runner => Origin::Runner,
        ConfigLevel::Game => Origin::Game,
    }
}

fn effective_from_layers(
    def: &OptionDef,
    target: &ConfigTarget,
    layers: &ConfigLayers,
    defaults: &BTreeMap<String, Value>,
) -> (Option<Value>, Origin, Option<BTreeMap<String, Origin>>) {
    for (origin, mapping) in layer_stack(target, layers, &def.section) {
        if let Some(value) = option_value(mapping, &def.section, &def.option) {
            return (Some(yaml_to_json(value)), origin, None);
        }
    }
    default_effective(def, defaults)
}

fn default_effective(
    def: &OptionDef,
    defaults: &BTreeMap<String, Value>,
) -> (Option<Value>, Origin, Option<BTreeMap<String, Origin>>) {
    match defaults.get(&def.option).or(def.default.as_ref()) {
        Some(value) => (Some(value.clone()), Origin::Default, None),
        None => (None, Origin::Unset, None),
    }
}

/// Mescla `env` de baixo para cima (`system` → runner → local), guardando a
/// origem de cada chave. Devolve `None` quando nenhuma camada define `env`.
fn env_effective(
    target: &ConfigTarget,
    layers: &ConfigLayers,
) -> Option<(Value, Origin, BTreeMap<String, Origin>)> {
    let stack = [
        (Origin::System, &layers.system),
        (Origin::Runner, &layers.runner),
        (local_origin(target.level), &layers.local),
    ];

    let mut merged: BTreeMap<String, (Value, Origin)> = BTreeMap::new();
    let mut highest: Option<Origin> = None;

    for (origin, mapping) in stack {
        let Some(env) = option_mapping(mapping, "system", "env") else {
            continue;
        };
        let mut contributed = false;
        for (key, value) in env {
            let Some(key) = key.as_str() else {
                continue;
            };
            merged.insert(key.to_string(), (yaml_to_json(value), origin));
            contributed = true;
        }
        // Só conta como camada de origem quem define ao menos uma chave.
        if contributed {
            highest = Some(origin);
        }
    }

    let highest = highest?;
    let mut effective = serde_json::Map::new();
    let mut origins = BTreeMap::new();
    for (key, (value, origin)) in merged {
        effective.insert(key.clone(), value);
        origins.insert(key, origin);
    }

    Some((Value::Object(effective), highest, origins))
}

/// Mapa `env` do arquivo local, somente quando ele define ao menos uma chave.
fn env_local(layers: &ConfigLayers) -> Option<Value> {
    let env = option_mapping(&layers.local, "system", "env")?;
    let mut object = serde_json::Map::new();
    for (key, value) in env {
        if let Some(key) = key.as_str() {
            object.insert(key.to_string(), yaml_to_json(value));
        }
    }
    (!object.is_empty()).then_some(Value::Object(object))
}

fn option_value<'a>(
    root: &'a Mapping,
    section: &str,
    option: &str,
) -> Option<&'a serde_yaml::Value> {
    root.get(section)?.as_mapping()?.get(option)
}

fn option_mapping<'a>(root: &'a Mapping, section: &str, option: &str) -> Option<&'a Mapping> {
    option_value(root, section, option)?.as_mapping()
}

/// Converte YAML em JSON preservando a forma que a UI espera.
///
/// Chaves de mapa que não são strings são descartadas: o contrato IPC usa
/// objetos JSON, que só aceitam chaves textuais.
fn yaml_to_json(value: &serde_yaml::Value) -> Value {
    use serde_yaml::Value as Yaml;

    match value {
        Yaml::Null => Value::Null,
        Yaml::Bool(value) => Value::Bool(*value),
        Yaml::Number(number) => {
            if let Some(value) = number.as_i64() {
                Value::from(value)
            } else if let Some(value) = number.as_u64() {
                Value::from(value)
            } else {
                number
                    .as_f64()
                    .and_then(serde_json::Number::from_f64)
                    .map_or(Value::Null, Value::Number)
            }
        }
        Yaml::String(value) => Value::String(value.clone()),
        Yaml::Sequence(values) => Value::Array(values.iter().map(yaml_to_json).collect()),
        Yaml::Mapping(mapping) => Value::Object(
            mapping
                .iter()
                .filter_map(|(key, value)| {
                    key.as_str()
                        .map(|key| (key.to_string(), yaml_to_json(value)))
                })
                .collect(),
        ),
        Yaml::Tagged(tagged) => yaml_to_json(&tagged.value),
    }
}

/// Converte JSON em YAML para gravar o que a UI pediu.
fn json_to_yaml(value: &Value) -> serde_yaml::Value {
    use serde_yaml::Value as Yaml;

    match value {
        Value::Null => Yaml::Null,
        Value::Bool(value) => Yaml::Bool(*value),
        Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                Yaml::Number(value.into())
            } else if let Some(value) = number.as_u64() {
                Yaml::Number(value.into())
            } else {
                Yaml::Number(number.as_f64().unwrap_or_default().into())
            }
        }
        Value::String(value) => Yaml::String(value.clone()),
        Value::Array(values) => Yaml::Sequence(values.iter().map(json_to_yaml).collect()),
        Value::Object(object) => Yaml::Mapping(
            object
                .iter()
                .map(|(key, value)| (Yaml::String(key.clone()), json_to_yaml(value)))
                .collect(),
        ),
    }
}

/// Desempata entradas do journal criadas no mesmo nanossegundo.
static JOURNAL_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Chave estável do escopo, registrada no journal junto com cada escrita.
pub fn scope_key(scope: &ConfigScope) -> String {
    match scope {
        ConfigScope::System => "system".to_string(),
        ConfigScope::Runner { runner } => format!("runner:{runner}"),
        ConfigScope::Game { game_id } => format!("game:{game_id}"),
    }
}

/// Lê os bytes atuais do alvo, recusando links simbólicos.
///
/// Devolve `(existed, bytes)`; um alvo ausente vira `(false, vec![])`.
fn read_target(target: &ConfigTarget) -> Result<(bool, Vec<u8>)> {
    match std::fs::symlink_metadata(&target.path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(LutrisError::ConfigSymlink);
            }
            Ok((true, std::fs::read(&target.path)?))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok((false, Vec::new())),
        Err(error) => Err(error.into()),
    }
}

/// Aplica mudanças a **um único** arquivo do alvo, com backup e journal.
///
/// Ordem das guardas: `guard()` (Lutris fechado) roda antes de qualquer I/O;
/// depois o alvo é recusado se for link simbólico; por fim o hash esperado
/// precisa bater com o conteúdo atual. Qualquer falha deixa o arquivo e o
/// journal intactos: se o journal não puder ser anexado depois da escrita, o
/// alvo é revertido. Assim `Err` sempre significa "nada mudou".
pub fn apply_changes(
    target: &ConfigTarget,
    changes: &[ConfigChange],
    expected_hash: &str,
    journal_path: &Path,
    backup_dir: &Path,
    guard: impl FnOnce() -> Result<()>,
) -> Result<JournalEntry> {
    guard()?;

    let (existed, before_bytes) = read_target(target)?;

    if sha256_hex(&before_bytes) != expected_hash {
        return Err(LutrisError::ConfigStale);
    }

    let mut root = parse_root(&before_bytes)?;
    let mut journal_changes = Vec::with_capacity(changes.len());
    let mut touched: Vec<String> = Vec::new();

    for change in changes {
        if !target
            .sections
            .iter()
            .any(|section| section == &change.section)
        {
            return Err(LutrisError::Config(format!(
                "a seção '{}' não pertence a este arquivo",
                change.section
            )));
        }
        if !touched.contains(&change.section) {
            touched.push(change.section.clone());
        }
        journal_changes.push(apply_change(&mut root, change)?);
    }

    // Uma remoção que esvaziou a seção remove a seção inteira; nada mais é
    // podado, para não apagar chaves que o Deck não gerencia.
    for section in &touched {
        let key = serde_yaml::Value::String(section.clone());
        let empty = root
            .get(&key)
            .and_then(serde_yaml::Value::as_mapping)
            .is_some_and(Mapping::is_empty);
        if empty {
            root.remove(&key);
        }
    }

    let mut text = serde_yaml::to_string(&serde_yaml::Value::Mapping(root))?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let bytes = text.into_bytes();

    let backup = atomic_write_with_backup(&target.path, &bytes, backup_dir)?;
    let entry = JournalEntry {
        id: journal_id(),
        at: Utc::now().timestamp(),
        scope: scope_key(&target.scope),
        target_path: target.path.to_string_lossy().into_owned(),
        kind: "apply".to_string(),
        changes: journal_changes,
        backup: backup
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        created: !existed,
        result_hash: sha256_hex(&bytes),
        undoes: None,
    };

    // `Err` precisa significar "nada mudou": se a entrada não puder ser
    // registrada, desfaz a escrita antes de propagar o erro. O rollback usa o
    // backup cru (sem validação de YAML), porque o alvo pode ser um arquivo só
    // com comentários ou de raiz `null`, que `atomic_write_with_backup` recusa.
    if let Err(journal_error) = append_journal(journal_path, &entry) {
        let rollback = if existed {
            match &backup {
                Some(backup) => restore_backup(backup, &target.path),
                None => restore_bytes_atomic(&target.path, &before_bytes),
            }
        } else {
            remove_with_backup(&target.path, backup_dir).map(|_| ())
        };
        return match rollback {
            Ok(()) => Err(journal_error),
            Err(rollback_error) => Err(LutrisError::Config(format!(
                "journal falhou: {journal_error}; rollback falhou: {rollback_error}"
            ))),
        };
    }

    Ok(entry)
}

/// Acrescenta uma entrada ao journal (uma linha JSON, arquivo `0600`).
///
/// O diretório pai é criado se preciso. `mode(0o600)` só vale na criação, então
/// o modo é reaplicado no handle já aberto para arquivos antigos (best-effort).
/// Quando o arquivo é criado agora, o diretório pai também é sincronizado, mas
/// de forma **best-effort**: o `sync_all` da linha (obrigatório) já garante o
/// conteúdo, e propagar erro de fsync de diretório faria o chamador reverter o
/// alvo depois de a linha existir, deixando uma entrada fantasma no journal.
pub fn append_journal(path: &Path, entry: &JournalEntry) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let created = !path.exists();
    let mut line = serde_json::to_string(entry)
        .map_err(|error| LutrisError::Config(format!("entrada do journal inválida: {error}")))?;
    line.push('\n');

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
    file.write_all(line.as_bytes())?;
    file.sync_all()?;

    if created
        && let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
    {
        let _ = std::fs::File::open(parent).and_then(|directory| directory.sync_all());
    }

    Ok(())
}

/// Lê o histórico de escritas de um alvo, na ordem em que foi gravado.
///
/// Linhas vazias ou que não sejam JSON válido são ignoradas: uma escrita
/// interrompida não pode impedir o undo das entradas anteriores.
pub fn read_journal(path: &Path, target_path: &str) -> Result<Vec<JournalEntry>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };

    Ok(text
        .lines()
        .filter_map(|line| serde_json::from_str::<JournalEntry>(line.trim()).ok())
        .filter(|entry| entry.target_path == target_path)
        .collect())
}

/// Lê o YAML cru do alvo para o editor avançado.
///
/// Arquivo ausente devolve texto vazio e o hash de `b""`, para que a UI possa
/// criar o arquivo a partir do mesmo contrato de hash esperado.
pub fn read_raw(target: &ConfigTarget) -> Result<RawConfig> {
    let (exists, text) = match std::fs::read_to_string(&target.path) {
        Ok(text) => (true, text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (false, String::new()),
        Err(error) => return Err(error.into()),
    };

    Ok(RawConfig {
        path: target.path.to_string_lossy().into_owned(),
        exists,
        hash: sha256_hex(text.as_bytes()),
        text,
    })
}

/// Substitui o YAML inteiro do alvo, com backup e journal.
///
/// Mesmas guardas de `apply_changes`: `guard()`, recusa de link simbólico e
/// hash esperado. O texto precisa ser um mapa na raiz (vazio ou só comentários
/// também valem). `Err` significa "nada mudou": uma falha ao registrar o
/// journal reverte a escrita.
pub fn save_raw(
    target: &ConfigTarget,
    text: &str,
    expected_hash: &str,
    journal_path: &Path,
    backup_dir: &Path,
    guard: impl FnOnce() -> Result<()>,
) -> Result<JournalEntry> {
    guard()?;

    let (existed, before_bytes) = read_target(target)?;
    if sha256_hex(&before_bytes) != expected_hash {
        return Err(LutrisError::ConfigStale);
    }

    if !text.is_empty() {
        let parsed: serde_yaml::Value = serde_yaml::from_str(text).map_err(|error| {
            LutrisError::Config(format!("YAML inválido, nada foi escrito: {error}"))
        })?;
        // Um arquivo só com comentários parseia como `Null`, que é o mesmo
        // estado vazio aceito por `apply_changes`.
        if !parsed.is_mapping() && !parsed.is_null() {
            return Err(LutrisError::Config(
                "o YAML precisa ter um mapa na raiz; nada foi escrito".into(),
            ));
        }
    }

    let bytes = text.as_bytes();
    let backup = atomic_write_with_backup(&target.path, bytes, backup_dir)?;
    let entry = JournalEntry {
        id: journal_id(),
        at: Utc::now().timestamp(),
        scope: scope_key(&target.scope),
        target_path: target.path.to_string_lossy().into_owned(),
        kind: "raw".to_string(),
        changes: Vec::new(),
        backup: backup
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        created: !existed,
        result_hash: sha256_hex(bytes),
        undoes: None,
    };

    if let Err(journal_error) = append_journal(journal_path, &entry) {
        return match rollback_after_journal_failure(
            &target.path,
            existed,
            &before_bytes,
            backup_dir,
        ) {
            Ok(()) => Err(journal_error),
            Err(rollback_error) => Err(LutrisError::Config(format!(
                "journal falhou: {journal_error}; rollback falhou: {rollback_error}"
            ))),
        };
    }

    Ok(entry)
}

/// Desfaz a última escrita ainda não desfeita do alvo.
///
/// A escolha é sempre a entrada mais recente com `kind != "undo"` cujo `id`
/// não apareça em nenhum `undoes`. Antes de tocar no arquivo, o hash atual
/// precisa bater com o `result_hash` da entrada; caso contrário o arquivo mudou
/// fora do Deck e a operação é recusada com `ConfigStale`.
///
/// A restauração usa os bytes exatos do backup (sem validação de YAML) e guarda
/// antes uma cópia durável do estado atual, que vira o `backup` da entry `undo`.
pub fn undo_last(
    target: &ConfigTarget,
    journal_path: &Path,
    backup_dir: &Path,
    guard: impl FnOnce() -> Result<()>,
) -> Result<JournalEntry> {
    guard()?;

    let (existed, before_bytes) = read_target(target)?;
    let target_key = target.path.to_string_lossy();
    let entries = read_journal(journal_path, target_key.as_ref())?;

    let undone: Vec<&str> = entries
        .iter()
        .filter_map(|entry| entry.undoes.as_deref())
        .collect();
    let entry = entries
        .iter()
        .rev()
        .find(|entry| entry.kind != "undo" && !undone.contains(&entry.id.as_str()))
        .cloned()
        .ok_or_else(|| LutrisError::Config("não há alteração para desfazer".into()))?;

    if (entry.created && !existed) || sha256_hex(&before_bytes) != entry.result_hash {
        return Err(LutrisError::ConfigStale);
    }

    let (result_hash, backup, created) = if entry.created {
        let removed = remove_with_backup(&target.path, backup_dir)?;
        (
            sha256_hex(b""),
            removed.map(|path| path.to_string_lossy().into_owned()),
            true,
        )
    } else {
        let backup_path = entry
            .backup
            .clone()
            .ok_or_else(|| LutrisError::Config("a entrada não tem backup para restaurar".into()))?;
        let content = std::fs::read(&backup_path)?;
        // O estado atual ganha uma cópia durável antes do restore, mas o
        // conteúdo restaurado não passa pela validação YAML: arquivos só com
        // comentários ou de raiz `null` são estados válidos e precisam voltar
        // byte a byte.
        let safety = backup_current(&target.path, backup_dir)?;
        restore_backup(Path::new(&backup_path), &target.path)?;
        (
            sha256_hex(&content),
            safety.map(|path| path.to_string_lossy().into_owned()),
            false,
        )
    };

    let undo_entry = JournalEntry {
        id: journal_id(),
        at: Utc::now().timestamp(),
        scope: scope_key(&target.scope),
        target_path: target_key.into_owned(),
        kind: "undo".to_string(),
        changes: Vec::new(),
        backup,
        created,
        result_hash,
        undoes: Some(entry.id.clone()),
    };

    if let Err(journal_error) = append_journal(journal_path, &undo_entry) {
        return match rollback_after_journal_failure(
            &target.path,
            existed,
            &before_bytes,
            backup_dir,
        ) {
            Ok(()) => Err(journal_error),
            Err(rollback_error) => Err(LutrisError::Config(format!(
                "journal falhou: {journal_error}; rollback falhou: {rollback_error}"
            ))),
        };
    }

    Ok(undo_entry)
}

/// Devolve o alvo ao estado anterior quando o journal não pôde ser anexado.
///
/// Usa os bytes crus guardados pelo chamador (sem validação de YAML) e remove o
/// arquivo quando a operação o criou.
fn rollback_after_journal_failure(
    target: &Path,
    existed: bool,
    before_bytes: &[u8],
    backup_dir: &Path,
) -> Result<()> {
    if existed {
        restore_bytes_atomic(target, before_bytes)
    } else {
        remove_with_backup(target, backup_dir).map(|_| ())
    }
}

/// Interpreta o YAML do alvo: vazio/comentário vira mapa vazio; a raiz precisa
/// ser um mapa para que as seções possam ser editadas.
fn parse_root(bytes: &[u8]) -> Result<Mapping> {
    if bytes.is_empty() {
        return Ok(Mapping::new());
    }
    match serde_yaml::from_slice(bytes)? {
        serde_yaml::Value::Null => Ok(Mapping::new()),
        serde_yaml::Value::Mapping(mapping) => Ok(mapping),
        _ => Err(LutrisError::Config(
            "o YAML precisa ter um mapa na raiz".into(),
        )),
    }
}

/// Obtém (ou cria) o mapa da seção; `null` conta como mapa vazio.
fn section_mut<'a>(root: &'a mut Mapping, section: &str) -> Result<&'a mut Mapping> {
    let key = serde_yaml::Value::String(section.to_string());
    if !root.contains_key(&key) {
        root.insert(key.clone(), serde_yaml::Value::Mapping(Mapping::new()));
    }
    let slot = root.get_mut(&key).ok_or_else(|| {
        LutrisError::Config(format!("não foi possível obter a seção '{section}'"))
    })?;
    if slot.is_null() {
        *slot = serde_yaml::Value::Mapping(Mapping::new());
    }
    slot.as_mapping_mut()
        .ok_or_else(|| LutrisError::Config(format!("a seção '{section}' não é um mapa")))
}

/// Aplica uma mudança e devolve o diff para o journal.
fn apply_change(root: &mut Mapping, change: &ConfigChange) -> Result<JournalChange> {
    let section = section_mut(root, &change.section)?;
    let key = serde_yaml::Value::String(change.key.clone());
    let value = json_to_yaml(change.value.as_ref().unwrap_or(&Value::Null));
    let before;
    let after;

    match &change.subkey {
        Some(subkey) => {
            let subkey_value = serde_yaml::Value::String(subkey.clone());
            if change.remove {
                let mut removed = None;
                let mut emptied = false;
                if let Some(slot) = section.get_mut(&key) {
                    if let Some(map) = slot.as_mapping_mut() {
                        removed = map.remove(&subkey_value);
                        emptied = map.is_empty();
                    } else if !slot.is_null() {
                        return Err(not_a_mapping(&change.key));
                    }
                }
                if emptied {
                    section.remove(&key);
                }
                before = removed.as_ref().map(yaml_to_json);
                after = None;
            } else {
                if !section.contains_key(&key) {
                    section.insert(key.clone(), serde_yaml::Value::Mapping(Mapping::new()));
                }
                let slot = section
                    .get_mut(&key)
                    .ok_or_else(|| not_a_mapping(&change.key))?;
                if slot.is_null() {
                    *slot = serde_yaml::Value::Mapping(Mapping::new());
                }
                let map = slot
                    .as_mapping_mut()
                    .ok_or_else(|| not_a_mapping(&change.key))?;
                before = map.get(&subkey_value).map(yaml_to_json);
                map.insert(subkey_value.clone(), value);
                after = map.get(&subkey_value).map(yaml_to_json);
            }
        }
        None => {
            if change.remove {
                before = section.remove(&key).as_ref().map(yaml_to_json);
                after = None;
            } else {
                before = section.get(&key).map(yaml_to_json);
                section.insert(key.clone(), value);
                after = section.get(&key).map(yaml_to_json);
            }
        }
    }

    Ok(JournalChange {
        section: change.section.clone(),
        key: change.key.clone(),
        subkey: change.subkey.clone(),
        before,
        after,
        remove: change.remove,
    })
}

fn not_a_mapping(key: &str) -> LutrisError {
    LutrisError::Config(format!(
        "a chave '{key}' não é um mapa; não é possível usar subchave"
    ))
}

fn journal_id() -> String {
    let nanos = Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let sequence = JOURNAL_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{nanos}-{sequence}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
