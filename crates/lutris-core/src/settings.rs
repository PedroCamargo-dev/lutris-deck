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
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_yaml::Mapping;
use sha2::{Digest, Sha256};

use crate::error::Result;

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
