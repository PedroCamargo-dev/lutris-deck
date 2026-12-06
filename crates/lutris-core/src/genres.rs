use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{LutrisError, Result};
use crate::model::{Game, GenreState};
use crate::paths::LutrisPaths;

const CACHE_VERSION: u32 = 1;
const SUCCESS_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;
const NOT_FOUND_TTL_SECONDS: i64 = 24 * 60 * 60;
const REQUEST_SPACING: Duration = Duration::from_millis(300);
const CANCEL_SLICE: Duration = Duration::from_millis(50);
const FILE_MODE: u32 = 0o600;
const USER_AGENT: &str = concat!("Lutris Deck/", env!("CARGO_PKG_VERSION"));

/// Resultado de consultar um slug no lutris.net.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenreFetch {
    Found(Vec<String>),
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GenreEntry {
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub fetched_at: i64,
    #[serde(default)]
    pub not_found: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenreCache {
    pub version: u32,
    #[serde(default)]
    pub games: HashMap<String, GenreEntry>,
}

impl Default for GenreCache {
    fn default() -> Self {
        Self {
            version: CACHE_VERSION,
            games: HashMap::new(),
        }
    }
}

/// Progresso de enriquecimento emitido pela casca Tauri.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GenreProgress {
    pub done: usize,
    pub total: usize,
    pub slug: String,
}

/// Contagens usadas pelo banner da Biblioteca.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenreCounts {
    pub with_genres: usize,
    pub not_found: usize,
    pub pending: usize,
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

fn cache_path() -> PathBuf {
    LutrisPaths::deck_cache_dir().join("genres.json")
}

/// Caminho da cache exposto para logs/diagnóstico.
pub fn cache_file() -> PathBuf {
    cache_path()
}

pub fn load_cache(_paths: &LutrisPaths) -> GenreCache {
    load_cache_at(&cache_path())
}

pub fn save_cache(_paths: &LutrisPaths, cache: &GenreCache) -> Result<()> {
    save_cache_at(&cache_path(), cache)
}

#[doc(hidden)]
pub fn load_cache_at(path: &Path) -> GenreCache {
    let Ok(bytes) = fs::read(path) else {
        return GenreCache::default();
    };
    let Ok(cache) = serde_json::from_slice::<GenreCache>(&bytes) else {
        return GenreCache::default();
    };
    if cache.version != CACHE_VERSION {
        return GenreCache::default();
    }
    cache
}

#[doc(hidden)]
pub fn save_cache_at(path: &Path, cache: &GenreCache) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(cache)
        .map_err(|error| LutrisError::Config(format!("falha ao serializar gêneros: {error}")))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let temp = path.with_file_name(format!(
        ".genres.json.tmp.{}.{stamp}",
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .open(&temp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    file.set_permissions(fs::Permissions::from_mode(FILE_MODE))?;
    drop(file);
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error.into());
    }
    if let Some(parent) = path.parent() {
        fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}

/// Consulta o detalhe de um jogo no lutris.net.
pub fn fetch_genre(slug: &str) -> Result<GenreFetch> {
    if slug.is_empty()
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(LutrisError::Config(format!("slug inválido: {slug}")));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .https_only(true)
        .build();
    let url = format!("https://lutris.net/api/games/{slug}");
    let response = match agent.get(&url).set("User-Agent", USER_AGENT).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(404, _)) => return Ok(GenreFetch::NotFound),
        Err(ureq::Error::Status(code, _)) => {
            return Err(LutrisError::Config(format!(
                "o lutris.net respondeu {code} para {slug}"
            )));
        }
        Err(error) => {
            return Err(LutrisError::Config(format!(
                "não foi possível consultar o lutris.net: {error}"
            )));
        }
    };
    let body = response
        .into_string()
        .map_err(|error| LutrisError::Config(format!("resposta inválida do lutris.net: {error}")))?;
    parse_genre_body(&body)
}

#[doc(hidden)]
pub fn parse_genre_body(body: &str) -> Result<GenreFetch> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|error| LutrisError::Config(format!("JSON inválido de gêneros: {error}")))?;
    let mut genres = Vec::new();
    if let Some(list) = value.get("genres") {
        let Some(list) = list.as_array() else {
            return Err(LutrisError::Config(
                "o campo genres não é uma lista".into(),
            ));
        };
        for item in list {
            if let Some(name) = item.get("name").and_then(|name| name.as_str()) {
                genres.push(name.to_string());
            } else if let Some(name) = item.as_str() {
                genres.push(name.to_string());
            }
        }
    }
    genres.sort_by_key(|genre| genre.to_lowercase());
    genres.dedup();
    Ok(GenreFetch::Found(genres))
}

/// Aplica o cache a um jogo. Entradas vencidas continuam valendo até atualizar.
pub fn decorate_game(game: &mut Game, cache: &GenreCache) {
    match cache.games.get(&game.slug) {
        Some(entry) if entry.not_found => {
            game.genres.clear();
            game.genre_state = GenreState::NotFound;
        }
        Some(entry) => {
            game.genres = entry.genres.clone();
            game.genre_state = GenreState::Known;
        }
        None => {
            game.genres.clear();
            game.genre_state = GenreState::Missing;
        }
    }
}

pub fn decorate_games(games: &mut [Game], cache: &GenreCache) {
    for game in games {
        decorate_game(game, cache);
    }
}

pub fn genre_counts(games: &[Game]) -> GenreCounts {
    let mut counts = GenreCounts {
        with_genres: 0,
        not_found: 0,
        pending: 0,
    };
    for game in games {
        match game.genre_state {
            GenreState::Known if !game.genres.is_empty() => counts.with_genres += 1,
            GenreState::Known => {}
            GenreState::NotFound => counts.not_found += 1,
            GenreState::Missing => counts.pending += 1,
        }
    }
    counts
}

fn needs_refresh(entry: Option<&GenreEntry>, force: bool, now: i64) -> bool {
    if force {
        return true;
    }
    let Some(entry) = entry else {
        return true;
    };
    let ttl = if entry.not_found {
        NOT_FOUND_TTL_SECONDS
    } else {
        SUCCESS_TTL_SECONDS
    };
    now.saturating_sub(entry.fetched_at) >= ttl
}

fn cancel_requested(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Relaxed)
}

fn wait_or_cancel(cancel: &AtomicBool, duration: Duration) -> bool {
    let mut waited = Duration::ZERO;
    while waited < duration {
        if cancel_requested(cancel) {
            return true;
        }
        let slice = CANCEL_SLICE.min(duration - waited);
        std::thread::sleep(slice);
        waited += slice;
    }
    cancel_requested(cancel)
}

/// Enriquecimento testável: `fetch` é injetado para evitar rede nos testes.
#[allow(clippy::too_many_arguments)]
pub fn enrich_missing_with<F>(
    _paths: &LutrisPaths,
    games: &[Game],
    only_installed: bool,
    force: bool,
    cancel: &AtomicBool,
    fetch: F,
    progress: impl FnMut(GenreProgress),
) -> Result<usize>
where
    F: FnMut(&str) -> Result<GenreFetch>,
{
    enrich_missing_at(&cache_path(), games, only_installed, force, cancel, fetch, progress)
}

/// Variante testável com cache explícita.
#[allow(clippy::too_many_arguments)]
pub fn enrich_missing_at<F>(
    cache_path: &Path,
    games: &[Game],
    only_installed: bool,
    force: bool,
    cancel: &AtomicBool,
    mut fetch: F,
    progress: impl FnMut(GenreProgress),
) -> Result<usize>
where
    F: FnMut(&str) -> Result<GenreFetch>,
{
    let mut cache = load_cache_at(cache_path);
    let now = now_seconds();
    let mut targets = games
        .iter()
        .filter(|game| !only_installed || game.installed)
        .map(|game| game.slug.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .filter(|slug| needs_refresh(cache.games.get(slug), force, now))
        .collect::<Vec<_>>();
    targets.sort();

    let total = targets.len();
    let mut done = 0;
    let mut progress = progress;
    for slug in targets {
        if cancel_requested(cancel) {
            break;
        }
        match fetch(&slug) {
            Ok(GenreFetch::Found(genres)) => {
                cache.games.insert(
                    slug.clone(),
                    GenreEntry {
                        genres,
                        fetched_at: now_seconds(),
                        not_found: false,
                    },
                );
                save_cache_at(cache_path, &cache)?;
                done += 1;
            }
            Ok(GenreFetch::NotFound) => {
                cache.games.insert(
                    slug.clone(),
                    GenreEntry {
                        genres: Vec::new(),
                        fetched_at: now_seconds(),
                        not_found: true,
                    },
                );
                save_cache_at(cache_path, &cache)?;
                done += 1;
            }
            Err(_) => {
                // Falha de rede/429/5xx não é cacheada; segue para o próximo.
            }
        }
        progress(GenreProgress {
            done,
            total,
            slug: slug.clone(),
        });
        if wait_or_cancel(cancel, REQUEST_SPACING) {
            break;
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn entry(genres: &[&str], fetched_at: i64, not_found: bool) -> GenreEntry {
        GenreEntry {
            genres: genres.iter().map(|genre| (*genre).to_string()).collect(),
            fetched_at,
            not_found,
        }
    }

    #[test]
    fn cache_round_trip_and_version_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("genres.json");
        let mut cache = GenreCache::default();
        cache
            .games
            .insert("celeste".into(), entry(&["Platformer"], 1, false));
        save_cache_at(&path, &cache).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let loaded = load_cache_at(&path);
        assert_eq!(loaded.games["celeste"].genres, vec!["Platformer"]);

        std::fs::write(&path, r#"{"version":99,"games":{}}"#).unwrap();
        assert!(load_cache_at(&path).games.is_empty());
    }

    #[test]
    fn parses_both_genre_shapes_and_rejects_invalid_json() {
        assert_eq!(
            parse_genre_body(r#"{"genres":[{"name":"Action"},{"name":"RPG"}]}"#).unwrap(),
            GenreFetch::Found(vec!["Action".into(), "RPG".into()])
        );
        assert_eq!(
            parse_genre_body(r#"{"genres":["Platformer"]}"#).unwrap(),
            GenreFetch::Found(vec!["Platformer".into()])
        );
        assert!(parse_genre_body("not json").is_err());
    }

    #[test]
    fn decorates_known_not_found_and_missing() {
        let mut game = test_game("celeste", true);
        let mut cache = GenreCache::default();
        cache
            .games
            .insert("celeste".into(), entry(&["Platformer"], 1, false));
        decorate_game(&mut game, &cache);
        assert_eq!(game.genre_state, GenreState::Known);
        assert_eq!(game.genres, vec!["Platformer"]);

        cache
            .games
            .insert("celeste".into(), entry(&[], 1, true));
        decorate_game(&mut game, &cache);
        assert_eq!(game.genre_state, GenreState::NotFound);
        assert!(game.genres.is_empty());

        let mut missing = test_game("other", true);
        decorate_game(&mut missing, &GenreCache::default());
        assert_eq!(missing.genre_state, GenreState::Missing);
    }

    #[test]
    fn counts_only_games_with_genres_as_known() {
        let mut a = test_game("a", true);
        a.genre_state = GenreState::Known;
        a.genres = vec!["Action".into()];
        let mut b = test_game("b", true);
        b.genre_state = GenreState::Known;
        let mut c = test_game("c", true);
        c.genre_state = GenreState::NotFound;
        let d = test_game("d", true);
        let counts = genre_counts(&[a, b, c, d]);
        assert_eq!(counts.with_genres, 1);
        assert_eq!(counts.not_found, 1);
        assert_eq!(counts.pending, 1);
    }

    #[test]
    fn refresh_skips_fresh_entries_unless_forced() {
        let now = now_seconds();
        assert!(!needs_refresh(Some(&entry(&["Action"], now, false)), false, now));
        assert!(needs_refresh(
            Some(&entry(&["Action"], now - SUCCESS_TTL_SECONDS, false)),
            false,
            now
        ));
        assert!(needs_refresh(Some(&entry(&["Action"], now, false)), true, now));
        assert!(needs_refresh(None, false, now));
    }

    #[test]
    fn enrichment_updates_cache_and_honors_flags() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("genres.json");
        let installed = test_game("installed", true);
        let uninstalled = test_game("uninstalled", false);
        let cancel = AtomicBool::new(false);
        let mut fetched = Vec::new();
        let done = enrich_missing_at(
            &cache_path,
            &[installed, uninstalled],
            true,
            false,
            &cancel,
            |slug| {
                fetched.push(slug.to_string());
                Ok(GenreFetch::Found(vec!["Action".into()]))
            },
            |_| {},
        )
        .unwrap();
        assert_eq!(done, 1);
        assert_eq!(fetched, vec!["installed"]);
        let cache = load_cache_at(&cache_path);
        assert_eq!(cache.games["installed"].genres, vec!["Action"]);
        assert!(!cache.games.contains_key("uninstalled"));

        // force re-busca mesmo com cache fresco
        fetched.clear();
        let done = enrich_missing_at(
            &cache_path,
            &[test_game("installed", true)],
            true,
            true,
            &cancel,
            |slug| {
                fetched.push(slug.to_string());
                Ok(GenreFetch::NotFound)
            },
            |_| {},
        )
        .unwrap();
        assert_eq!(done, 1);
        assert_eq!(fetched, vec!["installed"]);
        assert!(load_cache_at(&cache_path).games["installed"].not_found);
    }

    #[test]
    fn enrichment_stops_on_cancel() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("genres.json");
        let cancel = AtomicBool::new(true);
        let done = enrich_missing_at(
            &cache_path,
            &[test_game("a", true)],
            true,
            false,
            &cancel,
            |_| panic!("não deveria buscar com cancelamento"),
            |_| {},
        )
        .unwrap();
        assert_eq!(done, 0);
    }

    fn test_game(slug: &str, installed: bool) -> Game {
        Game {
            id: 1,
            name: slug.into(),
            slug: slug.into(),
            runner: Some("linux".into()),
            platform: None,
            year: None,
            directory: None,
            playtime_seconds: 0.0,
            last_played: None,
            installed,
            installed_at: None,
            service: None,
            favorite: false,
            cover_path: None,
            banner_path: None,
            config_path: None,
            cover_version: 0,
            banner_version: 0,
            genres: Vec::new(),
            genre_state: GenreState::Missing,
        }
    }
}
