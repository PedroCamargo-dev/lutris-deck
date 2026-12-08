mod deck_settings;
mod gamepad;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use base64::Engine as _;
use chrono::Utc;
use lutris_core::cli::LutrisCli;
use lutris_core::covers;
use lutris_core::db::Library;
use lutris_core::launch::{append_session, session_stats, sessions_path, spawn_script, terminate_group};
use lutris_core::model::{
    EnvironmentInfo, Game, GamepadStatus, HomeCounts, HomeData, SessionRecord, SessionStats,
};
use lutris_core::genres::{self, GenreProgress};
use lutris_core::paths::LutrisPaths;
use lutris_core::pcsx2;
use lutris_core::playtime::{self, PlaytimePreview, PlaytimeSyncResult};
use lutris_core::runners::{
    self, InstallHealth, Preflight, RunnerDone, RunnerDoneStatus, RunnerPhase, RunnerProgress,
    WineVersionInfo,
};
use lutris_core::schema::{self, SchemaResponse};
use lutris_core::settings::{
    ConfigApplyResult, ConfigChange, ConfigScope, ConfigView, JournalEntry, RawConfig,
    apply_changes, build_view, defaults_for, pick_defs, read_journal, read_layers, read_raw,
    resolve_target, save_raw, undo_last, with_config_lock,
};
use lutris_core::{LutrisError, Result};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone)]
struct RunningGame {
    game_id: i64,
    name: String,
    pid: u32,
    started_at: i64,
    log_path: PathBuf,
}

struct AppState {
    paths: Mutex<LutrisPaths>,
    running: Mutex<Option<RunningGame>>,
    schema: Mutex<Option<SchemaResponse>>,
    runners: RunnerState,
    genres: GenreRefreshState,
    gamepad: gamepad::GamepadState,
    stopped: AtomicBool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunnerTaskKind {
    Install,
    Remove,
}

struct RunnerTask {
    folder: String,
    cancel: Arc<AtomicBool>,
    kind: RunnerTaskKind,
    last_progress: Option<RunnerProgress>,
}

impl RunnerTask {
    fn label(&self) -> &'static str {
        match self.kind {
            RunnerTaskKind::Install => "preparando a instalação",
            RunnerTaskKind::Remove => "preparando a remoção",
        }
    }

    /// Progresso atual (ou um inicial) para a tela retomar ao voltar.
    fn snapshot(&self) -> RunnerProgress {
        self.last_progress.clone().unwrap_or_else(|| RunnerProgress {
            folder: self.folder.clone(),
            phase: RunnerPhase::Checking,
            downloaded: 0,
            total: 0,
            percent: 0.0,
            message: self.label().into(),
        })
    }
}

struct RunnerState {
    task: Mutex<Option<RunnerTask>>,
    last_done: Mutex<Option<RunnerDone>>,
}

impl Default for RunnerState {
    fn default() -> Self {
        Self {
            task: Mutex::new(None),
            last_done: Mutex::new(None),
        }
    }
}

/// Limpa o slot da task em todos os caminhos, inclusive nos `?` do interior.
struct RunnerSlotGuard<'a> {
    slot: &'a Mutex<Option<RunnerTask>>,
}

impl Drop for RunnerSlotGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.slot.lock() {
            *slot = None;
        }
    }
}

struct GenreTask {
    cancel: Arc<AtomicBool>,
    last_progress: Option<GenreProgress>,
}

struct GenreRefreshState {
    task: Mutex<Option<GenreTask>>,
}

impl Default for GenreRefreshState {
    fn default() -> Self {
        Self {
            task: Mutex::new(None),
        }
    }
}

struct GenreTaskGuard<'a> {
    slot: &'a Mutex<Option<GenreTask>>,
}

impl Drop for GenreTaskGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.slot.lock() {
            *slot = None;
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GenreDone {
    cancelled: bool,
    done: usize,
    message: Option<String>,
}

/// Checa-e-seta o slot sob o mesmo lock; install e remove são exclusivos.
fn claim_runner_task(
    state: &AppState,
    folder: &str,
    kind: RunnerTaskKind,
) -> Result<Arc<AtomicBool>> {
    let mut slot = state
        .runners
        .task
        .lock()
        .map_err(|_| LutrisError::RunnerBusy)?;
    if slot.is_some() {
        return Err(LutrisError::RunnerBusy);
    }
    let cancel = Arc::new(AtomicBool::new(false));
    let replaced = slot.replace(RunnerTask {
        folder: folder.to_owned(),
        cancel: cancel.clone(),
        kind,
        last_progress: None,
    });
    debug_assert!(replaced.is_none(), "slot de runner ocupado após checagem");
    Ok(cancel)
}

fn begin_runner_task<'a>(
    state: &'a AppState,
    folder: &str,
    kind: RunnerTaskKind,
) -> Result<RunnerSlotGuard<'a>> {
    let _cancel = claim_runner_task(state, folder, kind)?;
    Ok(RunnerSlotGuard {
        slot: &state.runners.task,
    })
}

/// Mantém o último progresso no estado, para `get_runner_task` ao voltar à tela.
fn store_runner_progress(app: &AppHandle, progress: &RunnerProgress) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut slot) = state.runners.task.lock() {
            if let Some(task) = slot.as_mut() {
                task.last_progress = Some(progress.clone());
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OtherRunner {
    slug: String,
    name: String,
    installed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunnerList {
    versions: Vec<WineVersionInfo>,
    others: Vec<OtherRunner>,
    api_error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchResponse {
    game_id: i64,
    pid: u32,
    log_path: String,
    script_path: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameRunningPayload {
    game_id: i64,
    name: String,
    pid: u32,
    log_path: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExitedPayload {
    game_id: i64,
    name: String,
    exit_code: Option<i32>,
    duration_ms: u64,
    log_path: String,
    crashed: bool,
    stopped: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunningInfo {
    game_id: i64,
    name: String,
    pid: u32,
}

fn environment(paths: &LutrisPaths, gamepad: GamepadStatus) -> EnvironmentInfo {
    let game_count = Library::open(paths.clone())
        .and_then(|library| library.count())
        .unwrap_or(0);

    EnvironmentInfo {
        lutris_version: None,
        lutris_binary: LutrisCli::detect(paths).ok().map(|cli| cli.display_name()),
        data_dir: paths.data_dir.to_string_lossy().into_owned(),
        config_dir: paths
            .config_dir
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        db_path: paths.db_path.to_string_lossy().into_owned(),
        db_exists: paths.db_exists(),
        games_dir: paths
            .games_dir
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        runners_dir: paths
            .runners_dir
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        coverart_dir: paths
            .coverart_dir
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        banners_dir: paths
            .banners_dir
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        flatpak: paths.flatpak,
        lutris_running: paths.lutris_running(),
        game_count,
        gamepad,
    }
}

#[tauri::command]
fn get_environment(state: State<'_, AppState>) -> EnvironmentInfo {
    let paths = state.paths.lock().unwrap().clone();
    let gamepad = state.gamepad.status.lock().unwrap().clone();
    environment(&paths, gamepad)
}

#[tauri::command]
fn reload_environment(state: State<'_, AppState>) -> EnvironmentInfo {
    let paths = LutrisPaths::discover();
    *state.paths.lock().unwrap() = paths.clone();
    let gamepad = state.gamepad.status.lock().unwrap().clone();
    environment(&paths, gamepad)
}

#[tauri::command]
fn get_lutris_version(state: State<'_, AppState>) -> Option<String> {
    let paths = state.paths.lock().unwrap().clone();
    LutrisCli::detect(&paths).ok().and_then(|cli| cli.version())
}

fn decorate_games(paths: &LutrisPaths, games: &mut [Game]) {
    let cache = genres::load_cache(paths);
    genres::decorate_games(games, &cache);
}

fn decorate_game(paths: &LutrisPaths, game: &mut Game) {
    let cache = genres::load_cache(paths);
    genres::decorate_game(game, &cache);
}

#[tauri::command]
fn list_games(state: State<'_, AppState>) -> Result<Vec<Game>> {
    let paths = state.paths.lock().unwrap().clone();
    let mut games = Library::open(paths.clone())?.games()?;
    decorate_games(&paths, &mut games);
    Ok(games)
}

#[tauri::command]
fn get_game(state: State<'_, AppState>, id: i64) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    let mut game = Library::open(paths.clone())?.game(id)?;
    decorate_game(&paths, &mut game);
    Ok(game)
}

/// Quantos jogos cada fileira da Home mostra por preview.
const HOME_TRACK_LIMIT: usize = 12;
/// Teto de instalados/favoritos na Home; os totais reais vão em `counts`.
const HOME_ROW_LIMIT: usize = 24;

/// Monta a Home a partir da lista completa, **sem** tocar no banco.
///
/// Os totais de instalados/favoritos são calculados antes do truncate para a UI
/// poder mostrar “24 de N” e abrir a Biblioteca completa. `installed_count`
/// continua sendo o total real de instalados.
fn home_from_games(games: Vec<Game>) -> HomeData {
    let total = games.len();

    let mut installed: Vec<Game> = games.iter().filter(|game| game.installed).cloned().collect();
    // Mais recém-instalado primeiro: o hero cai no jogo novo quando ainda não há
    // histórico de jogo, e a grade mostra o que acabou de entrar na biblioteca.
    installed.sort_by(|a, b| {
        b.installed_at
            .cmp(&a.installed_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let installed_count = installed.len();

    let mut continue_playing: Vec<Game> = installed
        .iter()
        .filter(|game| game.last_played.unwrap_or(0) > 0)
        .cloned()
        .collect();
    continue_playing.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    let continue_playing_count = continue_playing.len();
    continue_playing.truncate(HOME_TRACK_LIMIT);

    let mut recent = installed.clone();
    recent.sort_by(|a, b| {
        b.last_played
            .cmp(&a.last_played)
            .then_with(|| {
                b.playtime_seconds
                    .partial_cmp(&a.playtime_seconds)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    let recent_count = recent.len();
    recent.truncate(HOME_TRACK_LIMIT);

    let mut favorites = games
        .iter()
        .filter(|game| game.favorite)
        .cloned()
        .collect::<Vec<_>>();
    let favorites_count = favorites.len();
    favorites.truncate(HOME_ROW_LIMIT);

    installed.truncate(HOME_ROW_LIMIT);

    HomeData {
        counts: HomeCounts {
            continue_playing: continue_playing_count,
            recent: recent_count,
            installed: installed_count,
            favorites: favorites_count,
        },
        continue_playing,
        recent,
        installed,
        favorites,
        total,
        installed_count,
    }
}

#[tauri::command]
fn get_home(state: State<'_, AppState>) -> Result<HomeData> {
    let paths = state.paths.lock().unwrap().clone();
    let mut games = Library::open(paths.clone())?.games()?;
    decorate_games(&paths, &mut games);
    Ok(home_from_games(games))
}

fn store_genre_progress(app: &AppHandle, progress: &GenreProgress) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut slot) = state.genres.task.lock() {
            if let Some(task) = slot.as_mut() {
                task.last_progress = Some(progress.clone());
            }
        }
    }
}

#[tauri::command]
fn refresh_genres(
    app: AppHandle,
    state: State<'_, AppState>,
    only_installed: bool,
    force: bool,
) -> Result<()> {
    let paths = state.paths.lock().unwrap().clone();
    let games = Library::open(paths.clone())?.games()?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut slot = state
            .genres
            .task
            .lock()
            .map_err(|_| LutrisError::Config("estado de gêneros indisponível".into()))?;
        if slot.is_some() {
            return Err(LutrisError::Config(
                "já existe uma atualização de gêneros em andamento".into(),
            ));
        }
        *slot = Some(GenreTask {
            cancel: cancel.clone(),
            last_progress: None,
        });
    }

    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let app_state = handle.state::<AppState>();
        let guard = GenreTaskGuard {
            slot: &app_state.genres.task,
        };
        let result = genres::enrich_missing_with(
            &paths,
            &games,
            only_installed,
            force,
            &cancel,
            genres::fetch_genre,
            |progress| {
                store_genre_progress(&handle, &progress);
                let _ = handle.emit("genre-progress", progress);
            },
        );
        drop(guard);
        let (done, message) = match result {
            Ok(done) => (done, None),
            Err(error) => (0, Some(error.to_string())),
        };
        let _ = handle.emit(
            "genre-done",
            GenreDone {
                cancelled: cancel.load(Ordering::SeqCst),
                done,
                message,
            },
        );
    });
    Ok(())
}

#[tauri::command]
fn cancel_genre_refresh(state: State<'_, AppState>) -> Result<()> {
    let slot = state
        .genres
        .task
        .lock()
        .map_err(|_| LutrisError::Config("estado de gêneros indisponível".into()))?;
    if let Some(task) = slot.as_ref() {
        task.cancel.store(true, Ordering::SeqCst);
    }
    Ok(())
}

#[tauri::command]
fn get_genre_task(state: State<'_, AppState>) -> Option<GenreProgress> {
    state
        .genres
        .task
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().and_then(|task| task.last_progress.clone()))
}

#[tauri::command]
fn get_last_session() -> Option<SessionRecord> {
    let text = std::fs::read_to_string(sessions_path()).ok()?;
    text.lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .and_then(|line| serde_json::from_str(line).ok())
}

#[tauri::command]
fn get_session_stats(game_id: i64) -> Result<SessionStats> {
    session_stats(&sessions_path(), &playtime::ledger_path(), game_id)
}

#[tauri::command]
fn get_pcsx2_settings() -> Result<pcsx2::Pcsx2Settings> {
    let path = pcsx2::config_path();
    pcsx2::read_settings(&path, pcsx2::running())
}

#[tauri::command]
fn save_pcsx2_settings(
    changes: Vec<pcsx2::Pcsx2Change>,
) -> Result<pcsx2::Pcsx2Settings> {
    let path = pcsx2::config_path();
    let backup_dir = LutrisPaths::deck_data_dir().join("backups");
    pcsx2::save_settings(&path, &backup_dir, &changes, pcsx2::running())
}

#[tauri::command]
fn playtime_preview(state: State<'_, AppState>) -> Result<Vec<PlaytimePreview>> {
    let paths = state.paths.lock().unwrap().clone();
    playtime::preview(&paths, &sessions_path(), &playtime::ledger_path())
}

#[tauri::command]
fn sync_playtime(state: State<'_, AppState>) -> Result<PlaytimeSyncResult> {
    let paths = state.paths.lock().unwrap().clone();
    let game_running = state.running.lock().unwrap().is_some();
    let backup_dir = LutrisPaths::deck_data_dir().join("backups");
    playtime::sync(
        &paths,
        &sessions_path(),
        &playtime::ledger_path(),
        &backup_dir,
        game_running,
    )
}

#[tauri::command]
fn open_lutris_log() -> Result<()> {
    let mut candidates = Vec::new();
    if let Some(cache) = dirs::cache_dir() {
        candidates.push(cache.join("lutris/lutris.log"));
    }
    if let Some(data) = dirs::data_dir() {
        candidates.push(data.join("lutris/lutris.log"));
    }
    let Some(path) = candidates.into_iter().find(|path| path.is_file()) else {
        return Err(LutrisError::Config(
            "log do Lutris não encontrado; abra o Lutris uma vez para criá-lo".into(),
        ));
    };
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    lutris_core::cli::spawn_detached(command, "o log do Lutris")
}

#[tauri::command]
async fn search_lutris_games(query: String) -> Result<Vec<lutris_core::acquisition::LutrisSearchResult>> {
    tauri::async_runtime::spawn_blocking(move || {
        lutris_core::acquisition::search_lutris(&query)
    })
    .await
    .map_err(|error| LutrisError::Config(format!("busca do Lutris falhou: {error}")))?
}

#[tauri::command]
fn install_script(state: State<'_, AppState>, path: String) -> Result<()> {
    let paths = state.paths.lock().unwrap().clone();
    lutris_core::acquisition::install_script(&paths, std::path::Path::new(&path))
}

#[tauri::command]
fn install_windows_exe(
    state: State<'_, AppState>,
    input: lutris_core::acquisition::WindowsInstallerInput,
) -> Result<String> {
    let paths = state.paths.lock().unwrap().clone();
    let cache = LutrisPaths::deck_cache_dir().join("installers");
    let path = lutris_core::acquisition::install_windows_exe(&paths, &input, &cache)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
async fn import_roms(
    state: State<'_, AppState>,
    directory: String,
) -> Result<Vec<lutris_core::acquisition::RomImportResult>> {
    let paths = state.paths.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        lutris_core::acquisition::import_roms(&paths, std::path::Path::new(&directory))
    })
    .await
    .map_err(|error| LutrisError::Config(format!("importação de ROMs falhou: {error}")))?
}

#[tauri::command]
async fn add_local_game(
    state: State<'_, AppState>,
    input: lutris_core::acquisition::NewGameInput,
) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    let decorate_paths = paths.clone();
    let mut game = tauri::async_runtime::spawn_blocking(move || {
        lutris_core::acquisition::add_local_game(&paths, &input)
    })
    .await
    .map_err(|error| LutrisError::Config(format!("adição do jogo falhou: {error}")))??;
    decorate_game(&decorate_paths, &mut game);
    Ok(game)
}

#[tauri::command]
fn list_rom_platforms() -> Vec<lutris_core::roms::RomPlatform> {
    lutris_core::roms::rom_platforms().to_vec()
}

#[tauri::command]
fn inspect_rom(path: String) -> lutris_core::roms::RomInspection {
    lutris_core::roms::inspect_rom(Path::new(&path))
}

#[tauri::command]
async fn add_rom_game(
    state: State<'_, AppState>,
    input: lutris_core::acquisition::RomManualInput,
) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    let decorate_paths = paths.clone();
    let mut game = tauri::async_runtime::spawn_blocking(move || {
        lutris_core::acquisition::add_rom_game(&paths, &input)
    })
    .await
    .map_err(|error| LutrisError::Config(format!("adição da ROM falhou: {error}")))??;
    decorate_game(&decorate_paths, &mut game);
    Ok(game)
}

#[tauri::command]
fn set_cover(state: State<'_, AppState>, id: i64, source_path: String) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    let game = Library::open(paths.clone())?.game(id)?;
    let backup_dir = LutrisPaths::deck_data_dir().join("backups/coverart");
    covers::set_cover(
        &paths,
        &game.slug,
        std::path::Path::new(&source_path),
        &backup_dir,
    )?;
    let mut updated = Library::open(paths.clone())?.game(id)?;
    decorate_game(&paths, &mut updated);
    Ok(updated)
}

#[tauri::command]
fn igdb_status() -> lutris_core::igdb::IgdbStatus {
    lutris_core::igdb::status()
}

#[tauri::command]
fn save_igdb_credentials(
    client_id: String,
    client_secret: String,
) -> Result<lutris_core::igdb::IgdbStatus> {
    lutris_core::igdb::save(&lutris_core::igdb::IgdbCredentials {
        client_id,
        client_secret,
    })?;
    Ok(lutris_core::igdb::status())
}

#[tauri::command]
async fn get_igdb_details(
    state: State<'_, AppState>,
    id: i64,
) -> Result<lutris_core::igdb::IgdbDetails> {
    let paths = state.paths.lock().unwrap().clone();
    let game = Library::open(paths)?.game(id)?;
    let name = game.name;
    let year = game.year;
    let platform = game.platform;
    let slug = game.slug;
    let cache_dir = LutrisPaths::deck_cache_dir();
    tauri::async_runtime::spawn_blocking(move || {
        lutris_core::igdb::details(&name, year, platform.as_deref(), &slug, &cache_dir)
    })
    .await
    .map_err(|error| LutrisError::Process(format!("tarefa do IGDB falhou: {error}")))
}

#[tauri::command]
async fn fetch_igdb_banner(
    state: State<'_, AppState>,
    id: i64,
    url: Option<String>,
) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    let game = Library::open(paths.clone())?.game(id)?;
    let backup_dir = LutrisPaths::deck_data_dir().join("backups/banners");
    let paths_for_thread = paths.clone();
    let slug = game.slug.clone();
    let name = game.name.clone();
    let year = game.year;
    let platform = game.platform.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cache = LutrisPaths::deck_cache_dir();
        lutris_core::igdb::fetch_banner(
            &paths_for_thread,
            &cache,
            &slug,
            &name,
            year,
            platform.as_deref(),
            url.as_deref(),
            &backup_dir,
        )
    })
    .await
    .map_err(|error| LutrisError::Process(format!("tarefa do IGDB falhou: {error}")))??;
    Library::open(paths)?.game(id)
}

#[tauri::command]
async fn fetch_igdb_cover(state: State<'_, AppState>, id: i64) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    let game = Library::open(paths.clone())?.game(id)?;
    let backup_dir = LutrisPaths::deck_data_dir().join("backups/coverart");
    let paths_for_thread = paths.clone();
    let slug = game.slug.clone();
    let name = game.name.clone();
    let year = game.year;
    let platform = game.platform.clone();

    tauri::async_runtime::spawn_blocking(move || {
        lutris_core::igdb::fetch_cover(
            &paths_for_thread,
            &slug,
            &name,
            year,
            platform.as_deref(),
            &backup_dir,
        )
    })
    .await
    .map_err(|error| LutrisError::Process(format!("tarefa do IGDB falhou: {error}")))??;

    let mut updated = Library::open(paths.clone())?.game(id)?;
    decorate_game(&paths, &mut updated);
    Ok(updated)
}

#[tauri::command]
async fn launch_game(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<LaunchResponse> {
    let (paths, paused, already_running) = {
        let paths = state.paths.lock().unwrap().clone();
        let paused = state.gamepad.paused.clone();
        let already_running = state.running.lock().unwrap().is_some();
        (paths, paused, already_running)
    };

    if already_running {
        return Err(LutrisError::AlreadyRunning);
    }

    // O `lutris -b` é encaminhado para a instância já aberta (GApplication),
    // que escreve o script no CWD dela — não no nosso. Para o lançamento
    // supervisionado, exigimos o Lutris fechado e oferecemos "Abrir no Lutris".
    if paths.lutris_running() {
        return Err(LutrisError::LutrisRunning);
    }

    let game = Library::open(paths.clone())?.game(id)?;
    if !game.installed {
        return Err(LutrisError::NotInstalled(game.name));
    }

    let cli = LutrisCli::detect(&paths)?;
    let work = LutrisPaths::deck_cache_dir()
        .join("launch")
        .join(format!("{id}-{}", Utc::now().timestamp_millis()));
    let started_at = Utc::now().timestamp();
    let started_instant = Instant::now();

    let script = tauri::async_runtime::spawn_blocking(move || cli.generate_script(id, &work))
        .await
        .map_err(|error| LutrisError::Process(format!("falha ao gerar o script: {error}")))??;

    let log_path = LutrisPaths::deck_cache_dir()
        .join("logs")
        .join(format!("{id}-{}.log", Utc::now().timestamp_millis()));

    app.state::<AppState>()
        .stopped
        .store(false, Ordering::SeqCst);

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    paused.store(true, Ordering::SeqCst);

    let mut child = match spawn_script(&script, &log_path) {
        Ok(child) => child,
        Err(error) => {
            paused.store(false, Ordering::SeqCst);
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
            return Err(error);
        }
    };

    let pid = child.id();
    {
        let state = app.state::<AppState>();
        *state.running.lock().unwrap() = Some(RunningGame {
            game_id: id,
            name: game.name.clone(),
            pid,
            started_at,
            log_path: log_path.clone(),
        });
    }

    let _ = app.emit(
        "game://running",
        GameRunningPayload {
            game_id: id,
            name: game.name.clone(),
            pid,
            log_path: log_path.to_string_lossy().into_owned(),
        },
    );

    let app_handle = app.clone();
    let game_name = game.name.clone();
    let log_for_thread = log_path.clone();

    std::thread::Builder::new()
        .name("lutris-deck-game-supervisor".into())
        .spawn(move || {
            let status = child.wait();
            let exit_code = status.as_ref().ok().and_then(|status| status.code());
            let duration_ms = started_instant.elapsed().as_millis() as u64;
            let ended_at = Utc::now().timestamp();
            let stopped = app_handle
                .state::<AppState>()
                .stopped
                .load(Ordering::SeqCst);

            {
                let state = app_handle.state::<AppState>();
                *state.running.lock().unwrap() = None;
                state.gamepad.paused.store(false, Ordering::SeqCst);
            }

            let record = SessionRecord {
                game_id: id,
                game_name: game_name.clone(),
                started_at,
                ended_at,
                duration_ms,
                exit_code,
                log_path: Some(log_for_thread.to_string_lossy().into_owned()),
            };
            let _ = append_session(&sessions_path(), &record);

            if let Some(window) = app_handle.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }

            let _ = app_handle.emit(
                "game://exited",
                GameExitedPayload {
                    game_id: id,
                    name: game_name,
                    exit_code,
                    duration_ms,
                    log_path: log_for_thread.to_string_lossy().into_owned(),
                    crashed: !stopped && exit_code != Some(0),
                    stopped,
                },
            );
        })
        .map_err(|error| LutrisError::Process(format!("falha ao supervisionar o jogo: {error}")))?;

    Ok(LaunchResponse {
        game_id: id,
        pid,
        log_path: log_path.to_string_lossy().into_owned(),
        script_path: script.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
fn stop_game(state: State<'_, AppState>) -> Result<()> {
    state.stopped.store(true, Ordering::SeqCst);
    let running = state.running.lock().unwrap().clone();
    if let Some(game) = running {
        terminate_group(game.pid, Duration::from_secs(4))?;
    }
    Ok(())
}

#[tauri::command]
fn get_running_game(state: State<'_, AppState>) -> Option<RunningInfo> {
    state
        .running
        .lock()
        .unwrap()
        .as_ref()
        .map(|game| RunningInfo {
            game_id: game.game_id,
            name: game.name.clone(),
            pid: game.pid,
        })
}

#[tauri::command]
fn read_image(state: State<'_, AppState>, path: String) -> Result<String> {
    let paths = state.paths.lock().unwrap().clone();
    let path = PathBuf::from(&path);
    if !path.is_file() {
        return Err(LutrisError::InvalidPath(path.display().to_string()));
    }
    let allowed = paths
        .coverart_dir
        .as_ref()
        .is_some_and(|dir| path.starts_with(dir))
        || paths
            .banners_dir
            .as_ref()
            .is_some_and(|dir| path.starts_with(dir));
    if !allowed {
        return Err(LutrisError::InvalidPath(
            "imagem fora das pastas de capas/banners do Lutris".into(),
        ));
    }
    image_data_url(&path)
}

/// Lê uma imagem local e devolve um data URL pronto para o `<img>`.
fn image_data_url(path: &Path) -> Result<String> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mime = match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => {
            return Err(LutrisError::Config(
                "formato de imagem não suportado para leitura".into(),
            ));
        }
    };
    let bytes = std::fs::read(path)?;
    if bytes.len() > 25 * 1024 * 1024 {
        return Err(LutrisError::Config("imagem maior que 25 MB".into()));
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

#[tauri::command]
fn hide_deck(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn open_in_lutris(state: State<'_, AppState>) -> Result<()> {
    let paths = state.paths.lock().unwrap().clone();
    LutrisCli::detect(&paths)?.open_app()
}

#[tauri::command]
fn open_installer(state: State<'_, AppState>, slug: String) -> Result<()> {
    let paths = state.paths.lock().unwrap().clone();
    LutrisCli::detect(&paths)?.open_installer(&slug)
}

#[tauri::command]
fn open_path(path: String) -> Result<()> {
    let path = PathBuf::from(&path);
    if !path.exists() {
        return Err(LutrisError::InvalidPath(path.display().to_string()));
    }
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    lutris_core::env::apply(&mut command);
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| LutrisError::Process(format!("não foi possível abrir o caminho: {error}")))
}

// ---------------------------------------------------------------------------
// Runners: versões de Wine/Proton e runners delegados ao Lutris
// ---------------------------------------------------------------------------

const KNOWN_RUNNERS: &[(&str, &str)] = &[
    ("pcsx2", "PCSX2"),
    ("ppsspp", "PPSSPP"),
    ("rpcs3", "RPCS3"),
    ("shadps4", "ShadPS4"),
];

fn runner_dir_installed(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

fn display_runner_name(slug: &str) -> String {
    slug.split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lista os runners não-Wine: os conhecidos + pastas extras em `runners/`.
fn other_runners(paths: &LutrisPaths) -> Vec<OtherRunner> {
    let root = paths
        .runners_dir
        .clone()
        .unwrap_or_else(|| paths.data_dir.join("runners"));

    let mut others = KNOWN_RUNNERS
        .iter()
        .map(|(slug, name)| OtherRunner {
            slug: (*slug).to_owned(),
            name: (*name).to_owned(),
            installed: runner_dir_installed(&root.join(slug)),
        })
        .collect::<Vec<_>>();

    let mut seen = KNOWN_RUNNERS
        .iter()
        .map(|(slug, _)| (*slug).to_owned())
        .collect::<HashSet<_>>();
    seen.insert("wine".to_owned());

    if let Ok(entries) = std::fs::read_dir(&root) {
        let mut extras = entries
            .flatten()
            .filter_map(|entry| {
                if !entry.file_type().ok()?.is_dir() {
                    return None;
                }
                let slug = entry.file_name().to_string_lossy().into_owned();
                if slug.starts_with('.') || seen.contains(&slug) {
                    return None;
                }
                Some(OtherRunner {
                    installed: runner_dir_installed(&entry.path()),
                    name: display_runner_name(&slug),
                    slug,
                })
            })
            .collect::<Vec<_>>();
        extras.sort_by(|a, b| a.slug.cmp(&b.slug));
        others.extend(extras);
    }

    others
}

/// Mescla API + instalado + uso por jogo. Erro de API não derruba a lista local.
fn build_runner_list(paths: &LutrisPaths) -> RunnerList {
    let _ = runners::cleanup_orphans(&paths.wine_runners_dir(), SystemTime::now());

    let (api, api_error) = match runners::fetch_wine_versions() {
        Ok(versions) => (versions, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    let recommended = runners::recommended_index(&api);
    let installed = runners::installed_wine_versions(paths);
    let usage = runners::wine_version_usage(paths).unwrap_or_default();

    let mut versions = Vec::new();
    let mut seen = HashSet::new();

    for (index, item) in api.iter().enumerate() {
        let folder = runners::version_folder(&item.version, &item.architecture);
        if folder.is_empty() || !seen.insert(folder.clone()) {
            continue;
        }
        let local = installed.iter().find(|entry| entry.folder == folder);
        versions.push(WineVersionInfo {
            used_by: usage.by_folder.get(&folder).cloned().unwrap_or_default(),
            folder,
            version: item.version.clone(),
            architecture: item.architecture.clone(),
            url: Some(item.url.clone()),
            recommended: recommended == Some(index),
            installed: local.is_some_and(|entry| entry.health == InstallHealth::Complete),
            health: local.map(|entry| entry.health),
            path: local.map(|entry| entry.path.clone()),
            size_bytes: local.map(|entry| entry.size_bytes).unwrap_or(0),
            unspecified_users: Vec::new(),
        });
    }

    // Versões locais que não aparecem mais na API continuam visíveis/removíveis.
    let mut local_only = installed
        .iter()
        .filter(|entry| !seen.contains(&entry.folder))
        .collect::<Vec<_>>();
    local_only.sort_by(|a, b| a.folder.cmp(&b.folder));
    for entry in local_only {
        versions.push(WineVersionInfo {
            folder: entry.folder.clone(),
            version: entry.version.clone(),
            architecture: entry.architecture.clone(),
            url: None,
            recommended: false,
            installed: entry.health == InstallHealth::Complete,
            health: Some(entry.health),
            path: Some(entry.path.clone()),
            size_bytes: entry.size_bytes,
            used_by: usage.by_folder.get(&entry.folder).cloned().unwrap_or_default(),
            unspecified_users: Vec::new(),
        });
    }

    // O contrato carrega `unspecified_users` por versão, mas a tela mostra um
    // aviso único. Deixamos a lista num só carregador (recomendada ou primeira)
    // para não duplicar jogos se a UI agregar os cartões.
    let anchor = versions
        .iter()
        .position(|entry| entry.recommended)
        .or_else(|| (!versions.is_empty()).then_some(0));
    if let Some(index) = anchor {
        versions[index].unspecified_users = usage.unspecified;
    }

    RunnerList {
        versions,
        others: other_runners(paths),
        api_error,
    }
}

#[tauri::command]
async fn list_wine_versions(state: State<'_, AppState>) -> Result<RunnerList> {
    let paths = state.paths.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || build_runner_list(&paths))
        .await
        .map_err(|error| LutrisError::Process(format!("listagem de runners falhou: {error}")))
}

#[tauri::command]
async fn preflight_wine_install(state: State<'_, AppState>, url: String) -> Result<Preflight> {
    let paths = state.paths.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || runners::preflight_wine_install(&paths, &url))
        .await
        .map_err(|error| LutrisError::Process(format!("pré-voo do runner falhou: {error}")))?
}

#[tauri::command]
fn install_wine_version(
    app: AppHandle,
    state: State<'_, AppState>,
    folder: String,
    url: String,
) -> Result<()> {
    let paths = state.paths.lock().unwrap().clone();
    if paths.lutris_running() {
        return Err(LutrisError::RunnerLutrisRunning);
    }
    if state.running.lock().unwrap().is_some() {
        return Err(LutrisError::AlreadyRunning);
    }

    let cancel = claim_runner_task(&state, &folder, RunnerTaskKind::Install)?;
    let handle = app.clone();
    let task_folder = folder.clone();
    let progress_handle = handle.clone();

    // A task roda destacada: a UI acompanha por `runner-progress`/`runner-done`
    // e pode cancelar mesmo com o `invoke` já resolvido.
    let _task = tauri::async_runtime::spawn_blocking(move || {
        let app_state = handle.state::<AppState>();
        let guard = RunnerSlotGuard {
            slot: &app_state.runners.task,
        };

        let outcome = runners::install_wine_version(
            &paths,
            &task_folder,
            &url,
            |progress| {
                store_runner_progress(&progress_handle, &progress);
                let _ = progress_handle.emit("runner-progress", progress);
            },
            &cancel,
        );

        // Limpa o slot antes do evento final para `get_runner_task` já ver vazio.
        drop(guard);

        let done = match &outcome {
            Ok(()) => RunnerDone {
                folder: task_folder.clone(),
                status: RunnerDoneStatus::Success,
                message: "versão instalada e verificada".into(),
                finished_at: Utc::now().timestamp_millis(),
            },
            Err(error) if runners::is_cancellation(error) => RunnerDone {
                folder: task_folder.clone(),
                status: RunnerDoneStatus::Cancelled,
                message: "instalação cancelada; temporários removidos".into(),
                finished_at: Utc::now().timestamp_millis(),
            },
            Err(error) => RunnerDone {
                folder: task_folder.clone(),
                status: RunnerDoneStatus::Error,
                message: error.to_string(),
                finished_at: Utc::now().timestamp_millis(),
            },
        };
        if let Ok(mut slot) = app_state.runners.last_done.lock() {
            *slot = Some(done.clone());
        }
        let _ = handle.emit("runner-done", done);
    });

    Ok(())
}

#[tauri::command]
fn cancel_runner_install(state: State<'_, AppState>) -> Result<()> {
    let slot = state
        .runners
        .task
        .lock()
        .map_err(|_| LutrisError::RunnerBusy)?;
    if let Some(task) = slot.as_ref() {
        task.cancel.store(true, Ordering::SeqCst);
    }
    Ok(())
}

#[tauri::command]
fn get_runner_task(state: State<'_, AppState>) -> Option<RunnerProgress> {
    state
        .runners
        .task
        .lock()
        .ok()
        .and_then(|slot| {
            slot.as_ref()
                .filter(|task| task.kind == RunnerTaskKind::Install)
                .map(RunnerTask::snapshot)
        })
}

#[tauri::command]
fn take_runner_done(state: State<'_, AppState>) -> Option<RunnerDone> {
    state
        .runners
        .last_done
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
}

#[tauri::command]
fn remove_wine_version(state: State<'_, AppState>, folder: String) -> Result<()> {
    let paths = state.paths.lock().unwrap().clone();
    if paths.lutris_running() {
        return Err(LutrisError::RunnerLutrisRunning);
    }
    let game_running = state.running.lock().unwrap().is_some();
    if game_running {
        return Err(LutrisError::AlreadyRunning);
    }

    let _guard = begin_runner_task(&state, &folder, RunnerTaskKind::Remove)?;
    runners::remove_wine_version(&paths, &folder, game_running)
}

// ---------------------------------------------------------------------------
// Configuração (system.yml, runners e arquivo do jogo)
// ---------------------------------------------------------------------------

/// Runners citados no `pga.db`, usados para decidir o que o schema extrai.
fn db_runners(paths: &LutrisPaths) -> Vec<String> {
    Library::open(paths.clone())
        .and_then(|library| library.games())
        .map(|games| games.into_iter().filter_map(|game| game.runner).collect())
        .unwrap_or_default()
}

fn schema_cache_path() -> PathBuf {
    LutrisPaths::deck_cache_dir().join("lutris-schema.json")
}

fn journal_path() -> PathBuf {
    LutrisPaths::deck_data_dir().join("config-journal.jsonl")
}

fn config_backup_dir() -> PathBuf {
    LutrisPaths::deck_data_dir().join("backups/config")
}

fn config_lock_path() -> PathBuf {
    LutrisPaths::deck_cache_dir().join("config.lock")
}

/// Devolve o schema em cache, extraindo quando ainda não houver resposta.
///
/// O mutex é segurado durante a extração de propósito: chamadas concorrentes
/// não rodam o Python duas vezes nem recebem respostas diferentes. O cache em
/// memória também evita reler o JSON a cada troca de tela.
fn ensure_schema(app: &AppHandle, paths: &LutrisPaths, force: bool) -> SchemaResponse {
    let state = app.state::<AppState>();
    let mut cache = state.schema.lock().unwrap();
    if !force {
        if let Some(schema) = cache.as_ref() {
            return schema.clone();
        }
    }

    let schema = schema::load_or_extract(paths, &db_runners(paths), force, &schema_cache_path());
    *cache = Some(schema.clone());
    schema
}

/// Monta a `ConfigView` do escopo: schema, alvo, camadas, opções e defaults.
fn build_config_view(
    app: &AppHandle,
    paths: &LutrisPaths,
    scope: &ConfigScope,
) -> Result<ConfigView> {
    let schema = ensure_schema(app, paths, false);
    let target = resolve_target(paths, scope)?;
    let layers = read_layers(&target)?;
    let defs = pick_defs(&schema, target.level, target.runner.as_deref());
    let defaults = defaults_for(&schema, target.runner.as_deref());
    let mut view = build_view(&target, &defs, &defaults, &layers)?;
    view.degraded = schema.degraded;
    view.note = schema.reason.clone();
    Ok(view)
}

/// Recusa escrita enquanto o Lutris estiver aberto (ele reescreveria por cima).
fn write_guard(paths: &LutrisPaths) -> Result<()> {
    if paths.lutris_running() {
        Err(LutrisError::LutrisRunningConfig)
    } else {
        Ok(())
    }
}

/// Junta a entrada do journal à view recalculada depois da escrita.
///
/// A escrita (`apply_changes`/`save_raw`/`undo_last`) já gravou arquivo e
/// journal antes daqui. Se a remontagem da view falhar, não podemos devolver
/// `Err`: a UI trataria a gravação como falha mesmo com o arquivo salvo. Nesse
/// caso devolvemos uma view degradada com o hash real da entrada para o usuário
/// apenas recarregar.
fn config_result(
    app: &AppHandle,
    paths: &LutrisPaths,
    scope: &ConfigScope,
    entry: JournalEntry,
) -> Result<ConfigApplyResult> {
    let view = match build_config_view(app, paths, scope) {
        Ok(view) => view,
        Err(error) => ConfigView {
            scope: scope.clone(),
            target_path: entry.target_path.clone(),
            runner: match scope {
                ConfigScope::Runner { runner } => Some(runner.clone()),
                ConfigScope::System | ConfigScope::Game { .. } => None,
            },
            exists: true,
            hash: entry.result_hash.clone(),
            degraded: true,
            note: Some(format!(
                "A alteração foi gravada, mas a tela não pôde ser recalculada ({error}). Recarregue para ver os valores atualizados."
            )),
            groups: Vec::new(),
        },
    };
    Ok(ConfigApplyResult { entry, view })
}

#[tauri::command]
async fn get_config_schema(
    app: AppHandle,
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<SchemaResponse> {
    let paths = state.paths.lock().unwrap().clone();
    let force = force.unwrap_or(false);
    let handle = app.clone();
    let extraction =
        tauri::async_runtime::spawn_blocking(move || ensure_schema(&handle, &paths, force));

    match extraction.await {
        Ok(schema) => Ok(schema),
        Err(_) => Ok(schema::degraded_schema(&[], "tarefa do schema falhou")),
    }
}

#[tauri::command]
async fn get_config(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: ConfigScope,
) -> Result<ConfigView> {
    let paths = state.paths.lock().unwrap().clone();

    tauri::async_runtime::spawn_blocking(move || build_config_view(&app, &paths, &scope))
        .await
        .map_err(|error| LutrisError::Process(format!("tarefa da configuração falhou: {error}")))?
}

#[tauri::command]
fn apply_config_changes(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: ConfigScope,
    changes: Vec<ConfigChange>,
    expected_hash: String,
) -> Result<ConfigApplyResult> {
    let paths = state.paths.lock().unwrap().clone();
    let target = resolve_target(&paths, &scope)?;

    let entry = with_config_lock(&config_lock_path(), || {
        apply_changes(
            &target,
            &changes,
            &expected_hash,
            &journal_path(),
            &config_backup_dir(),
            || write_guard(&paths),
        )
    })?;

    config_result(&app, &paths, &scope, entry)
}

#[tauri::command]
fn get_raw_config(state: State<'_, AppState>, scope: ConfigScope) -> Result<RawConfig> {
    let paths = state.paths.lock().unwrap().clone();
    read_raw(&resolve_target(&paths, &scope)?)
}

#[tauri::command]
fn save_raw_config(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: ConfigScope,
    text: String,
    expected_hash: String,
) -> Result<ConfigApplyResult> {
    let paths = state.paths.lock().unwrap().clone();
    let target = resolve_target(&paths, &scope)?;

    let entry = with_config_lock(&config_lock_path(), || {
        save_raw(
            &target,
            &text,
            &expected_hash,
            &journal_path(),
            &config_backup_dir(),
            || write_guard(&paths),
        )
    })?;

    config_result(&app, &paths, &scope, entry)
}

#[tauri::command]
fn get_config_history(state: State<'_, AppState>, scope: ConfigScope) -> Result<Vec<JournalEntry>> {
    let paths = state.paths.lock().unwrap().clone();
    let target = resolve_target(&paths, &scope)?;
    read_journal(&journal_path(), &target.path.to_string_lossy())
}

#[tauri::command]
fn undo_last_config(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: ConfigScope,
) -> Result<ConfigApplyResult> {
    let paths = state.paths.lock().unwrap().clone();
    let target = resolve_target(&paths, &scope)?;
    let journal = journal_path();
    let backups = config_backup_dir();

    let entry = with_config_lock(&config_lock_path(), || {
        undo_last(&target, &journal, &backups, || write_guard(&paths))
    })?;

    config_result(&app, &paths, &scope, entry)
}

// ---------------------------------------------------------------------------
// Ajustes do Deck (mapeamento do controle e comportamento)
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_deck_settings() -> deck_settings::DeckSettings {
    deck_settings::load_deck_settings()
}

#[tauri::command]
fn save_deck_settings(
    state: State<'_, AppState>,
    settings: deck_settings::DeckSettings,
) -> Result<deck_settings::DeckSettings> {
    let saved = deck_settings::save_deck_settings(&settings)?;
    *state.gamepad.mapping.write().unwrap() = saved.controller.clone();
    Ok(saved)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let paths = LutrisPaths::discover();
            let gamepad = gamepad::GamepadState::new();

            app.manage(AppState {
                paths: Mutex::new(paths),
                running: Mutex::new(None),
                schema: Mutex::new(None),
                runners: RunnerState::default(),
                genres: GenreRefreshState::default(),
                gamepad: gamepad.clone(),
                stopped: AtomicBool::new(false),
            });

            gamepad::start(app.handle().clone(), gamepad);

            let fullscreen = std::env::var("LUTRIS_DECK_FULLSCREEN")
                .map(|value| value != "0")
                .unwrap_or(!cfg!(debug_assertions));
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_fullscreen(fullscreen);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_environment,
            reload_environment,
            get_lutris_version,
            list_games,
            get_game,
            get_home,
            get_last_session,
            get_session_stats,
            playtime_preview,
            sync_playtime,
            get_pcsx2_settings,
            save_pcsx2_settings,
            set_cover,
            add_local_game,
            add_rom_game,
            list_rom_platforms,
            inspect_rom,
            igdb_status,
            get_igdb_details,
            save_igdb_credentials,
            fetch_igdb_banner,
            fetch_igdb_cover,
            launch_game,
            stop_game,
            get_running_game,
            read_image,
            hide_deck,
            open_in_lutris,
            open_installer,
            open_lutris_log,
            search_lutris_games,
            install_script,
            install_windows_exe,
            import_roms,
            open_path,
            list_wine_versions,
            preflight_wine_install,
            install_wine_version,
            cancel_runner_install,
            get_runner_task,
            take_runner_done,
            remove_wine_version,
            refresh_genres,
            cancel_genre_refresh,
            get_genre_task,
            get_config_schema,
            get_config,
            apply_config_changes,
            get_raw_config,
            save_raw_config,
            get_config_history,
            undo_last_config,
            get_deck_settings,
            save_deck_settings,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Lutris Deck");
}

#[cfg(test)]
mod tests {
    use super::{home_from_games, image_data_url};
    use lutris_core::model::Game;

    fn sample_game(id: i64, last_played: Option<i64>) -> Game {
        Game {
            id,
            name: format!("Jogo {id:02}"),
            slug: format!("jogo-{id}"),
            runner: Some("wine".into()),
            platform: Some("Windows".into()),
            year: Some(2020),
            directory: None,
            playtime_seconds: id as f64 * 60.0,
            last_played,
            installed: true,
            installed_at: Some(1_700_000_000 + id),
            service: None,
            favorite: true,
            cover_path: None,
            banner_path: None,
            config_path: None,
            cover_version: 0,
            banner_version: 0,
            genres: Vec::new(),
            genre_state: lutris_core::model::GenreState::Missing,
        }
    }

    #[test]
    fn home_caps_rows_and_keeps_real_counts() {
        let games = (1..=30)
            .map(|id| sample_game(id, Some(1_700_000_000 + id * 10)))
            .collect::<Vec<_>>();

        let home = home_from_games(games);

        assert_eq!(home.installed.len(), 24);
        assert_eq!(home.favorites.len(), 24);
        assert_eq!(home.counts.installed, 30);
        assert_eq!(home.counts.favorites, 30);
        assert_eq!(home.installed_count, 30);
        assert_eq!(home.total, 30);
        assert_eq!(home.counts.continue_playing, 30);
        assert_eq!(home.counts.recent, 30);
        assert_eq!(home.continue_playing.len(), 12);
        assert_eq!(home.recent.len(), 12);
    }

    #[test]
    fn reads_jpeg_as_data_url() {
        let dir = std::env::temp_dir().join("lutris-deck-cover-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cover.jpg");
        std::fs::write(&file, [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]).unwrap();

        let url = image_data_url(&file).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
        assert!(url.len() > "data:image/jpeg;base64,".len());

        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn rejects_unknown_extension() {
        let dir = std::env::temp_dir().join("lutris-deck-cover-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cover.txt");
        std::fs::write(&file, b"nope").unwrap();

        assert!(image_data_url(&file).is_err());
        let _ = std::fs::remove_file(&file);
    }
}
