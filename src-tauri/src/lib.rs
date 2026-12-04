mod gamepad;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine as _;
use chrono::Utc;
use lutris_core::cli::LutrisCli;
use lutris_core::covers;
use lutris_core::db::Library;
use lutris_core::launch::{append_session, session_stats, sessions_path, spawn_script, terminate_group};
use lutris_core::model::{EnvironmentInfo, Game, GamepadStatus, HomeData, SessionRecord, SessionStats};
use lutris_core::paths::LutrisPaths;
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
    gamepad: gamepad::GamepadState,
    stopped: AtomicBool,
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

#[tauri::command]
fn list_games(state: State<'_, AppState>) -> Result<Vec<Game>> {
    let paths = state.paths.lock().unwrap().clone();
    Library::open(paths)?.games()
}

#[tauri::command]
fn get_game(state: State<'_, AppState>, id: i64) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    Library::open(paths)?.game(id)
}

#[tauri::command]
fn get_home(state: State<'_, AppState>) -> Result<HomeData> {
    let paths = state.paths.lock().unwrap().clone();
    let games = Library::open(paths)?.games()?;

    let mut installed: Vec<Game> = games.iter().filter(|game| game.installed).cloned().collect();
    // Mais recém-instalado primeiro: o hero cai no jogo novo quando ainda não há
    // histórico de jogo, e a grade mostra o que acabou de entrar na biblioteca.
    installed.sort_by(|a, b| {
        b.installed_at
            .cmp(&a.installed_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut continue_playing: Vec<Game> = installed
        .iter()
        .filter(|game| game.last_played.unwrap_or(0) > 0)
        .cloned()
        .collect();
    continue_playing.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    continue_playing.truncate(12);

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
    recent.truncate(12);

    let favorites = games
        .iter()
        .filter(|game| game.favorite)
        .cloned()
        .collect::<Vec<_>>();

    Ok(HomeData {
        continue_playing,
        recent,
        installed: installed.clone(),
        favorites,
        total: games.len(),
        installed_count: installed.len(),
    })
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
    session_stats(&sessions_path(), game_id)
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
    Library::open(paths)?.game(id)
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
async fn fetch_igdb_cover(state: State<'_, AppState>, id: i64) -> Result<Game> {
    let paths = state.paths.lock().unwrap().clone();
    let game = Library::open(paths.clone())?.game(id)?;
    let backup_dir = LutrisPaths::deck_data_dir().join("backups/coverart");
    let paths_for_thread = paths.clone();
    let slug = game.slug.clone();
    let name = game.name.clone();
    let year = game.year;

    tauri::async_runtime::spawn_blocking(move || {
        lutris_core::igdb::fetch_cover(&paths_for_thread, &slug, &name, year, &backup_dir)
    })
    .await
    .map_err(|error| LutrisError::Process(format!("tarefa do IGDB falhou: {error}")))??;

    Library::open(paths)?.game(id)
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
            set_cover,
            igdb_status,
            save_igdb_credentials,
            fetch_igdb_cover,
            launch_game,
            stop_game,
            get_running_game,
            read_image,
            hide_deck,
            open_in_lutris,
            open_installer,
            open_path,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Lutris Deck");
}

#[cfg(test)]
mod tests {
    use super::image_data_url;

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
