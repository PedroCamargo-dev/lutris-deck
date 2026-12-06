use serde::{Deserialize, Serialize};

/// Estado de resolução do gênero de um jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GenreState {
    Known,
    NotFound,
    #[default]
    Missing,
}

/// Um jogo como o Lutris Deck o enxerga. Todos os caminhos já vêm absolutos.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub runner: Option<String>,
    pub platform: Option<String>,
    pub year: Option<i64>,
    pub directory: Option<String>,
    pub playtime_seconds: f64,
    pub last_played: Option<i64>,
    pub installed: bool,
    pub installed_at: Option<i64>,
    pub service: Option<String>,
    pub favorite: bool,
    pub cover_path: Option<String>,
    pub banner_path: Option<String>,
    pub config_path: Option<String>,
    pub cover_version: u64,
    pub banner_version: u64,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub genre_state: GenreState,
}

/// Totais das fileiras da Home, calculados **antes** de truncar os previews.
#[derive(Debug, Clone, Copy, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HomeCounts {
    pub continue_playing: usize,
    pub recent: usize,
    pub installed: usize,
    pub favorites: usize,
}

/// Agrupamentos da tela inicial.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HomeData {
    pub continue_playing: Vec<Game>,
    pub recent: Vec<Game>,
    pub installed: Vec<Game>,
    pub favorites: Vec<Game>,
    pub counts: HomeCounts,
    pub total: usize,
    pub installed_count: usize,
}

/// Estado do controle detectado pelo backend.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GamepadStatus {
    pub connected: bool,
    pub name: Option<String>,
    pub family: Option<String>,
}

/// Diagnóstico do ambiente exibido na tela "Sistema".
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInfo {
    pub lutris_version: Option<String>,
    pub lutris_binary: Option<String>,
    pub data_dir: String,
    pub config_dir: Option<String>,
    pub db_path: String,
    pub db_exists: bool,
    pub games_dir: Option<String>,
    pub runners_dir: Option<String>,
    pub coverart_dir: Option<String>,
    pub banners_dir: Option<String>,
    pub flatpak: bool,
    pub lutris_running: bool,
    pub game_count: usize,
    pub gamepad: GamepadStatus,
}

/// Registro de uma sessão de jogo (nosso journal, nunca o banco do Lutris).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub game_id: i64,
    pub game_name: String,
    pub started_at: i64,
    pub ended_at: i64,
    pub duration_ms: u64,
    pub exit_code: Option<i32>,
    pub log_path: Option<String>,
}

/// Tempo jogado registrado pelo Deck (soma do nosso journal).
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    pub total_ms: u64,
    pub count: u32,
    pub last: Option<SessionRecord>,
    /// Já aplicado no `pga.db`.
    pub synced_ms: u64,
    /// Ainda no journal, esperando sync.
    pub pending_ms: u64,
}
