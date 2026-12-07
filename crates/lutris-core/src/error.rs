use std::io;

use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type Result<T> = std::result::Result<T, LutrisError>;

/// Erros que a UI precisa distinguir e traduzir em uma ação de recuperação.
#[derive(Debug, thiserror::Error)]
pub enum LutrisError {
    #[error("O Lutris não foi encontrado neste sistema.")]
    LutrisNotFound,

    #[error("O banco de dados do Lutris não existe em {0}.")]
    DatabaseMissing(String),

    #[error("Não foi possível abrir o banco do Lutris: {0}")]
    Database(String),

    #[error("O banco do Lutris está em uso ou bloqueado. Feche o Lutris e tente novamente.")]
    DatabaseLocked(String),

    #[error("Não foi possível gerar o script de lançamento: {0}")]
    LaunchScript(String),

    #[error("O jogo {0} não foi encontrado na biblioteca.")]
    GameNotFound(i64),

    #[error("O jogo \"{0}\" não está instalado. Instale pelo Lutris antes de jogar.")]
    NotInstalled(String),

    #[error("Já existe um jogo em execução. Feche-o antes de abrir outro.")]
    AlreadyRunning,

    #[error("O Lutris está aberto. Feche-o para o Deck lançar e voltar sozinho, ou use \"Abrir no Lutris\".")]
    LutrisRunning,

    #[error("Não foi possível executar o processo: {0}")]
    Process(String),

    #[error("Falha ao manipular configuração: {0}")]
    Config(String),

    #[error("O arquivo de configuração mudou fora do Deck. Recarregue antes de salvar.")]
    ConfigStale,

    #[error("O alvo da configuração é um link simbólico; o Deck não substitui o link.")]
    ConfigSymlink,

    #[error("Outra instância do Deck está gravando configuração. Tente de novo.")]
    ConfigLocked,

    #[error("Configuração não encontrada: {0}")]
    ConfigNotFound(String),

    #[error("Catálogo de opções indisponível: {0}. Use o YAML bruto.")]
    SchemaUnavailable(String),

    #[error("O Lutris está aberto. Feche-o para editar a configuração.")]
    LutrisRunningConfig,

    #[error("Outra operação de runner está em andamento. Aguarde terminar.")]
    RunnerBusy,

    #[error("O Lutris está aberto. Feche-o para gerenciar runners.")]
    RunnerLutrisRunning,

    #[error("Espaço insuficiente para instalar o runner: precisa de {needed} bytes, há {free}.")]
    RunnerDiskFull { needed: u64, free: u64 },

    #[error("Não foi possível mover o runner para a lixeira: {0}")]
    RunnerTrash(String),

    #[error("O arquivo do runner é inválido: {0}")]
    RunnerArchive(String),

    #[error("A versão de runner não foi encontrada: {0}")]
    RunnerNotFound(String),

    #[error("Caminho inválido: {0}")]
    InvalidPath(String),

    #[error("Falha de I/O: {0}")]
    Io(#[from] io::Error),

    #[error("Falha do SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("YAML inválido: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("O Lutris está aberto. Feche-o para sincronizar o tempo jogado.")]
    PlaytimeLutrisRunning,

    #[error("Há um jogo rodando. Feche-o antes de sincronizar o tempo jogado.")]
    PlaytimeGameRunning,

    #[error("O banco {0} está em modo WAL; a sincronização entre bancos não seria atômica.")]
    PlaytimeJournalModeUnsupported(String),

    #[error("Feche o PCSX2 para alterar os gráficos.")]
    Pcsx2Running,

    #[error("O PCSX2.ini não foi encontrado em {0}. Abra o PCSX2 uma vez para criá-lo.")]
    Pcsx2ConfigMissing(String),
}

impl LutrisError {
    /// Código estável para a UI decidir o estado vazio/erro.
    pub fn code(&self) -> &'static str {
        match self {
            Self::LutrisNotFound => "lutris_not_found",
            Self::DatabaseMissing(_) => "database_missing",
            Self::Database(_) => "database_error",
            Self::DatabaseLocked(_) => "database_locked",
            Self::LaunchScript(_) => "launch_script_failed",
            Self::GameNotFound(_) => "game_not_found",
            Self::NotInstalled(_) => "not_installed",
            Self::AlreadyRunning => "already_running",
            Self::LutrisRunning => "lutris_running",
            Self::Process(_) => "process_error",
            Self::Config(_) => "config_error",
            Self::ConfigStale => "config_stale",
            Self::ConfigSymlink => "config_symlink",
            Self::ConfigLocked => "config_locked",
            Self::ConfigNotFound(_) => "config_not_found",
            Self::SchemaUnavailable(_) => "schema_unavailable",
            Self::LutrisRunningConfig => "lutris_running_config",
            Self::RunnerBusy => "runner_busy",
            Self::RunnerLutrisRunning => "runner_lutris_running",
            Self::RunnerDiskFull { .. } => "runner_disk_full",
            Self::RunnerTrash(_) => "runner_trash_failed",
            Self::RunnerArchive(_) => "runner_archive_invalid",
            Self::RunnerNotFound(_) => "runner_not_found",
            Self::InvalidPath(_) => "invalid_path",
            Self::Io(_) => "io_error",
            Self::Sqlite(_) => "sqlite_error",
            Self::Yaml(_) => "yaml_error",
            Self::PlaytimeLutrisRunning => "playtime_lutris_running",
            Self::PlaytimeGameRunning => "playtime_game_running",
            Self::PlaytimeJournalModeUnsupported(_) => "playtime_journal_mode_unsupported",
            Self::Pcsx2Running => "pcsx2_running",
            Self::Pcsx2ConfigMissing(_) => "pcsx2_config_missing",
        }
    }
}

impl Serialize for LutrisError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("LutrisError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}
