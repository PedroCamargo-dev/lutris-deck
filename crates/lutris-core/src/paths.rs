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
    /// Cobre o Lutris nativo (`comm = lutris`), o pacote das distros
    /// (`python3 /usr/bin/lutris`, que tem `comm = python3`) e o Flatpak.
    /// Ignora zumbis, o próprio Deck, shells e URLs como `lutris.net`.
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

            let comm = std::fs::read_to_string(proc_dir.join("comm")).unwrap_or_default();
            let status = std::fs::read_to_string(proc_dir.join("status")).unwrap_or_default();
            let zombie = status
                .lines()
                .find_map(|line| line.strip_prefix("State:"))
                .map(|state| state.trim_start().starts_with('Z'))
                .unwrap_or(false);
            let exe = std::fs::read_link(proc_dir.join("exe"))
                .ok()
                .map(|path| path.to_string_lossy().into_owned());
            let cmdline = std::fs::read(proc_dir.join("cmdline"))
                .unwrap_or_default();
            let cmdline: Vec<String> = String::from_utf8_lossy(&cmdline)
                .split('\0')
                .filter(|arg| !arg.is_empty())
                .map(|arg| arg.to_string())
                .collect();

            if is_lutris_process(&comm, exe.as_deref(), &cmdline, zombie) {
                return true;
            }
        }
        false
    }
}

/// Decide se um processo é o cliente do Lutris.
///
/// A regra do interpretador é o que pega o pacote das distros: o shebang
/// `#!/usr/bin/python3` faz o kernel reportar `comm = python3` e
/// `exe = /usr/bin/python3`, mas o argv continua `python3 /usr/bin/lutris`.
/// Exigir o interpretador evita falso positivo de `xdg-open` e de um shell
/// rodando `pgrep /usr/bin/lutris`.
#[doc(hidden)]
pub fn is_lutris_process(
    comm: &str,
    exe: Option<&str>,
    cmdline: &[String],
    zombie: bool,
) -> bool {
    if zombie {
        return false;
    }
    let comm = comm.trim();
    let exe = exe.unwrap_or("");
    let exe_name = exe.rsplit('/').next().unwrap_or("");

    if exe_name == "lutris" || exe.contains("net.lutris.Lutris") || comm == "lutris" {
        return true;
    }

    let is_interpreter = comm.starts_with("python") || exe_name.starts_with("python");
    let has_lutris_target = cmdline.iter().skip(1).any(|arg| {
        let name = arg.rsplit('/').next().unwrap_or("");
        name == "lutris" || arg.contains("net.lutris.Lutris")
    });
    if is_interpreter && has_lutris_target {
        return true;
    }

    // Flatpak: o processo visível pode ser um wrapper (bwrap), mas o alvo
    // `net.lutris.Lutris` continua na linha de comando.
    cmdline.iter().any(|arg| arg.contains("net.lutris.Lutris"))
}

#[cfg(test)]
mod tests {
    use super::is_lutris_process;

    fn args(value: &str) -> Vec<String> {
        value.split_whitespace().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn detects_distro_python_lutris() {
        assert!(is_lutris_process(
            "python3",
            Some("/usr/bin/python3.13"),
            &args("python3 /usr/bin/lutris"),
            false,
        ));
    }

    #[test]
    fn detects_native_and_flatpak_variants() {
        assert!(is_lutris_process("lutris", Some("/usr/bin/lutris"), &[], false));
        assert!(is_lutris_process(
            "bwrap",
            None,
            &args("bwrap --args 0 net.lutris.Lutris"),
            false,
        ));
    }

    #[test]
    fn ignores_zombies_deck_shells_and_urls() {
        assert!(!is_lutris_process("lutris", None, &[], true));
        assert!(!is_lutris_process(
            "lutris-deck",
            Some("/tmp/.mount_Lutris/usr/bin/lutris-deck"),
            &args("lutris-deck"),
            false,
        ));
        assert!(!is_lutris_process("zsh", Some("/usr/bin/zsh"), &args("zsh -c pgrep /usr/bin/lutris"), false));
        assert!(!is_lutris_process(
            "xdg-open",
            Some("/usr/bin/xdg-open"),
            &args("xdg-open https://lutris.net/games"),
            false,
        ));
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
