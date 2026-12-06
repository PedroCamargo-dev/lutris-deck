use std::path::Path;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// Plataforma de ROM aceita por `DEFAULT_INSTALLERS` do Lutris.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RomPlatform {
    pub id: String,
    pub label: String,
    pub runner: String,
}

/// Sugestões de nome e plataforma para uma ROM escolhida na UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RomInspection {
    pub name: String,
    pub platform: Option<String>,
}

/// Snapshot das 44 plataformas de `DEFAULT_INSTALLERS` do Lutris 0.5.22.
static ROM_PLATFORMS: LazyLock<Vec<RomPlatform>> = LazyLock::new(|| {
    vec![
        platform("nes", "Nintendo Entertainment System (NES)", "libretro"),
        platform("snes", "Super Nintendo (SNES)", "libretro"),
        platform("n64", "Nintendo 64", "libretro"),
        platform("gamecube", "Nintendo GameCube", "dolphin"),
        platform("wii", "Nintendo Wii", "dolphin"),
        platform("switch", "Nintendo Switch", "yuzu"),
        platform("gb", "Game Boy / Game Boy Color", "libretro"),
        platform("gba", "Game Boy Advance", "libretro"),
        platform("ds", "Nintendo DS", "libretro"),
        platform("ps1", "PlayStation", "libretro"),
        platform("ps2", "PlayStation 2", "pcsx2"),
        platform("ps3", "PlayStation 3", "rpcs3"),
        platform("psp", "PlayStation Portable", "libretro"),
        platform("md", "Mega Drive / Genesis", "libretro"),
        platform("sms", "Master System", "libretro"),
        platform("gg", "Game Gear", "libretro"),
        platform("segacd", "Sega CD", "libretro"),
        platform("saturn", "Sega Saturn", "libretro"),
        platform("dc", "Dreamcast", "libretro"),
        platform("pico", "Sega Pico", "libretro"),
        platform("atari2600", "Atari 2600", "stella"),
        platform("atari800", "Atari 8-bit", "atari800"),
        platform("lynx", "Atari Lynx", "libretro"),
        platform("jaguar", "Atari Jaguar", "libretro"),
        platform("atari-st", "Atari ST", "hatari"),
        platform("amiga", "Commodore Amiga", "fsuae"),
        platform("amiga-1200", "Amiga 1200", "fsuae"),
        platform("amiga-cd32", "Amiga CD32", "fsuae"),
        platform("3do", "3DO", "libretro"),
        platform("colecovision", "ColecoVision", "mame"),
        platform("cdi", "Philips CD-i", "mame"),
        platform("msx", "MSX", "libretro"),
        platform("archimedes", "Acorn Archimedes", "mame"),
        platform("bbc", "Acorn BBC Micro", "mame"),
        platform("electron", "Acorn Electron", "mame"),
        platform("astrocade", "Bally Astrocade", "mame"),
        platform("wonderswan", "WonderSwan", "mame"),
        platform("wonderswancolor", "WonderSwan Color", "mame"),
        platform("cpc6128disk", "Amstrad CPC (disquete)", "mame"),
        platform("gx4000", "Amstrad GX4000", "mame"),
        platform("apple2", "Apple II", "mame"),
        platform("spectrumcass", "ZX Spectrum (fita)", "mame"),
        platform("c64prg", "Commodore 64 (PRG)", "libretro"),
        platform("c64g64", "Commodore 64 (G64)", "libretro"),
    ]
});

fn platform(id: &str, label: &str, runner: &str) -> RomPlatform {
    RomPlatform {
        id: id.into(),
        label: label.into(),
        runner: runner.into(),
    }
}

/// Catálogo exibido na UI; a escrita valida novamente no helper Python.
pub fn rom_platforms() -> &'static [RomPlatform] {
    ROM_PLATFORMS.as_slice()
}

pub fn find_rom_platform(id: &str) -> Option<&'static RomPlatform> {
    rom_platforms().iter().find(|platform| platform.id == id)
}

pub fn inspect_rom(path: &Path) -> RomInspection {
    RomInspection {
        name: suggest_name(path),
        platform: suggest_platform(path).map(str::to_string),
    }
}

fn suggest_platform(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "nes" | "fds" | "unf" | "unif" => Some("nes"),
        "sfc" | "smc" | "swc" | "fig" | "bs" => Some("snes"),
        "gb" | "gbc" | "dmg" => Some("gb"),
        "gba" => Some("gba"),
        "n64" | "z64" | "v64" => Some("n64"),
        "nds" => Some("ds"),
        "md" | "gen" | "smd" => Some("md"),
        "sms" => Some("sms"),
        "gg" => Some("gg"),
        "a26" => Some("atari2600"),
        "atr" | "xex" => Some("atari800"),
        "lnx" => Some("lynx"),
        "j64" | "jag" => Some("jaguar"),
        "adf" | "adz" | "dms" => Some("amiga"),
        "msa" | "stx" => Some("atari-st"),
        "ws" => Some("wonderswan"),
        "wsc" => Some("wonderswancolor"),
        "cpr" => Some("gx4000"),
        "tap" | "tzx" => Some("spectrumcass"),
        "prg" => Some("c64prg"),
        "g64" => Some("c64g64"),
        "col" => Some("colecovision"),
        "gcm" => Some("gamecube"),
        "wbfs" => Some("wii"),
        "gdi" => Some("dc"),
        "nsp" | "xci" => Some("switch"),
        "3do" => Some("3do"),
        "cso" => Some("psp"),
        // `.rvz` pode ser GameCube ou Wii; `.iso`/`.bin`/`.cue`/`.chd` idem.
        _ => None,
    }
}

fn suggest_name(path: &Path) -> String {
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return String::new();
    };
    let mut name = stem;
    // Remove apenas grupos finais, repetidamente: "Game (USA) (Rev 1)" -> "Game".
    loop {
        let trimmed = name.trim_end();
        let (open, close) = if trimmed.ends_with(')') {
            (" (", ')')
        } else if trimmed.ends_with(']') {
            (" [", ']')
        } else {
            break;
        };
        let Some(index) = trimmed.rfind(open) else {
            break;
        };
        let group = &trimmed[index + 2..trimmed.len() - 1];
        if group.is_empty() || group.contains(['(', '[']) {
            break;
        }
        if !trimmed.ends_with(close) {
            break;
        }
        name = trimmed[..index].trim_end();
    }
    name.replace(['_', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::path::Path;

    #[test]
    fn catalog_has_44_unique_platforms() {
        let platforms = rom_platforms();
        assert_eq!(platforms.len(), 44);
        let unique: HashSet<&str> = platforms.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(unique.len(), platforms.len());
        let snes = find_rom_platform("snes").expect("snes no catálogo");
        assert_eq!(snes.runner, "libretro");
        assert_eq!(snes.label, "Super Nintendo (SNES)");
    }

    #[test]
    fn suggests_platform_from_unambiguous_extensions() {
        let cases = [
            ("/roms/Game (USA).sfc", Some("snes")),
            ("/roms/Game.NES", Some("nes")),
            ("/roms/Game.gba", Some("gba")),
            ("/roms/Game.n64", Some("n64")),
            ("/roms/Game.gb", Some("gb")),
            ("/roms/Game.nds", Some("ds")),
            ("/roms/Game.gdi", Some("dc")),
            ("/roms/Game.rvz", None),
            ("/roms/Game.iso", None),
            ("/roms/Game.cue", None),
            ("/roms/Game.zip", None),
            ("/roms/Game", None),
        ];
        for (path, expected) in cases {
            assert_eq!(
                inspect_rom(Path::new(path)).platform.as_deref(),
                expected,
                "{path}"
            );
        }
    }

    #[test]
    fn every_suggested_platform_exists_in_the_catalog() {
        let paths = [
            "a.nes", "a.sfc", "a.gb", "a.gba", "a.n64", "a.nds", "a.md", "a.sms",
            "a.gg", "a.a26", "a.atr", "a.lnx", "a.j64", "a.adf", "a.msa", "a.ws",
            "a.wsc", "a.cpr", "a.tap", "a.prg", "a.g64", "a.col", "a.gcm", "a.wbfs",
            "a.gdi", "a.nsp", "a.3do", "a.cso",
        ];
        for path in paths {
            if let Some(id) = inspect_rom(Path::new(path)).platform {
                assert!(
                    find_rom_platform(&id).is_some(),
                    "sugestão {id} não existe no catálogo"
                );
            }
        }
    }

    #[test]
    fn suggests_name_from_rom_file() {
        assert_eq!(
            inspect_rom(Path::new("/roms/Super_Mario_World (USA).sfc")).name,
            "Super Mario World"
        );
        assert_eq!(
            inspect_rom(Path::new("/roms/Chrono.Trigger [!].sfc")).name,
            "Chrono Trigger"
        );
        assert_eq!(
            inspect_rom(Path::new("/roms/Game (USA) (Rev 1).sfc")).name,
            "Game"
        );
        assert_eq!(
            inspect_rom(Path::new("/roms/Game [USA].gba")).name,
            "Game"
        );
        assert_eq!(
            inspect_rom(Path::new("/roms/My Game (Special) Edition.sfc")).name,
            "My Game (Special) Edition"
        );
    }

    #[test]
    fn handles_spaces_accents_and_no_extension_without_panicking() {
        assert_eq!(
            inspect_rom(Path::new("/roms/Jogos/Ação e Aventura.sfc")).name,
            "Ação e Aventura"
        );
        assert_eq!(inspect_rom(Path::new("/roms/README")).platform, None);
    }
}
