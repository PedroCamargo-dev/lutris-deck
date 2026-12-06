use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use crate::error::{LutrisError, Result};
use crate::model::{Game, GenreState};
use crate::paths::LutrisPaths;

/// Leitor **somente leitura** do `pga.db`.
///
/// Nunca abrimos em modo escrita. Se o Lutris estiver rodando, o SQLite
/// continua consistente porque só lemos; um `busy_timeout` curto evita travar
/// a UI quando o Lutris estiver no meio de uma transação.
pub struct Library {
    conn: Connection,
    paths: LutrisPaths,
}

impl Library {
    pub fn open(paths: LutrisPaths) -> Result<Self> {
        if !paths.db_path.exists() {
            return Err(LutrisError::DatabaseMissing(
                paths.db_path.to_string_lossy().into_owned(),
            ));
        }

        let conn = Connection::open_with_flags(
            &paths.db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(err, _)
                if err.code == rusqlite::ErrorCode::DatabaseBusy
                    || err.code == rusqlite::ErrorCode::DatabaseLocked =>
            {
                LutrisError::DatabaseLocked(e.to_string())
            }
            other => LutrisError::Database(other.to_string()),
        })?;

        conn.busy_timeout(Duration::from_secs(2))?;
        let _ = conn.pragma_update(None, "query_only", true);

        Ok(Self { conn, paths })
    }

    pub fn games(&self) -> Result<Vec<Game>> {
        let favorite_expr = if self.table_exists("games_categories") && self.table_exists("categories") {
            "EXISTS(SELECT 1 FROM games_categories gc \
             JOIN categories c ON c.id = gc.category_id \
             WHERE gc.game_id = g.id \
             AND lower(c.name) IN ('favorite','favorites','favorito','favoritos'))"
        } else {
            "0"
        };

        let sql = format!(
            "SELECT CAST(g.id AS INTEGER) AS id, g.name, g.slug, g.runner, g.platform, \
                    CAST(g.year AS INTEGER) AS year, g.directory, \
                    CAST(g.playtime AS REAL) AS playtime, \
                    CAST(g.lastplayed AS INTEGER) AS lastplayed, \
                    CAST(g.installed AS INTEGER) AS installed, \
                    CAST(g.installed_at AS INTEGER) AS installed_at, \
                    g.service, g.configpath, \
                    {favorite_expr} AS favorite \
             FROM games g ORDER BY lower(g.name) COLLATE NOCASE"
        );

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| {
            let id: i64 = row.get("id")?;
            let name: String = row.get::<_, Option<String>>("name")?.unwrap_or_default();
            let slug: String = row.get::<_, Option<String>>("slug")?.unwrap_or_default();
            let runner: Option<String> = row.get("runner")?;
            let platform: Option<String> = row.get("platform")?;
            let year: Option<i64> = row.get("year")?;
            let year = year.filter(|value| *value > 0);
            let directory: Option<String> = row.get("directory")?;
            let playtime_hours: f64 = row.get::<_, Option<f64>>("playtime")?.unwrap_or(0.0);
            // O Lutris grava `playtime` em HORAS (game.py: duration / 3600).
            let playtime_seconds = playtime_hours * 3600.0;
            let last_played: Option<i64> = row
                .get::<_, Option<i64>>("lastplayed")?
                .filter(|value| *value > 0);
            let installed = row.get::<_, Option<i64>>("installed")?.unwrap_or(0) != 0;
            let installed_at = row
                .get::<_, Option<i64>>("installed_at")?
                .filter(|value| *value > 0);
            let service: Option<String> = row.get("service")?;
            let configpath: Option<String> = row.get("configpath")?;
            let favorite = row.get::<_, Option<i64>>("favorite")?.unwrap_or(0) != 0;
            Ok(RawGame {
                id,
                name,
                slug,
                runner,
                platform,
                year,
                directory,
                playtime_seconds,
                last_played,
                installed,
                installed_at,
                service,
                configpath,
                favorite,
            })
        })?;

        let mut games = Vec::new();
        for raw in rows {
            let raw = raw?;
            games.push(self.enrich(raw));
        }
        Ok(games)
    }

    pub fn game(&self, id: i64) -> Result<Game> {
        self.games()?
            .into_iter()
            .find(|game| game.id == id)
            .ok_or(LutrisError::GameNotFound(id))
    }

    pub fn count(&self) -> Result<usize> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM games", [], |row| row.get(0))?;
        Ok(count.max(0) as usize)
    }

    fn table_exists(&self, name: &str) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [name],
                |_| Ok(()),
            )
            .is_ok()
    }

    fn enrich(&self, raw: RawGame) -> Game {
        let cover = art_for(self.paths.coverart_dir.as_deref(), &raw.slug)
            .or_else(|| art_for(self.paths.banners_dir.as_deref(), &raw.slug));
        let banner = art_for(self.paths.banners_dir.as_deref(), &raw.slug)
            .or_else(|| cover.clone());
        let cover_version = cover.as_deref().and_then(file_version).unwrap_or(0);
        let banner_version = banner.as_deref().and_then(file_version).unwrap_or(0);
        let config_path = raw
            .configpath
            .filter(|value| !value.trim().is_empty())
            .map(|value| {
                let path = PathBuf::from(&value);
                if path.is_absolute() {
                    path
                } else {
                    let games = self
                        .paths
                        .games_dir
                        .clone()
                        .unwrap_or_else(|| self.paths.config_root().join("games"));
                    if path.extension().is_some() {
                        games.join(path)
                    } else {
                        games.join(format!("{value}.yml"))
                    }
                }
            })
            .filter(|path| path.exists())
            .or_else(|| self.find_config(&raw.slug));

        Game {
            id: raw.id,
            name: raw.name,
            slug: raw.slug,
            runner: raw.runner,
            platform: raw.platform,
            year: raw.year,
            directory: raw.directory,
            playtime_seconds: raw.playtime_seconds,
            last_played: raw.last_played,
            installed: raw.installed,
            installed_at: raw.installed_at,
            service: raw.service,
            favorite: raw.favorite,
            cover_path: cover.map(|p| p.to_string_lossy().into_owned()),
            banner_path: banner.map(|p| p.to_string_lossy().into_owned()),
            config_path: config_path.map(|p| p.to_string_lossy().into_owned()),
            cover_version,
            banner_version,
            genres: Vec::new(),
            genre_state: GenreState::Missing,
        }
    }

    /// O `configpath` do banco às vezes vem vazio. Nesse caso procuramos o
    /// arquivo que o Lutris gerou (`<slug>-<timestamp>.yml`), exigindo que o
    /// sufixo seja numérico. Só um prefixo simples aceitaria
    /// `god-of-war-iii-...` para o slug `god-of-war` e abriria o YAML errado.
    fn find_config(&self, slug: &str) -> Option<PathBuf> {
        let dir = self.paths.games_dir.as_ref()?;
        let prefix = format!("{slug}-");
        let entries = std::fs::read_dir(dir).ok()?;
        entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str())?;
                let rest = name.strip_prefix(&prefix)?.strip_suffix(".yml")?;
                if rest.is_empty() || !rest.chars().all(|character| character.is_ascii_digit()) {
                    return None;
                }
                let modified = entry
                    .metadata()
                    .and_then(|metadata| metadata.modified())
                    .ok()?;
                Some((modified, path))
            })
            .max_by_key(|(modified, _)| *modified)
            .map(|(_, path)| path)
    }
}

struct RawGame {
    id: i64,
    name: String,
    slug: String,
    runner: Option<String>,
    platform: Option<String>,
    year: Option<i64>,
    directory: Option<String>,
    playtime_seconds: f64,
    last_played: Option<i64>,
    installed: bool,
    installed_at: Option<i64>,
    service: Option<String>,
    configpath: Option<String>,
    favorite: bool,
}

fn art_for(dir: Option<&Path>, slug: &str) -> Option<PathBuf> {
    let dir = dir?;
    ["jpg", "jpeg", "png", "webp"]
        .into_iter()
        .map(|ext| dir.join(format!("{slug}.{ext}")))
        .find(|path| path.exists())
}

fn file_version(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}
