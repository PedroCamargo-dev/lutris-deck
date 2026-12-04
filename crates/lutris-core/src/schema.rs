//! Catálogo de opções do Lutris (system + runners) extraído do Python.
//!
//! O Deck não mantém um schema estático: a lista de opções muda entre versões
//! do Lutris e é traduzida. `schema.py` lê `sysoptions` e os módulos de runner
//! e devolve JSON; aqui ele é validado, cacheado e, em caso de falha, vira uma
//! resposta **degradada** (a UI oferece o YAML bruto).
//!
//! Regras:
//! - `pga.db` nunca é aberto por este módulo;
//! - o cache é do Deck (`0600`), não config do Lutris, e pode ser apagado a
//!   qualquer momento;
//! - o processo Python tem timeout; o stdout é lido numa thread para não
//!   travar o filho quando o JSON passa do buffer do pipe.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wait_timeout::ChildExt;

use crate::cli::LutrisCli;
use crate::error::{LutrisError, Result};
use crate::paths::{is_valid_runner_slug, LutrisPaths};
use crate::settings::OptionDef;

/// Versão do formato/cache. Mude quando o payload do `schema.py` mudar.
pub const SCHEMA_VERSION: u32 = 1;

const SCHEMA_PY: &str = include_str!("schema.py");
const EXTRACT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SchemaResponse {
    pub schema_version: u32,
    pub lutris_version: Option<String>,
    pub generated_at: i64,
    pub degraded: bool,
    pub reason: Option<String>,
    pub system: Vec<OptionDef>,
    pub system_defaults: BTreeMap<String, Value>,
    pub system_defaults_by_runner: BTreeMap<String, BTreeMap<String, Value>>,
    pub runners: Vec<RunnerSchema>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunnerSchema {
    pub slug: String,
    pub label: String,
    pub game: Vec<OptionDef>,
    pub runner: Vec<OptionDef>,
    pub error: Option<String>,
}

/// Formato bruto que `schema.py` escreve no stdout.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaPayload {
    ok: bool,
    lutris_version: Option<String>,
    #[serde(default)]
    system: Vec<OptionDef>,
    #[serde(default)]
    system_defaults: BTreeMap<String, Value>,
    #[serde(default)]
    system_defaults_by_runner: BTreeMap<String, BTreeMap<String, Value>>,
    #[serde(default)]
    runners: Vec<RunnerSchema>,
    #[serde(default)]
    error: Option<String>,
}

/// Valida o JSON do script e o converte na resposta pública.
pub fn parse_schema_json(json: &str) -> Result<SchemaResponse> {
    let payload: SchemaPayload = serde_json::from_str(json)
        .map_err(|e| LutrisError::SchemaUnavailable(format!("JSON inválido do catálogo: {e}")))?;

    if !payload.ok {
        return Err(LutrisError::SchemaUnavailable(
            payload
                .error
                .unwrap_or_else(|| "o script não informou o motivo".into()),
        ));
    }

    Ok(SchemaResponse {
        schema_version: SCHEMA_VERSION,
        lutris_version: payload.lutris_version,
        generated_at: Utc::now().timestamp(),
        degraded: false,
        reason: None,
        system: payload.system,
        system_defaults: payload.system_defaults,
        system_defaults_by_runner: payload.system_defaults_by_runner,
        runners: payload.runners,
    })
}

/// Todos os runners que o Lutris pode ter: os do banco, os diretórios
/// instalados, os configs em `runners/*.yml` e os dois que sempre existem.
///
/// A ordenação/remoção de duplicatas vem do `BTreeSet`, então o resultado é
/// estável e comparável com o cache.
pub fn schema_candidates(paths: &LutrisPaths, db_runners: &[String]) -> Vec<String> {
    let mut slugs: BTreeSet<String> = db_runners.iter().cloned().collect();

    if let Some(dir) = &paths.runners_dir {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                if let Some(name) = entry.file_name().to_str() {
                    slugs.insert(name.to_string());
                }
            }
        }
    }

    if let Ok(entries) = std::fs::read_dir(paths.config_root().join("runners")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("yml") {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                slugs.insert(stem.to_string());
            }
        }
    }

    slugs.insert("wine".into());
    slugs.insert("linux".into());

    slugs
        .into_iter()
        .filter(|slug| is_valid_runner_slug(slug))
        .collect()
}

/// O cache só vale se o formato, a versão do Lutris atual e o conjunto de
/// runners baterem. A ordem do JSON não importa: comparamos conjuntos ordenados.
fn cache_is_valid(
    cached: &SchemaResponse,
    lutris_version: Option<&str>,
    candidates: &[String],
) -> bool {
    if cached.schema_version != SCHEMA_VERSION {
        return false;
    }

    if let Some(current) = lutris_version {
        if cached.lutris_version.as_deref() != Some(current) {
            return false;
        }
    }

    let mut cached_slugs: Vec<&str> = cached.runners.iter().map(|r| r.slug.as_str()).collect();
    cached_slugs.sort_unstable();
    cached_slugs.dedup();
    let expected: Vec<&str> = candidates.iter().map(String::as_str).collect();
    cached_slugs == expected
}

/// Carrega do cache ou extrai com o extrator real.
pub fn load_or_extract(
    paths: &LutrisPaths,
    db_runners: &[String],
    force: bool,
    cache_path: &Path,
) -> SchemaResponse {
    load_with_extractor(paths, db_runners, force, cache_path, |candidates| {
        extract_schema(paths, candidates)
    })
}

/// Igual a [`load_or_extract`], mas com o extrator injetável (testes).
pub fn load_with_extractor(
    paths: &LutrisPaths,
    db_runners: &[String],
    force: bool,
    cache_path: &Path,
    extractor: impl FnOnce(&[String]) -> Result<SchemaResponse>,
) -> SchemaResponse {
    let candidates = schema_candidates(paths, db_runners);
    let lutris_version = LutrisCli::detect(paths).ok().and_then(|cli| cli.version());

    if !force {
        if let Ok(text) = std::fs::read_to_string(cache_path) {
            if let Ok(cached) = serde_json::from_str::<SchemaResponse>(&text) {
                if cache_is_valid(&cached, lutris_version.as_deref(), &candidates) {
                    return cached;
                }
            }
        }
    }

    match extractor(&candidates) {
        Ok(mut response) => {
            response.schema_version = SCHEMA_VERSION;
            response.generated_at = Utc::now().timestamp();
            response.degraded = false;
            response.reason = None;
            // A versão detectada pelo CLI é a fonte da verdade; assim o cache
            // não invalida se o JSON do Python trouxer outra versão.
            response.lutris_version = lutris_version.or(response.lutris_version);
            if let Ok(bytes) = serde_json::to_vec(&response) {
                // Falha ao gravar o cache não pode derrubar a extração.
                let _ = write_cache(cache_path, &bytes);
            }
            response
        }
        Err(error) => degraded_schema(&candidates, &error.to_string()),
    }
}

/// Resposta sem catálogo: a UI deixa de mostrar opções e oferece o YAML bruto.
pub fn degraded_schema(runners: &[String], reason: &str) -> SchemaResponse {
    SchemaResponse {
        schema_version: SCHEMA_VERSION,
        lutris_version: None,
        generated_at: Utc::now().timestamp(),
        degraded: true,
        reason: Some(reason.to_string()),
        system: Vec::new(),
        system_defaults: BTreeMap::new(),
        system_defaults_by_runner: BTreeMap::new(),
        runners: runners
            .iter()
            .map(|slug| RunnerSchema {
                slug: slug.clone(),
                label: slug.clone(),
                game: Vec::new(),
                runner: Vec::new(),
                error: Some(reason.to_string()),
            })
            .collect(),
    }
}

/// Executa o `schema.py` no Lutris nativo ou no Flatpak.
pub fn extract_schema(paths: &LutrisPaths, runners: &[String]) -> Result<SchemaResponse> {
    let cli = LutrisCli::detect(paths)?;

    let mut command = match &cli {
        LutrisCli::Native(_) => Command::new("python3"),
        LutrisCli::Flatpak => {
            let mut command = Command::new("flatpak");
            command.args(["run", "--command=python3", "net.lutris.Lutris"]);
            command
        }
    };

    command.arg("-I").arg("-c").arg(SCHEMA_PY).arg("--");
    for runner in runners {
        command.arg(runner);
    }
    crate::env::apply(&mut command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = command.spawn().map_err(|e| {
        LutrisError::Config(format!("não foi possível executar o catálogo: {e}"))
    })?;

    // Ler antes de esperar: o catálogo real passa do buffer do pipe.
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| LutrisError::Config("stdout do catálogo indisponível".into()))?;
    let reader = std::thread::spawn(move || {
        let mut buf = String::new();
        stdout.read_to_string(&mut buf).map(|_| buf)
    });

    let status = child
        .wait_timeout(EXTRACT_TIMEOUT)
        .map_err(|e| LutrisError::Config(format!("falha ao esperar o catálogo: {e}")))?;
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        // Não esperamos a thread: se um neto do Python segurar o pipe, o join
        // poderia passar do timeout. O kill fecha o stdout e ela termina sozinha.
        drop(reader);
        return Err(LutrisError::Config(format!(
            "extração do catálogo excedeu {} s",
            EXTRACT_TIMEOUT.as_secs()
        )));
    };

    let stdout = reader
        .join()
        .map_err(|_| LutrisError::Config("a leitura do catálogo travou".into()))?
        .map_err(|e| LutrisError::Config(format!("não foi possível ler o catálogo: {e}")))?;

    if !status.success() {
        return Err(LutrisError::Config(format!(
            "o script do catálogo saiu com {status}: {}",
            stdout.trim()
        )));
    }

    let mut response = parse_schema_json(&stdout)?;
    if response.lutris_version.is_none() {
        response.lutris_version = cli.version();
    }
    Ok(response)
}

/// Cache privado do Deck: temp no mesmo diretório, `0600`, fsync e rename.
fn write_cache(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let temp = path.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));

    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(bytes)?;
        // O umask pode reduzir o modo pedido no `open`.
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        file.sync_all()?;
    }

    if let Err(error) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }

    if let Some(parent) = path.parent() {
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }

    Ok(())
}
