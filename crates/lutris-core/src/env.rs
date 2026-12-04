use std::process::Command;

/// Ambiente mínimo para qualquer processo que o Deck inicia.
///
/// O script gerado pelo Lutris já exporta `WINE*`, `PROTON*`, `DXVK*`,
/// `LD_LIBRARY_PATH` etc. O que NÃO pode passar adiante é o ambiente inteiro do
/// shell do usuário: chaves de API e tokens acabariam no log do `umu` (foi
/// exatamente o que aconteceu no primeiro teste real).
pub const ALLOWED_ENV: &[&str] = &[
    "HOME",
    "USER",
    "LOGNAME",
    "PATH",
    "SHELL",
    "LANG",
    "LANGUAGE",
    "LC_ALL",
    "LC_CTYPE",
    "LC_MESSAGES",
    "TZ",
    "TMPDIR",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XAUTHORITY",
    "XDG_RUNTIME_DIR",
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_DESKTOP",
    "XDG_DATA_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_DIRS",
    "XDG_CACHE_HOME",
    "DBUS_SESSION_BUS_ADDRESS",
    "PULSE_SERVER",
    "PIPEWIRE_RUNTIME_DIR",
    "SDL_VIDEODRIVER",
    "SDL_AUDIODRIVER",
    // Necessárias quando o Lutris foi iniciado por um wrapper/Flatpak e o
    // `python3` de extração precisa importar Gtk + runners. O script só lê o
    // catálogo; não inicia jogos.
    "LD_LIBRARY_PATH",
    "GI_TYPELIB_PATH",
];

/// Limpa o ambiente e reaplica somente a allowlist.
pub fn apply(command: &mut Command) {
    command.env_clear();
    for key in ALLOWED_ENV {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
}

/// Sanitiza uma linha de ambiente para logs, sem apagar o contexto.
pub fn redact_env_line(line: &str) -> String {
    const SENSITIVE: &[&str] = &[
        "KEY",
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
        "AUTH",
        "SCOPE",
        "SESSION",
    ];
    if let Some(index) = line.find('=') {
        let name = &line[..index];
        if SENSITIVE.iter().any(|needle| name.contains(needle)) {
            return format!("{name}=<redacted>");
        }
    }
    line.to_string()
}
