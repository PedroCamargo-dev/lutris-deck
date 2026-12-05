use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::covers;
use crate::error::{LutrisError, Result};
use crate::paths::LutrisPaths;

/// Credenciais do IGDB. O IGDB usa OAuth da Twitch; o usuário cria um app em
/// dev.twitch.tv/console/apps e informa Client ID/Secret.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct IgdbCredentials {
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IgdbStatus {
    pub configured: bool,
    pub source: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    expires_in: Option<i64>,
    message: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedToken {
    access_token: String,
    expires_at: i64,
    #[serde(default)]
    client_id: String,
}

#[derive(Debug, Deserialize)]
struct IgdbGame {
    #[allow(dead_code)]
    name: Option<String>,
    first_release_date: Option<i64>,
    cover: Option<IgdbCover>,
}

#[derive(Debug, Deserialize)]
struct IgdbCover {
    url: Option<String>,
}

pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("lutris-deck")
        .join("igdb.json")
}

/// O arquivo do app vence; variáveis de ambiente são fallback de desenvolvimento.
pub fn discover() -> Option<(IgdbCredentials, &'static str)> {
    if let Ok(text) = std::fs::read_to_string(config_path()) {
        if let Ok(credentials) = serde_json::from_str::<IgdbCredentials>(&text) {
            if !credentials.client_id.trim().is_empty()
                && !credentials.client_secret.trim().is_empty()
            {
                return Some((credentials, "arquivo"));
            }
        }
    }

    let client_id = std::env::var("IGDB_CLIENT_ID").ok()?;
    let client_secret = std::env::var("IGDB_CLIENT_SECRET").ok()?;
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        return None;
    }
    Some((
        IgdbCredentials {
            client_id,
            client_secret,
        },
        "ambiente",
    ))
}

pub fn status() -> IgdbStatus {
    match discover() {
        Some((_, source)) => IgdbStatus {
            configured: true,
            source: Some(source.to_string()),
        },
        None => IgdbStatus {
            configured: false,
            source: None,
        },
    }
}

pub fn save(credentials: &IgdbCredentials) -> Result<()> {
    if credentials.client_id.trim().is_empty() || credentials.client_secret.trim().is_empty() {
        return Err(LutrisError::Config(
            "preencha Client ID e Client Secret do IGDB".into(),
        ));
    }

    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_vec_pretty(credentials).map_err(|error| {
        LutrisError::Config(format!(
            "não foi possível serializar as credenciais: {error}"
        ))
    })?;
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(&content)?;
        file.sync_all()?;
    }
    if let Err(error) = std::fs::rename(&temp, &path) {
        let _ = std::fs::remove_file(&temp);
        return Err(error.into());
    }
    Ok(())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn token_cache_path() -> PathBuf {
    LutrisPaths::deck_cache_dir().join("igdb-token.json")
}

fn clear_token_cache() {
    let _ = std::fs::remove_file(token_cache_path());
}

fn token(credentials: &IgdbCredentials) -> Result<String> {
    let cache_path = token_cache_path();
    if let Ok(text) = std::fs::read_to_string(&cache_path) {
        if let Ok(cache) = serde_json::from_str::<CachedToken>(&text) {
            if cache.expires_at > now() + 60
                && cache.client_id == credentials.client_id
                && !cache.access_token.is_empty()
            {
                return Ok(cache.access_token);
            }
        }
    }

    let url = format!(
        "https://id.twitch.tv/oauth2/token?client_id={}&client_secret={}&grant_type=client_credentials",
        url_encode(&credentials.client_id),
        url_encode(&credentials.client_secret)
    );
    let response = ureq::post(&url).call().map_err(|error| {
        LutrisError::Config(format!(
            "Twitch recusou as credenciais do IGDB: {}",
            redact_secret(&error.to_string(), &credentials.client_secret)
        ))
    })?;
    let parsed: TokenResponse = response
        .into_json()
        .map_err(|error| LutrisError::Config(format!("resposta inválida do Twitch: {error}")))?;
    let access_token = parsed.access_token.ok_or_else(|| {
        LutrisError::Config(
            parsed
                .message
                .unwrap_or_else(|| "Twitch não devolveu access_token".into()),
        )
    })?;

    let cache = CachedToken {
        access_token: access_token.clone(),
        expires_at: now() + parsed.expires_in.unwrap_or(3600),
        client_id: credentials.client_id.clone(),
    };
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_vec(&cache) {
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&cache_path)
        {
            let _ = file.write_all(&text);
        }
    }
    Ok(access_token)
}

pub fn find_cover(credentials: &IgdbCredentials, name: &str, year: Option<i64>) -> Result<String> {
    let body = format!(
        "search \"{}\"; fields name,cover.url,first_release_date; limit 10;",
        escape_query(name)
    );
    let access_token = token(credentials)?;
    let request = |access_token: &str| {
        ureq::post("https://api.igdb.com/v4/games")
            .set("Client-ID", &credentials.client_id)
            .set("Authorization", &format!("Bearer {access_token}"))
            .set("Accept", "application/json")
            .send_string(&body)
    };
    let response = match request(&access_token) {
        Ok(response) => response,
        // Um token em cache pode ter sido revogado/rotacionado no Twitch:
        // descarta o cache e tenta uma única vez com um token novo.
        Err(ureq::Error::Status(401, _)) => {
            clear_token_cache();
            let fresh = token(credentials)?;
            request(&fresh)
                .map_err(|error| LutrisError::Config(format!("IGDB recusou a busca: {error}")))?
        }
        Err(error) => {
            return Err(LutrisError::Config(format!(
                "IGDB recusou a busca: {error}"
            )));
        }
    };
    let games: Vec<IgdbGame> = response
        .into_json()
        .map_err(|error| LutrisError::Config(format!("resposta inválida do IGDB: {error}")))?;

    let mut best: Option<(i32, String)> = None;
    for game in games {
        let Some(cover) = game.cover.and_then(|cover| cover.url) else {
            continue;
        };
        let release_year = game
            .first_release_date
            .map(|stamp| 1970 + stamp / 31_556_952);
        let score = match (year, release_year) {
            (Some(wanted), Some(found)) if wanted == found => 2,
            (Some(_), Some(_)) => 0,
            _ => 1,
        };
        if best.as_ref().map_or(true, |(current, _)| score > *current) {
            best = Some((score, cover));
        }
    }

    let cover = best
        .map(|(_, cover)| cover)
        .ok_or_else(|| LutrisError::Config(format!("IGDB não encontrou capa para \"{name}\".")))?;
    Ok(normalize_cover_url(&cover))
}

pub fn fetch_cover(
    paths: &LutrisPaths,
    slug: &str,
    name: &str,
    year: Option<i64>,
    backup_dir: &Path,
) -> Result<PathBuf> {
    let (credentials, _) = discover().ok_or_else(|| {
        LutrisError::Config(
            "IGDB não configurado. Abra Sistema → IGDB e informe Client ID/Secret do Twitch."
                .into(),
        )
    })?;
    let url = find_cover(&credentials, name, year)?;
    let response = ureq::get(&url).call().map_err(|error| {
        LutrisError::Config(format!("não foi possível baixar a capa do IGDB: {error}"))
    })?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|error| LutrisError::Config(format!("falha ao ler a imagem do IGDB: {error}")))?;
    if bytes.len() > 25 * 1024 * 1024 {
        return Err(LutrisError::Config("capa do IGDB maior que 25 MB".into()));
    }

    let temp = std::env::temp_dir().join(format!(
        "lutris-deck-igdb-{}-{}.jpg",
        std::process::id(),
        now()
    ));
    std::fs::write(&temp, &bytes)?;
    let result = covers::set_cover(paths, slug, &temp, backup_dir);
    let _ = std::fs::remove_file(&temp);
    result
}

fn normalize_cover_url(url: &str) -> String {
    let url = if url.starts_with("//") {
        format!("https:{url}")
    } else {
        url.to_string()
    };
    url.replace("/t_thumb/", "/t_cover_big_2x/")
        .replace("/t_cover_small/", "/t_cover_big_2x/")
        .replace("/t_cover_small_2x/", "/t_cover_big_2x/")
}

fn escape_query(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Remove o segredo de mensagens de erro (a URL do OAuth o carrega na query).
fn redact_secret(message: &str, secret: &str) -> String {
    if secret.is_empty() {
        return message.to_string();
    }
    message
        .replace(secret, "<redacted>")
        .replace(&url_encode(secret), "<redacted>")
}

fn url_encode(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        let character = byte as char;
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '~') {
            output.push(character);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_igdb_cover_urls() {
        assert_eq!(
            normalize_cover_url("//images.igdb.com/igdb/image/upload/t_thumb/abc.jpg"),
            "https://images.igdb.com/igdb/image/upload/t_cover_big_2x/abc.jpg"
        );
    }

    #[test]
    fn escapes_quotes_in_search() {
        assert_eq!(escape_query("A \"Game\""), "A \\\"Game\\\"");
    }

    #[test]
    fn encodes_oauth_values() {
        assert_eq!(url_encode("a b+c"), "a%20b%2Bc");
    }

    #[test]
    fn redacts_secret_from_errors() {
        let message = "GET https://id.twitch.tv/oauth2/token?client_secret=s3cr3t failed";
        assert!(!redact_secret(message, "s3cr3t").contains("s3cr3t"));
    }
}
