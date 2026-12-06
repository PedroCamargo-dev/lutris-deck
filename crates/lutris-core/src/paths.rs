use std::path::{Path, PathBuf};

/// Todos os caminhos relevantes do Lutris, já resolvidos para este sistema.
///
/// O Lutris 0.5.22 faz exatamente isto em `settings.py`:
/// `CONFIG_DIR = XDG_CONFIG_HOME/lutris`; se a pasta não existir, ele usa
/// `DATA_DIR`. Por isso o Deck espelha a mesma regra em vez de assumir
/// `~/.config/lutris`.
#[derive(Debug, Clone)]
pub struct LutrisPaths {
    pub data_dir: PathBuf,
    pub config_dir: Option<PathBuf>,
    pub db_path: PathBuf,
    pub games_dir: Option<PathBuf>,
    pub runners_dir: Option<PathBuf>,
    pub coverart_dir: Option<PathBuf>,
    pub banners_dir: Option<PathBuf>,
    pub system_yml: Option<PathBuf>,
    pub flatpak: bool,
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn xdg(env: &str, fallback: PathBuf) -> PathBuf {
    std::env::var_os(env)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(fallback)
}

fn first_existing(paths: &[PathBuf]) -> Option<PathBuf> {
    paths.iter().find(|p| p.exists()).cloned()
}

fn first_with_db(paths: &[PathBuf]) -> Option<PathBuf> {
    paths
        .iter()
        .find(|p| p.join("pga.db").exists())
        .cloned()
        .or_else(|| first_existing(paths))
}

impl LutrisPaths {
    /// Descobre o Lutris nativo, o do Fedora (config no data dir) ou o Flatpak.
    /// Nunca falha: devolve o melhor palpite para a UI poder mostrar um estado
    /// de erro útil em vez de uma tela em branco.
    pub fn discover() -> Self {
        let home = home();

        let data_candidates = vec![
            std::env::var_os("LUTRIS_DECK_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_default(),
            xdg("XDG_DATA_HOME", home.join(".local/share")).join("lutris"),
            home.join(".local/share/lutris"),
            home.join(".var/app/net.lutris.Lutris/data/lutris"),
        ]
        .into_iter()
        .filter(|p| !p.as_os_str().is_empty())
        .collect::<Vec<_>>();

        let config_candidates = vec![
            std::env::var_os("LUTRIS_DECK_CONFIG_DIR")
                .map(PathBuf::from)
                .unwrap_or_default(),
            xdg("XDG_CONFIG_HOME", home.join(".config")).join("lutris"),
            home.join(".config/lutris"),
            home.join(".var/app/net.lutris.Lutris/config/lutris"),
        ]
        .into_iter()
        .filter(|p| !p.as_os_str().is_empty())
        .collect::<Vec<_>>();

        let data_dir = first_with_db(&data_candidates)
            .unwrap_or_else(|| home.join(".local/share/lutris"));

        // Regra do Lutris: se XDG_CONFIG_HOME/lutris não existe, CONFIG_DIR = DATA_DIR.
        let config_dir = first_existing(&config_candidates).or_else(|| {
            if data_dir.exists() {
                Some(data_dir.clone())
            } else {
                None
            }
        });

        let config_root = config_dir.clone().unwrap_or_else(|| data_dir.clone());
        let flatpak = data_dir
            .to_string_lossy()
            .contains(".var/app/net.lutris.Lutris")
            || config_root
                .to_string_lossy()
                .contains(".var/app/net.lutris.Lutris");

        let system_yml = [config_root.join("system.yml"), data_dir.join("system.yml")]
            .into_iter()
            .find(|p| p.exists());

        let games_dir = [config_root.join("games"), data_dir.join("games")]
            .into_iter()
            .find(|p| p.exists());

        let runners_dir = [data_dir.join("runners"), config_root.join("runners")]
            .into_iter()
            .find(|p| p.exists());

        let coverart_dir = [data_dir.join("coverart"), config_root.join("coverart")]
            .into_iter()
            .find(|p| p.exists());

        let banners_dir = [data_dir.join("banners"), config_root.join("banners")]
            .into_iter()
            .find(|p| p.exists());

        Self {
            db_path: data_dir.join("pga.db"),
            data_dir,
            config_dir,
            games_dir,
            runners_dir,
            coverart_dir,
            banners_dir,
            system_yml,
            flatpak,
        }
    }

    pub fn db_exists(&self) -> bool {
        self.db_path.exists()
    }

    pub fn deck_data_dir() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| home().join(".local/share"))
            .join("lutris-deck")
    }

    pub fn deck_cache_dir() -> PathBuf {
        dirs::cache_dir()
            .unwrap_or_else(|| home().join(".cache"))
            .join("lutris-deck")
    }

    /// Config de runner: `<CONFIG_DIR>/runners/<runner>.yml` (igual ao Lutris).
    pub fn runner_config_path(&self, runner: &str) -> Option<PathBuf> {
        let root = self.config_dir.as_ref()?;
        let path = root.join("runners").join(format!("{runner}.yml"));
        path.exists().then_some(path)
    }

    /// Raiz efetiva de configuração: `<CONFIG_DIR>` se definido, senão `<DATA_DIR>`.
    ///
    /// É o destino de escrita dos YAMLs; não depende de nada existir no disco.
    pub fn config_root(&self) -> PathBuf {
        self.config_dir
            .clone()
            .unwrap_or_else(|| self.data_dir.clone())
    }

    /// Destino de escrita do `system.yml`, mesmo que o arquivo ainda não exista.
    pub fn system_yml_target(&self) -> PathBuf {
        self.system_yml
            .clone()
            .unwrap_or_else(|| self.config_root().join("system.yml"))
    }

    /// Pasta das versões do runner Wine (`<DATA_DIR>/runners/wine`), sem exigir
    /// que ela exista. É o alvo de instalação/remoção do gerenciador de runners.
    pub fn wine_runners_dir(&self) -> PathBuf {
        self.data_dir.join("runners").join("wine")
    }

    /// Destino de escrita da config de um runner, **sem** exigir que o arquivo
    /// exista (é o caminho que a UI vai criar/editar).
    ///
    /// Devolve `None` para slug inválido, para nunca escrever fora de `runners/`.
    pub fn runner_config_target(&self, runner: &str) -> Option<PathBuf> {
        is_valid_runner_slug(runner).then(|| {
            self.config_root()
                .join("runners")
                .join(format!("{runner}.yml"))
        })
    }

    /// Confere se o Lutris está aberto sem depender de `pgrep` (que pode não existir).
    ///
    /// A varredura ignora o próprio Deck, seus webviews e shells de ferramentas;
    /// senão o path do projeto (`.../lutris-deck`, `lutris-core`) ou um comando
    /// `pgrep ... /usr/bin/lutris` viram falso positivo.
    pub fn lutris_running(&self) -> bool {
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return false;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let proc_dir = entry.path();

            // `comm` é o nome real do processo; substring de cmdline dava
            // falso positivo com `xdg-open https://lutris.net` e com o prefixo
            // Wine do próprio jogo.
            let comm = std::fs::read_to_string(proc_dir.join("comm")).unwrap_or_default();
            if comm.trim() == "lutris" {
                return true;
            }

            if let Ok(exe) = std::fs::read_link(proc_dir.join("exe")) {
                let exe = exe.to_string_lossy();
                let file = exe.rsplit('/').next().unwrap_or("");
                if file == "lutris" || exe.contains("net.lutris.Lutris") {
                    return true;
                }
            }

            let Ok(cmdline) = std::fs::read(proc_dir.join("cmdline")) else {
                continue;
            };
            let cmdline = String::from_utf8_lossy(&cmdline).replace('\0', " ");
            // Flatpak: o processo visível pode ser um wrapper, mas o alvo
            // `net.lutris.Lutris` continua na linha de comando.
            if cmdline.contains("net.lutris.Lutris") {
                return true;
            }
        }
        false
    }
}

/// Slug de runner aceitável como nome de arquivo: `^[a-z0-9_-]+$`.
///
/// Restringir a isso evita path traversal (`../wine`) e nomes que o Lutris não
/// usa; o hífen é permitido porque alguns runners são `dosbox-staging`.
pub fn is_valid_runner_slug(runner: &str) -> bool {
    !runner.is_empty()
        && runner
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Caminho absoluto só se o arquivo existir (para a UI não receber links quebrados).
pub fn existing(path: Option<&Path>) -> Option<String> {
    path.filter(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
}
