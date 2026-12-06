//! Ajustes do próprio Deck (não do Lutris): mapeamento do controle e
//! preferências de comportamento.
//!
//! O arquivo vive em `~/.config/lutris-deck/settings.json`, sempre `0600`.
//! `load_from` nunca sobrescreve um arquivo inválido: cai nos defaults para a
//! UI continuar abrindo, e a próxima gravação bem-sucedida conserta o arquivo.
//! O Guide é fixo (segurar volta ao jogo) e por isso não existe no mapa.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gilrs::Button;
use lutris_core::{LutrisError, Result};
use serde::{Deserialize, Serialize};

const SETTINGS_VERSION: u32 = 3;
const FILE_MODE: u32 = 0o600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckSettings {
    pub version: u32,
    pub controller: ControllerMap,
    pub behavior: BehaviorSettings,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub sounds: SoundSettings,
    #[serde(default)]
    pub language: Language,
}

/// Idioma da interface. Padrão: português do Brasil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en-US")]
    EnUs,
}

/// Tema visual do Deck. O padrão é o escuro original.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// Preferências de áudio do Deck.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundSettings {
    pub enabled: bool,
}

/// Formato anterior (v1), usado só para migrar sem perder o mapeamento.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeckSettingsV1 {
    #[serde(rename = "version")]
    _version: u32,
    controller: ControllerMap,
    behavior: BehaviorSettings,
}

/// Ação normalizada da UI → botão físico que a dispara.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerMap {
    pub confirm: PhysicalButton,
    pub back: PhysicalButton,
    pub context: PhysicalButton,
    pub secondary: PhysicalButton,
    pub menu: PhysicalButton,
    pub view: PhysicalButton,
    pub lb: PhysicalButton,
    pub rb: PhysicalButton,
    pub lt: PhysicalButton,
    pub rt: PhysicalButton,
}

impl ControllerMap {
    /// As dez ações na ordem do JSON, usada por validação e mapeamento.
    fn entries(&self) -> [(&'static str, PhysicalButton); 10] {
        [
            ("confirm", self.confirm),
            ("back", self.back),
            ("context", self.context),
            ("secondary", self.secondary),
            ("menu", self.menu),
            ("view", self.view),
            ("lb", self.lb),
            ("rb", self.rb),
            ("lt", self.lt),
            ("rt", self.rt),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorSettings {
    pub confirm_destructive: bool,
    pub reduce_motion: bool,
}

/// Botões físicos remapeáveis. `Mode` (Guide) não entra: é fixo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PhysicalButton {
    South,
    East,
    North,
    West,
    Start,
    Select,
    Lb,
    Rb,
    Lt,
    Rt,
}

impl PhysicalButton {
    /// Nome legível para a mensagem de conflito, independente de `Debug`.
    pub fn label(&self) -> &'static str {
        match self {
            Self::South => "Sul",
            Self::East => "Leste",
            Self::North => "Norte",
            Self::West => "Oeste",
            Self::Start => "Start",
            Self::Select => "Select",
            Self::Lb => "LB",
            Self::Rb => "RB",
            Self::Lt => "LT",
            Self::Rt => "RT",
        }
    }
}

pub fn settings_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("lutris-deck/settings.json")
}

pub fn default_settings() -> DeckSettings {
    DeckSettings {
        version: SETTINGS_VERSION,
        controller: ControllerMap {
            confirm: PhysicalButton::South,
            back: PhysicalButton::East,
            context: PhysicalButton::North,
            secondary: PhysicalButton::West,
            menu: PhysicalButton::Start,
            view: PhysicalButton::Select,
            lb: PhysicalButton::Lb,
            rb: PhysicalButton::Rb,
            lt: PhysicalButton::Lt,
            rt: PhysicalButton::Rt,
        },
        behavior: BehaviorSettings {
            confirm_destructive: true,
            reduce_motion: false,
        },
        theme: Theme::Dark,
        sounds: SoundSettings::default(),
        language: Language::default(),
    }
}

pub fn load_deck_settings() -> DeckSettings {
    load_from(&settings_path())
}

pub fn save_deck_settings(settings: &DeckSettings) -> Result<DeckSettings> {
    save_to(&settings_path(), settings)
}

/// Lê o arquivo; ausente, inválido ou conflitante cai nos defaults sem tocar
/// no arquivo (o usuário pode consertá-lo à mão e não perder o que digitou).
///
/// v1 migra em memória para v2 preservando controle e comportamento; v2 é
/// desserializado direto; versão desconhecida ou JSON inválido vira default.
pub fn load_from(path: &Path) -> DeckSettings {
    let settings = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(migrate),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(_) => None,
    };

    match settings {
        Some(settings) if validate_settings(&settings).is_ok() => settings,
        _ => default_settings(),
    }
}

fn migrate(value: serde_json::Value) -> Option<DeckSettings> {
    match value.get("version").and_then(|version| version.as_u64()) {
        Some(1) => {
            let v1: DeckSettingsV1 = serde_json::from_value(value).ok()?;
            Some(DeckSettings {
                version: SETTINGS_VERSION,
                controller: v1.controller,
                behavior: v1.behavior,
                theme: Theme::Dark,
                sounds: SoundSettings::default(),
                language: Language::default(),
            })
        }
        Some(2) => {
            let mut settings: DeckSettings = serde_json::from_value(value).ok()?;
            settings.version = SETTINGS_VERSION;
            settings.language = Language::default();
            Some(settings)
        }
        Some(3) => serde_json::from_value(value).ok(),
        _ => None,
    }
}

/// Valida, faz backup do arquivo anterior em `.bak` e grava de forma atômica
/// (temporário no mesmo diretório + rename + fsync do diretório).
pub fn save_to(path: &Path, settings: &DeckSettings) -> Result<DeckSettings> {
    validate_settings(settings)?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    if path.is_file() {
        backup_existing(path)?;
    }

    let temp = temp_path(path);
    let written = write_temp(&temp, settings);
    if let Err(error) = written {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }

    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error.into());
    }

    // fsync do diretório para o rename sobreviver a uma queda de energia.
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            File::open(parent)?.sync_all()?;
        }
    }

    Ok(settings.clone())
}

/// Copia o arquivo anterior para `.bak` de forma durável e `0600`.
///
/// O backup precisa existir e estar sincronizado **antes** do rename que
/// substitui `settings.json`; `fs::copy` sozinho não garante nem o modo nem a
/// durabilidade do conteúdo. O chmod acontece antes da cópia e o diretório é
/// sincronizado no final.
fn backup_existing(path: &Path) -> Result<()> {
    let backup = backup_path(path);
    let mut source = File::open(path)?;
    let mut dest = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(FILE_MODE)
        .open(&backup)?;
    // O `mode` só vale na criação; reaplica para um `.bak` antigo mais aberto.
    dest.set_permissions(fs::Permissions::from_mode(FILE_MODE))?;

    if let Err(error) = std::io::copy(&mut source, &mut dest) {
        drop(dest);
        let _ = fs::remove_file(&backup);
        return Err(error.into());
    }

    dest.sync_all()?;
    if let Some(parent) = backup
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}

fn write_temp(temp: &Path, settings: &DeckSettings) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .open(temp)?;

    let bytes = serde_json::to_vec_pretty(settings)
        .map_err(|error| LutrisError::Config(format!("falha ao serializar ajustes: {error}")))?;

    file.write_all(&bytes)?;
    file.sync_all()?;
    // O `mode` só vale na criação; reaplica para ignorar umask restritivo.
    file.set_permissions(fs::Permissions::from_mode(FILE_MODE))?;
    Ok(())
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".bak");
    PathBuf::from(name)
}

fn temp_path(path: &Path) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "settings.json".into());
    path.with_file_name(format!(".{file_name}.tmp.{}.{stamp}", std::process::id()))
}

pub fn validate_settings(settings: &DeckSettings) -> Result<()> {
    if settings.version != SETTINGS_VERSION {
        return Err(LutrisError::Config(format!(
            "versão de ajustes desconhecida: {} (esperado {})",
            settings.version, SETTINGS_VERSION
        )));
    }

    let mut seen: HashSet<PhysicalButton> = HashSet::with_capacity(10);
    for (action, physical) in settings.controller.entries() {
        if !seen.insert(physical) {
            return Err(LutrisError::Config(format!(
                "o botão {} já está mapeado para {}",
                physical.label(),
                action
            )));
        }
    }

    Ok(())
}

pub fn physical_of(button: Button) -> Option<PhysicalButton> {
    Some(match button {
        Button::South => PhysicalButton::South,
        Button::East => PhysicalButton::East,
        Button::North => PhysicalButton::North,
        Button::West => PhysicalButton::West,
        Button::Start => PhysicalButton::Start,
        Button::Select => PhysicalButton::Select,
        Button::LeftTrigger2 => PhysicalButton::Lb,
        Button::RightTrigger2 => PhysicalButton::Rb,
        Button::LeftTrigger => PhysicalButton::Lt,
        Button::RightTrigger => PhysicalButton::Rt,
        _ => return None,
    })
}

/// Traduz o botão do `gilrs` para a ação configurada e o físico que a disparou.
pub fn map_button(button: Button, map: &ControllerMap) -> Option<(&'static str, PhysicalButton)> {
    let physical = physical_of(button)?;
    map.entries()
        .into_iter()
        .find(|(_, mapped)| *mapped == physical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gilrs::Button;

    #[test]
    fn defaults_round_trip_and_conflict_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = default_settings();
        save_to(&path, &settings).unwrap();
        assert_eq!(load_from(&path), settings);

        let mut conflict = settings.clone();
        conflict.controller.back = conflict.controller.confirm;
        assert!(validate_settings(&conflict).is_err());
    }

    #[test]
    fn remap_swaps_actions() {
        let mut map = default_settings().controller;
        map.confirm = PhysicalButton::East;
        map.back = PhysicalButton::South;
        assert_eq!(
            map_button(Button::South, &map),
            Some(("back", PhysicalButton::South))
        );
        assert_eq!(
            map_button(Button::East, &map),
            Some(("confirm", PhysicalButton::East))
        );
    }

    #[test]
    fn guide_is_not_remappable() {
        let map = default_settings().controller;
        assert_eq!(physical_of(Button::Mode), None);
        assert_eq!(map_button(Button::Mode, &map), None);
    }

    #[test]
    fn settings_file_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_to(&path, &default_settings()).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn backup_is_0600_and_keeps_previous_content() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let first = default_settings();
        save_to(&path, &first).unwrap();
        let before = std::fs::read(&path).unwrap();

        let mut second = first.clone();
        second.behavior.reduce_motion = true;
        save_to(&path, &second).unwrap();

        let backup = dir.path().join("settings.json.bak");
        assert_eq!(std::fs::read(&backup).unwrap(), before);
        assert_eq!(
            std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(load_from(&path), second);
    }

    #[test]
    fn migrates_v1_preserving_custom_map_and_behavior() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let v1 = DeckSettingsV1 {
            _version: 1,
            controller: ControllerMap {
                confirm: PhysicalButton::East,
                back: PhysicalButton::South,
                ..default_settings().controller
            },
            behavior: BehaviorSettings {
                confirm_destructive: false,
                reduce_motion: true,
            },
        };
        std::fs::write(&path, serde_json::to_vec(&v1).unwrap()).unwrap();

        let settings = load_from(&path);
        assert_eq!(settings.version, 3);
        assert_eq!(settings.controller.confirm, PhysicalButton::East);
        assert_eq!(settings.controller.back, PhysicalButton::South);
        assert!(settings.behavior.reduce_motion);
        assert!(!settings.behavior.confirm_destructive);
        assert_eq!(settings.theme, Theme::Dark);
        assert!(!settings.sounds.enabled);
        assert_eq!(settings.language, Language::PtBr);
    }

    #[test]
    fn migrates_v2_adding_language_without_touching_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut value = serde_json::to_value(default_settings()).unwrap();
        value["version"] = 2.into();
        value.as_object_mut().unwrap().remove("language");
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();

        let settings = load_from(&path);
        assert_eq!(settings.version, 3);
        assert_eq!(settings.language, Language::PtBr);
    }

    #[test]
    fn unknown_version_falls_back_to_defaults_without_touching_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut value = serde_json::to_value(default_settings()).unwrap();
        value["version"] = 4.into();
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let before = std::fs::read(&path).unwrap();

        assert_eq!(load_from(&path), default_settings());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn invalid_json_falls_back_to_defaults_without_touching_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, b"not json").unwrap();
        let before = std::fs::read(&path).unwrap();

        assert_eq!(load_from(&path), default_settings());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}
