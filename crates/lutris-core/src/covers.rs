use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::Utc;

use crate::error::{LutrisError, Result};
use crate::paths::LutrisPaths;

const ALLOWED: &[&str] = &["jpg", "jpeg", "png", "webp"];
const MAX_BYTES: u64 = 25 * 1024 * 1024;

/// Troca a capa de um jogo com backup da anterior e escrita atômica.
///
/// O Lutris lê `<coverart>/<slug>.jpg`; convertemos para JPEG 800x1067 com
/// ImageMagick quando disponível. Se o arquivo já for JPEG e o `magick` não
/// existir, copiamos. A capa antiga vai para `backup_dir` antes de qualquer
/// escrita; o arquivo final só aparece por `rename`.
pub fn set_cover(
    paths: &LutrisPaths,
    slug: &str,
    source: &Path,
    backup_dir: &Path,
) -> Result<PathBuf> {
    if !source.is_file() {
        return Err(LutrisError::InvalidPath(source.display().to_string()));
    }
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();
    if !ALLOWED.contains(&extension.as_str()) {
        return Err(LutrisError::Config(
            "formato não suportado; use JPG, PNG ou WebP".into(),
        ));
    }
    if std::fs::metadata(source)?.len() > MAX_BYTES {
        return Err(LutrisError::Config(
            "imagem muito grande (limite de 25 MB)".into(),
        ));
    }

    let coverart = paths
        .coverart_dir
        .clone()
        .ok_or_else(|| LutrisError::Config("pasta coverart do Lutris não encontrada".into()))?;
    std::fs::create_dir_all(&coverart)?;
    std::fs::create_dir_all(backup_dir)?;

    let stamp = Utc::now().format("%Y%m%d-%H%M%S%.3f");
    backup_existing(&coverart, slug, backup_dir, &stamp.to_string())?;

    let target = coverart.join(format!("{slug}.jpg"));
    let temp = coverart.join(format!(
        ".{slug}-{}-{}.tmp.jpg",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));

    let converted = try_magick(source, &temp);
    if !converted {
        if extension == "jpg" || extension == "jpeg" {
            std::fs::copy(source, &temp)?;
        } else {
            let _ = std::fs::remove_file(&temp);
            return Err(LutrisError::Config(
                "ImageMagick (magick) não está disponível para converter esta imagem para JPEG".into(),
            ));
        }
    }

    if let Err(error) = std::fs::rename(&temp, &target) {
        let _ = std::fs::remove_file(&temp);
        return Err(error.into());
    }

    remove_other_cover_formats(&coverart, slug);
    Ok(target)
}

fn backup_existing(
    coverart: &Path,
    slug: &str,
    backup_dir: &Path,
    stamp: &str,
) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(coverart) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_stem().and_then(|value| value.to_str());
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase());
        if name != Some(slug) {
            continue;
        }
        let Some(extension) = extension else {
            continue;
        };
        if !ALLOWED.contains(&extension.as_str()) {
            continue;
        }
        let backup = backup_dir.join(format!("{slug}-{stamp}.{extension}"));
        std::fs::copy(&path, &backup)?;
    }
    Ok(())
}

fn remove_other_cover_formats(coverart: &Path, slug: &str) {
    let Ok(entries) = std::fs::read_dir(coverart) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_stem().and_then(|value| value.to_str());
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase())
            .unwrap_or_default();
        if name == Some(slug) && extension != "jpg" && ALLOWED.contains(&extension.as_str()) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn try_magick(source: &Path, target: &Path) -> bool {
    let mut command = Command::new("magick");
    command
        .arg(source)
        .args([
            "-auto-orient",
            "-resize",
            "800x1067^",
            "-gravity",
            "center",
            "-extent",
            "800x1067",
            "-quality",
            "90",
        ])
        .arg(target);
    crate::env::apply(&mut command);
    command
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}
