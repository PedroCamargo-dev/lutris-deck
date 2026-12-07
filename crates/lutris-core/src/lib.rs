//! Núcleo do Lutris Deck.
//!
//! Este crate é a única camada que fala com o Lutris. A UI (React) nunca lê
//! arquivos nem executa processos diretamente: tudo passa por aqui.
//!
//! Regras de ouro:
//! - O `pga.db` é aberto **somente leitura**.
//! - Escritas em YAML só acontecem com backup + escrita atômica + validação.
//! - O lançamento usa o script autocontido gerado por `lutris -b <id>`,
//!   para que o processo real do jogo possa ser supervisionado sem o cliente.

pub mod cli;
pub mod config;
pub mod covers;
pub mod db;
pub mod db_write;
pub mod env;
pub mod error;
pub mod acquisition;
pub mod genres;
pub mod igdb;
pub mod launch;
pub mod model;
pub mod paths;
pub mod pcsx2;
pub mod playtime;
pub mod roms;
pub mod runners;
pub mod schema;
pub mod settings;

pub use error::{LutrisError, Result};
pub use model::{
    EnvironmentInfo, Game, GamepadStatus, GenreState, HomeCounts, HomeData, SessionRecord,
    SessionStats,
};
