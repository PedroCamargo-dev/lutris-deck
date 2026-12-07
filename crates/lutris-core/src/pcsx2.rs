use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::db_write::WriteLock;
use crate::error::{LutrisError, Result};
use crate::paths::LutrisPaths;

const SECTION: &str = "[EmuCore/GS]";
const KEY: &str = "upscale_multiplier";
const MIN_SCALE: u8 = 1;
const MAX_SCALE: u8 = 6;
const FILE_MODE: u32 = 0o600;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pcsx2Graphics {
    pub path: String,
    pub exists: bool,
    pub running: bool,
    pub upscale_multiplier: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pcsx2Entry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pcsx2Section {
    pub name: String,
    pub entries: Vec<Pcsx2Entry>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pcsx2Settings {
    pub path: String,
    pub running: bool,
    pub sections: Vec<Pcsx2Section>,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pcsx2Change {
    pub section: String,
    pub key: String,
    pub value: String,
}

/// Caminho do `PCSX2.ini` nativo, com fallback para o Flatpak.
pub fn config_path() -> PathBuf {
    let native = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("PCSX2/inis/PCSX2.ini");
    let flatpak = dirs::home_dir()
        .map(|home| home.join(".var/app/net.pcsx2.PCSX2/config/PCSX2/inis/PCSX2.ini"));
    if native.is_file() {
        return native;
    }
    if let Some(flatpak) = flatpak {
        if flatpak.is_file() {
            return flatpak;
        }
    }
    native
}

/// Confere se o PCSX2 está aberto; escrever com ele rodando perderia a mudança.
pub fn running() -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let proc_dir = entry.path();
        let comm = fs::read_to_string(proc_dir.join("comm")).unwrap_or_default();
        let status = fs::read_to_string(proc_dir.join("status")).unwrap_or_default();
        let zombie = status
            .lines()
            .find_map(|line| line.strip_prefix("State:"))
            .map(|state| state.trim_start().starts_with('Z'))
            .unwrap_or(false);
        let exe = fs::read_link(proc_dir.join("exe"))
            .ok()
            .map(|path| path.to_string_lossy().into_owned());
        let cmdline = fs::read(proc_dir.join("cmdline")).unwrap_or_default();
        let cmdline: Vec<String> = String::from_utf8_lossy(&cmdline)
            .split('\0')
            .filter(|arg| !arg.is_empty())
            .map(|arg| arg.to_string())
            .collect();
        if is_pcsx2_process(&comm, exe.as_deref(), &cmdline, zombie) {
            return true;
        }
    }
    false
}

#[doc(hidden)]
pub fn is_pcsx2_process(
    comm: &str,
    exe: Option<&str>,
    cmdline: &[String],
    zombie: bool,
) -> bool {
    if zombie {
        return false;
    }
    let comm = comm.trim().to_lowercase();
    let exe_name = exe
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_lowercase();
    if comm.contains("pcsx2") || exe_name.contains("pcsx2") {
        return true;
    }
    let first = cmdline
        .first()
        .map(|arg| arg.rsplit('/').next().unwrap_or("").to_lowercase())
        .unwrap_or_default();
    if first.contains("pcsx2") {
        return true;
    }
    cmdline
        .iter()
        .any(|arg| arg.to_lowercase().contains("net.pcsx2.pcsx2"))
}

pub fn read_graphics(path: &Path, running: bool) -> Result<Pcsx2Graphics> {
    if !path.is_file() {
        return Err(LutrisError::Pcsx2ConfigMissing(
            path.to_string_lossy().into_owned(),
        ));
    }
    let text = fs::read_to_string(path)?;
    Ok(Pcsx2Graphics {
        path: path.to_string_lossy().into_owned(),
        exists: true,
        running,
        upscale_multiplier: parse_scale(&text).unwrap_or(1),
    })
}

pub fn save_graphics(
    path: &Path,
    backup_dir: &Path,
    multiplier: u8,
    running: bool,
) -> Result<Pcsx2Graphics> {
    if running {
        return Err(LutrisError::Pcsx2Running);
    }
    if !(MIN_SCALE..=MAX_SCALE).contains(&multiplier) {
        return Err(LutrisError::Config(format!(
            "o upscaling deve ficar entre {MIN_SCALE}x e {MAX_SCALE}x"
        )));
    }
    if !path.is_file() {
        return Err(LutrisError::Pcsx2ConfigMissing(
            path.to_string_lossy().into_owned(),
        ));
    }

    let original = fs::read_to_string(path)?;
    let updated = apply_scale(&original, multiplier)?;
    persist_config(path, backup_dir, &updated)?;

    Ok(Pcsx2Graphics {
        path: path.to_string_lossy().into_owned(),
        exists: true,
        running: false,
        upscale_multiplier: multiplier,
    })
}

fn persist_config(path: &Path, backup_dir: &Path, updated: &str) -> Result<()> {
    let _lock = WriteLock::acquire(&LutrisPaths::deck_data_dir())?;
    let backup = backup_config(path, backup_dir)?;
    let temp = path.with_file_name(format!(
        ".{}.tmp.{}.{}",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "PCSX2.ini".into()),
        std::process::id(),
        now_nanos()
    ));
    let write_result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(FILE_MODE)
            .open(&temp)?;
        file.write_all(updated.as_bytes())?;
        file.sync_all()?;
        file.set_permissions(fs::Permissions::from_mode(FILE_MODE))?;
        drop(file);
        fs::rename(&temp, path)?;
        if let Some(parent) = path.parent() {
            File::open(parent)?.sync_all()?;
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp);
        match restore_config(path, &backup) {
            Ok(()) => return Err(error),
            Err(restore_error) => {
                return Err(LutrisError::Config(format!(
                    "{error}; também falhou ao restaurar o PCSX2.ini: {restore_error}"
                )));
            }
        }
    }
    Ok(())
}

pub fn read_settings(path: &Path, running: bool) -> Result<Pcsx2Settings> {
    if !path.is_file() {
        return Err(LutrisError::Pcsx2ConfigMissing(
            path.to_string_lossy().into_owned(),
        ));
    }
    let text = fs::read_to_string(path)?;
    Ok(Pcsx2Settings {
        path: path.to_string_lossy().into_owned(),
        running,
        sections: parse_settings(&text),
    })
}

pub fn save_settings(
    path: &Path,
    backup_dir: &Path,
    changes: &[Pcsx2Change],
    running: bool,
) -> Result<Pcsx2Settings> {
    if running {
        return Err(LutrisError::Pcsx2Running);
    }
    if !path.is_file() {
        return Err(LutrisError::Pcsx2ConfigMissing(
            path.to_string_lossy().into_owned(),
        ));
    }
    let original = fs::read_to_string(path)?;
    let updated = apply_changes(&original, changes)?;
    persist_config(path, backup_dir, &updated)?;
    Ok(Pcsx2Settings {
        path: path.to_string_lossy().into_owned(),
        running: false,
        sections: parse_settings(&updated),
    })
}

fn parse_settings(text: &str) -> Vec<Pcsx2Section> {
    let mut sections: Vec<Pcsx2Section> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            sections.push(Pcsx2Section {
                name: trimmed[1..trimmed.len() - 1].to_string(),
                entries: Vec::new(),
            });
            continue;
        }
        if trimmed.starts_with(';') || trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        let Some(section) = sections.last_mut() else {
            continue;
        };
        if let Some((key, value)) = line.split_once('=') {
            section.entries.push(Pcsx2Entry {
                key: key.trim().to_string(),
                value: value.trim().to_string(),
            });
        }
    }
    sections
}

fn apply_changes(text: &str, changes: &[Pcsx2Change]) -> Result<String> {
    if changes.iter().any(|change| {
        change.key.is_empty()
            || change.key.contains(['\n', '\r', '='])
            || change.value.contains(['\n', '\r'])
    }) {
        return Err(LutrisError::Config(
            "chave ou valor inválido para o PCSX2.ini".into(),
        ));
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();
    let mut applied = vec![false; changes.len()];
    let mut section = String::new();
    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed[1..trimmed.len() - 1].to_string();
            continue;
        }
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_string();
        for (index, change) in changes.iter().enumerate() {
            if change.section.eq_ignore_ascii_case(&section)
                && change.key.eq_ignore_ascii_case(&key)
            {
                *line = format!("{key} = {}", change.value);
                applied[index] = true;
            }
        }
    }
    if let Some(index) = applied.iter().position(|done| !*done) {
        let change = &changes[index];
        return Err(LutrisError::Config(format!(
            "chave não encontrada no PCSX2.ini: [{}] {}",
            change.section, change.key
        )));
    }
    Ok(finish(lines, newline))
}

fn parse_scale(text: &str) -> Option<u8> {
    let mut in_section = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed.eq_ignore_ascii_case(SECTION);
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            if key.trim().eq_ignore_ascii_case(KEY) {
                return value.trim().parse::<u8>().ok().filter(|v| (MIN_SCALE..=MAX_SCALE).contains(v));
            }
        }
    }
    None
}

fn apply_scale(text: &str, multiplier: u8) -> Result<String> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();
    let section = lines
        .iter()
        .position(|line| line.trim().eq_ignore_ascii_case(SECTION));
    let Some(section) = section else {
        lines.push(String::new());
        lines.push(SECTION.to_string());
        lines.push(format!("{KEY} = {multiplier}"));
        return Ok(finish(lines, newline));
    };
    let end = lines[section + 1..]
        .iter()
        .position(|line| {
            let trimmed = line.trim();
            trimmed.starts_with('[') && trimmed.ends_with(']')
        })
        .map(|offset| section + 1 + offset)
        .unwrap_or(lines.len());
    let key = lines[section + 1..end]
        .iter()
        .position(|line| {
            line.split_once('=')
                .map(|(key, _)| key.trim().eq_ignore_ascii_case(KEY))
                .unwrap_or(false)
        })
        .map(|offset| section + 1 + offset);
    match key {
        Some(index) => {
            let left = lines[index]
                .split_once('=')
                .map(|(left, _)| left.trim_end().to_string())
                .unwrap_or_else(|| KEY.to_string());
            lines[index] = format!("{left}= {multiplier}");
        }
        None => lines.insert(section + 1, format!("{KEY} = {multiplier}")),
    }
    Ok(finish(lines, newline))
}

fn finish(lines: Vec<String>, newline: &str) -> String {
    let mut text = lines.join(newline);
    if !text.ends_with(newline) {
        text.push_str(newline);
    }
    text
}

fn backup_config(path: &Path, backup_dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(backup_dir)?;
    let backup = backup_dir.join(format!("PCSX2.ini-{}", now_nanos()));
    fs::copy(path, &backup)?;
    fs::set_permissions(&backup, fs::Permissions::from_mode(FILE_MODE))?;
    File::open(&backup)?.sync_all()?;
    if let Some(parent) = backup.parent() {
        File::open(parent)?.sync_all()?;
    }
    Ok(backup)
}

fn restore_config(path: &Path, backup: &Path) -> Result<()> {
    let mode = fs::metadata(path)
        .map(|metadata| metadata.permissions().mode() & 0o777)
        .unwrap_or(FILE_MODE);
    let temp = path.with_file_name(format!(
        ".{}.restore.{}",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "PCSX2.ini".into()),
        std::process::id()
    ));
    fs::copy(backup, &temp)?;
    fs::set_permissions(&temp, fs::Permissions::from_mode(mode))?;
    File::open(&temp)?.sync_all()?;
    fs::rename(&temp, path)?;
    if let Some(parent) = path.parent() {
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}

fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const FIXTURE: &str = "[UI]\nTheme = dark\n\n[EmuCore/GS]\nRenderer = -1\nupscale_multiplier = 1\nCASMode = 0\n\n[Pad]\nCross = 1\n";

    #[test]
    fn reads_existing_multiplier() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("PCSX2.ini");
        fs::write(&path, FIXTURE).unwrap();
        let graphics = read_graphics(&path, false).unwrap();
        assert_eq!(graphics.upscale_multiplier, 1);
        assert!(graphics.exists);
    }

    #[test]
    fn updates_only_the_target_key_and_preserves_everything_else() {
        let updated = apply_scale(FIXTURE, 4).unwrap();
        assert!(updated.contains("[UI]\nTheme = dark"));
        assert!(updated.contains("Renderer = -1"));
        assert!(updated.contains("upscale_multiplier= 4"));
        assert!(updated.contains("CASMode = 0"));
        assert!(updated.contains("[Pad]\nCross = 1"));
    }

    #[test]
    fn inserts_key_or_section_when_missing() {
        let no_key = "[EmuCore/GS]\nRenderer = -1\n\n[Pad]\nCross = 1\n";
        let updated = apply_scale(no_key, 3).unwrap();
        assert!(updated.contains("[EmuCore/GS]\nupscale_multiplier = 3\nRenderer = -1"));

        let no_section = "[UI]\nTheme = dark\n";
        let updated = apply_scale(no_section, 2).unwrap();
        assert!(updated.contains("[EmuCore/GS]\nupscale_multiplier = 2"));
    }

    #[test]
    fn saves_with_backup_and_bumps_the_value() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("PCSX2.ini");
        let backups = dir.path().join("backups");
        fs::write(&path, FIXTURE).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        let saved = save_graphics(&path, &backups, 4, false).unwrap();
        assert_eq!(saved.upscale_multiplier, 4);
        assert_eq!(read_graphics(&path, false).unwrap().upscale_multiplier, 4);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let backup = fs::read_dir(&backups).unwrap().next().unwrap().unwrap();
        assert_eq!(
            fs::metadata(backup.path()).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read_to_string(backup.path()).unwrap(), FIXTURE);
    }

    #[test]
    fn rejects_running_out_of_range_and_missing_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("PCSX2.ini");
        fs::write(&path, FIXTURE).unwrap();
        let backups = dir.path().join("backups");
        assert_eq!(
            save_graphics(&path, &backups, 4, true).unwrap_err().code(),
            "pcsx2_running"
        );
        assert!(save_graphics(&path, &backups, 0, false).is_err());
        assert!(save_graphics(&path, &backups, 7, false).is_err());
        let missing = read_graphics(&dir.path().join("missing.ini"), false).unwrap_err();
        assert_eq!(missing.code(), "pcsx2_config_missing");
    }

    #[test]
    fn reads_and_edits_every_section() {
        let sections = parse_settings(FIXTURE);
        assert_eq!(sections[1].name, "EmuCore/GS");
        assert!(sections[1].entries.iter().any(|entry| entry.key == "upscale_multiplier"));

        let changes = vec![
            Pcsx2Change {
                section: "EmuCore/GS".into(),
                key: "upscale_multiplier".into(),
                value: "4".into(),
            },
            Pcsx2Change {
                section: "Pad".into(),
                key: "Cross".into(),
                value: "2".into(),
            },
            Pcsx2Change {
                section: "UI".into(),
                key: "Theme".into(),
                value: "light".into(),
            },
        ];
        let updated = apply_changes(FIXTURE, &changes).unwrap();
        assert!(updated.contains("upscale_multiplier = 4"));
        assert!(updated.contains("Cross = 2"));
        assert!(updated.contains("Theme = light"));
        assert!(updated.contains("CASMode = 0"));
    }

    #[test]
    fn saves_full_settings_with_backup_and_rejects_unknown_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("PCSX2.ini");
        let backups = dir.path().join("backups");
        fs::write(&path, FIXTURE).unwrap();
        let saved = save_settings(
            &path,
            &backups,
            &[Pcsx2Change {
                section: "EmuCore/GS".into(),
                key: "upscale_multiplier".into(),
                value: "5".into(),
            }],
            false,
        )
        .unwrap();
        assert!(saved.sections.iter().flat_map(|section| &section.entries).any(|entry| entry.key == "upscale_multiplier" && entry.value == "5"));
        assert!(fs::read_dir(&backups).unwrap().next().is_some());

        let error = save_settings(
            &path,
            &backups,
            &[Pcsx2Change {
                section: "EmuCore/GS".into(),
                key: "does_not_exist".into(),
                value: "1".into(),
            }],
            false,
        )
        .unwrap_err();
        assert!(error.to_string().contains("chave não encontrada"));
    }

    #[test]
    fn detects_appimage_flatpak_shell_and_zombie() {
        assert!(is_pcsx2_process(
            "PCSX2-Qt",
            Some("/tmp/.mount_PCSX2/usr/bin/PCSX2-Qt"),
            &["PCSX2-Qt".into()],
            false,
        ));
        assert!(is_pcsx2_process(
            "flatpak",
            Some("/usr/bin/flatpak"),
            &["flatpak".into(), "run".into(), "net.pcsx2.PCSX2".into()],
            false,
        ));
        assert!(!is_pcsx2_process(
            "zsh",
            Some("/usr/bin/zsh"),
            &["zsh".into(), "-c".into(), "pgrep pcsx2".into()],
            false,
        ));
        assert!(!is_pcsx2_process("PCSX2-Qt", None, &[], true));
    }
}
