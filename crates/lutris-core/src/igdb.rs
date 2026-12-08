use std::collections::HashSet;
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
    name: Option<String>,
    first_release_date: Option<i64>,
    cover: Option<IgdbCover>,
    platforms: Option<Vec<IgdbPlatform>>,
}

#[derive(Debug, Deserialize)]
struct IgdbCover {
    url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct IgdbPlatform {
    name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IgdbDetailsState {
    Found,
    NotFound,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbDetails {
    pub state: IgdbDetailsState,
    pub igdb_id: Option<i64>,
    pub summary: Option<String>,
    pub rating: Option<f64>,
    pub aggregated_rating: Option<f64>,
    pub release_year: Option<i64>,
    pub artwork: Option<String>,
    pub screenshots: Vec<String>,
}

impl IgdbDetails {
    fn unavailable() -> Self {
        Self {
            state: IgdbDetailsState::Unavailable,
            igdb_id: None,
            summary: None,
            rating: None,
            aggregated_rating: None,
            release_year: None,
            artwork: None,
            screenshots: Vec::new(),
        }
    }

    fn not_found() -> Self {
        Self {
            state: IgdbDetailsState::NotFound,
            ..Self::unavailable()
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct IgdbImage {
    url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct IgdbDetailsGame {
    id: i64,
    name: Option<String>,
    summary: Option<String>,
    rating: Option<f64>,
    aggregated_rating: Option<f64>,
    first_release_date: Option<i64>,
    artworks: Option<Vec<IgdbImage>>,
    screenshots: Option<Vec<IgdbImage>>,
    platforms: Option<Vec<IgdbPlatform>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedDetails {
    version: u32,
    fetched_at: i64,
    details: IgdbDetails,
}

const DETAILS_CACHE_VERSION: u32 = 2;
const DETAILS_TTL_SECONDS: i64 = 30 * 24 * 60 * 60;
const DETAILS_NOT_FOUND_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;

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

pub fn find_cover(
    credentials: &IgdbCredentials,
    name: &str,
    year: Option<i64>,
    platform: Option<&str>,
) -> Result<String> {
    let body = format!(
        "search \"{}\"; fields name,cover.url,first_release_date,platforms.name; limit 20;",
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

    let mut best: Option<(f64, String)> = None;
    for game in games {
        let Some(cover) = game.cover.and_then(|cover| cover.url) else {
            continue;
        };
        let similarity = token_similarity(name, game.name.as_deref().unwrap_or(""));
        if similarity < 0.6 {
            continue;
        }
        let release_year = game
            .first_release_date
            .map(|stamp| 1970 + stamp / 31_556_952);
        let year_bonus = match (year, release_year) {
            (Some(wanted), Some(found)) if wanted == found => 2.0,
            (Some(_), Some(_)) => continue,
            _ => 0.0,
        };
        let score =
            similarity * 2.0 + year_bonus + platform_bonus(platform, game.platforms.as_deref());
        if best.as_ref().map_or(true, |(current, _)| score > *current) {
            best = Some((score, cover));
        }
    }

    let cover = best
        .map(|(_, cover)| cover)
        .ok_or_else(|| LutrisError::Config(format!("IGDB não encontrou capa para \"{name}\".")))?;
    Ok(normalize_cover_url(&cover))
}

pub fn details(
    name: &str,
    year: Option<i64>,
    platform: Option<&str>,
    slug: &str,
    cache_dir: &Path,
) -> IgdbDetails {
    let Some((credentials, _)) = discover() else {
        return IgdbDetails::unavailable();
    };
    let cache = details_cache_path(cache_dir, slug);
    let now = now();
    if let Some(cached) = read_details_cache(&cache) {
        if cached.version == DETAILS_CACHE_VERSION {
            let ttl = if cached.details.state == IgdbDetailsState::NotFound {
                DETAILS_NOT_FOUND_TTL_SECONDS
            } else {
                DETAILS_TTL_SECONDS
            };
            if now.saturating_sub(cached.fetched_at) < ttl {
                return cached.details;
            }
        }
    }

    match fetch_details(&credentials, name, year, platform) {
        Ok(Some(details)) => {
            write_details_cache(&cache, &details);
            details
        }
        Ok(None) => {
            let details = IgdbDetails::not_found();
            write_details_cache(&cache, &details);
            details
        }
        Err(_) => IgdbDetails::unavailable(),
    }
}

fn fetch_details(
    credentials: &IgdbCredentials,
    name: &str,
    year: Option<i64>,
    platform: Option<&str>,
) -> Result<Option<IgdbDetails>> {
    let body = format!(
        "search \"{}\"; fields name,summary,rating,aggregated_rating,first_release_date,artworks.url,screenshots.url,platforms.name; limit 30;",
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
    let games: Vec<IgdbDetailsGame> = response
        .into_json()
        .map_err(|error| LutrisError::Config(format!("resposta inválida do IGDB: {error}")))?;
    Ok(pick_details(games, name, year, platform))
}

fn pick_details(
    games: Vec<IgdbDetailsGame>,
    name: &str,
    year: Option<i64>,
    platform: Option<&str>,
) -> Option<IgdbDetails> {
    let mut best: Option<(f64, IgdbDetailsGame)> = None;
    for game in games {
        let similarity = token_similarity(name, game.name.as_deref().unwrap_or(""));
        if similarity < 0.6 {
            continue;
        }
        let release_year = game
            .first_release_date
            .map(|stamp| 1970 + stamp / 31_556_952);
        let series_bonus = match (year, release_year) {
            (Some(wanted), Some(found)) if wanted == found => 0.2,
            (Some(_), Some(_)) => continue,
            (Some(_), None) => -0.1,
            _ => 0.0,
        };
        let score = similarity
            + series_bonus
            + platform_bonus(platform, game.platforms.as_deref()) * 0.3;
        if best.as_ref().map_or(true, |(current, _)| score > *current) {
            best = Some((score, game));
        }
    }
    let (_, game) = best?;
    let screenshots = game
        .screenshots
        .unwrap_or_default()
        .into_iter()
        .filter_map(|image| image.url)
        .take(3)
        .map(|url| normalize_image_url(&url))
        .collect();
    let artwork = game
        .artworks
        .unwrap_or_default()
        .into_iter()
        .find_map(|image| image.url)
        .map(|url| normalize_image_url(&url));
    Some(IgdbDetails {
        state: IgdbDetailsState::Found,
        igdb_id: Some(game.id),
        summary: game.summary,
        rating: game.rating,
        aggregated_rating: game.aggregated_rating,
        release_year: game
            .first_release_date
            .map(|stamp| 1970 + stamp / 31_556_952),
        artwork,
        screenshots,
    })
}

fn platform_bonus(platform: Option<&str>, platforms: Option<&[IgdbPlatform]>) -> f64 {
    let (Some(wanted), Some(platforms)) = (platform, platforms) else {
        return 0.0;
    };
    let wanted = wanted.trim().to_lowercase();
    if wanted.is_empty() || platforms.is_empty() {
        return 0.0;
    }
    let matched = platforms
        .iter()
        .filter_map(|platform| platform.name.as_deref())
        .any(|name| {
            let name = name.to_lowercase();
            !name.is_empty() && (name.contains(&wanted) || wanted.contains(&name))
        });
    if matched { 3.0 } else { -1.0 }
}

fn token_similarity(left: &str, right: &str) -> f64 {
    let left = name_tokens(left);
    let right = name_tokens(right);
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    if left == right {
        return 1.0;
    }
    let intersection = left.intersection(&right).count() as f64;
    let union = left.union(&right).count() as f64;
    intersection / union
}

fn name_tokens(value: &str) -> HashSet<String> {
    value
        .to_lowercase()
        .chars()
        .map(|character| match character {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .map(|character| {
            if character.is_alphanumeric() {
                character
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .map(|token| token.to_string())
        .collect()
}

fn normalize_image_url(url: &str) -> String {
    let url = if url.starts_with("//") {
        format!("https:{url}")
    } else {
        url.to_string()
    };
    url.replace("/t_thumb/", "/t_1080p/")
        .replace("/t_screenshot_med/", "/t_1080p/")
        .replace("/t_screenshot_big/", "/t_1080p/")
}

fn details_cache_path(cache_dir: &Path, slug: &str) -> PathBuf {
    let safe = slug
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    cache_dir.join("igdb/details").join(format!("{safe}.json"))
}

fn read_details_cache(path: &Path) -> Option<CachedDetails> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_details_cache(path: &Path, details: &IgdbDetails) {
    let Some(parent) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let cached = CachedDetails {
        version: DETAILS_CACHE_VERSION,
        fetched_at: now(),
        details: details.clone(),
    };
    let Ok(bytes) = serde_json::to_vec_pretty(&cached) else {
        return;
    };
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    if std::fs::write(&temp, bytes).is_err() {
        return;
    }
    let _ = std::fs::set_permissions(&temp, std::os::unix::fs::PermissionsExt::from_mode(0o600));
    let _ = std::fs::rename(&temp, path);
}

pub fn fetch_cover(
    paths: &LutrisPaths,
    slug: &str,
    name: &str,
    year: Option<i64>,
    platform: Option<&str>,
    backup_dir: &Path,
) -> Result<PathBuf> {
    let (credentials, _) = discover().ok_or_else(|| {
        LutrisError::Config(
            "IGDB não configurado. Abra Sistema → IGDB e informe Client ID/Secret do Twitch."
                .into(),
        )
    })?;
    let url = find_cover(&credentials, name, year, platform)?;
    let bytes = download_image(&url, "a capa")?;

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

/// Baixa uma arte larga do IGDB (artwork ou screenshot) e a salva como banner
/// do Lutris, com backup do banner anterior.
pub fn fetch_banner(
    paths: &LutrisPaths,
    cache_dir: &Path,
    slug: &str,
    name: &str,
    year: Option<i64>,
    platform: Option<&str>,
    source_url: Option<&str>,
    backup_dir: &Path,
) -> Result<PathBuf> {
    let url = match source_url {
        Some(url) => {
            if !url.starts_with("https://images.igdb.com/igdb/image/upload/") {
                return Err(LutrisError::Config("URL de arte do IGDB inválida.".into()));
            }
            url.to_string()
        }
        None => {
            let details = details(name, year, platform, slug, cache_dir);
            match details.state {
                IgdbDetailsState::Unavailable => {
                    return Err(LutrisError::Config(
                        "O IGDB está indisponível; confira as credenciais em Sistema.".into(),
                    ));
                }
                IgdbDetailsState::NotFound => {
                    return Err(LutrisError::Config(
                        "O IGDB não encontrou arte para este jogo.".into(),
                    ));
                }
                IgdbDetailsState::Found => {}
            }
            details
                .artwork
                .or_else(|| details.screenshots.first().cloned())
                .ok_or_else(|| LutrisError::Config("O IGDB não tem arte para este jogo.".into()))?
        }
    };
    let bytes = download_image(&url, "a arte")?;

    let temp = std::env::temp_dir().join(format!(
        "lutris-deck-banner-{}-{}.jpg",
        std::process::id(),
        now()
    ));
    std::fs::write(&temp, &bytes)?;
    let result = covers::set_banner(paths, slug, &temp, backup_dir);
    let _ = std::fs::remove_file(&temp);
    result
}

fn download_image(url: &str, subject: &str) -> Result<Vec<u8>> {
    let response = ureq::get(url).call().map_err(|error| {
        LutrisError::Config(format!(
            "não foi possível baixar {subject} do IGDB: {error}"
        ))
    })?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|error| LutrisError::Config(format!("falha ao ler a imagem do IGDB: {error}")))?;
    if bytes.len() > 25 * 1024 * 1024 {
        return Err(LutrisError::Config(format!(
            "{subject} do IGDB maior que 25 MB"
        )));
    }
    Ok(bytes)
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

    fn details_game(id: i64, name: &str, year: i64) -> IgdbDetailsGame {
        IgdbDetailsGame {
            id,
            name: Some(name.into()),
            summary: Some("Resumo".into()),
            rating: Some(80.0),
            aggregated_rating: None,
            first_release_date: Some((year - 1970) * 31_556_952),
            artworks: Some(vec![IgdbImage {
                url: Some("//images.igdb.com/igdb/image/upload/t_thumb/art.jpg".into()),
            }]),
            screenshots: Some(vec![IgdbImage {
                url: Some("//images.igdb.com/igdb/image/upload/t_screenshot_med/shot.jpg".into()),
            }]),
            platforms: None,
        }
    }

    fn on_platform(mut game: IgdbDetailsGame, platform: &str) -> IgdbDetailsGame {
        game.platforms = Some(vec![IgdbPlatform {
            name: Some(platform.into()),
        }]);
        game
    }

    #[test]
    fn details_match_year_and_name_and_normalize_images() {
        let picked = pick_details(
            vec![
                details_game(1, "God of War II", 2007),
                details_game(2, "God of War", 2005),
            ],
            "God Of War",
            Some(2005),
            None,
        )
        .unwrap();
        assert_eq!(picked.igdb_id, Some(2));
        assert_eq!(
            picked.artwork.as_deref(),
            Some("https://images.igdb.com/igdb/image/upload/t_1080p/art.jpg")
        );
        assert_eq!(
            picked.screenshots,
            vec!["https://images.igdb.com/igdb/image/upload/t_1080p/shot.jpg"]
        );
    }

    #[test]
    fn details_reject_wrong_year_and_low_similarity() {
        let picked = pick_details(
            vec![details_game(1, "God of War II", 2007)],
            "God Of War",
            Some(2005),
            None,
        );
        assert!(picked.is_none());
        assert!(token_similarity("Celeste", "Hollow Knight") < 0.6);
        assert!(token_similarity("God Of War", "God of War") > 0.99);
    }

    #[test]
    fn details_use_platform_when_year_is_unknown() {
        let games = vec![
            on_platform(details_game(1, "God of War", 2018), "PC (Microsoft Windows)"),
            on_platform(details_game(2, "God of War", 2005), "PlayStation 2"),
        ];
        let pc = pick_details(games.clone(), "God Of War", None, Some("Windows")).unwrap();
        assert_eq!(pc.igdb_id, Some(1));
        let ps2 = pick_details(games, "God Of War", None, Some("Sony PlayStation 2")).unwrap();
        assert_eq!(ps2.igdb_id, Some(2));
    }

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
