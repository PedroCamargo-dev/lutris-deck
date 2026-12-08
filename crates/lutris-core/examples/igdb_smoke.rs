//! Teste real do IGDB com as credenciais salvas e o banco real.
//!
//!   cargo run --manifest-path crates/lutris-core/Cargo.toml --example igdb_smoke

use lutris_core::db::Library;
use lutris_core::igdb;
use lutris_core::paths::LutrisPaths;

fn main() {
    let status = igdb::status();
    println!("configured={} source={:?}", status.configured, status.source);

    let Some((credentials, source)) = igdb::discover() else {
        println!("no_credentials");
        return;
    };
    println!(
        "source={source} client_id_len={} client_secret_len={}",
        credentials.client_id.len(),
        credentials.client_secret.len()
    );

    let paths = LutrisPaths::discover();
    let library = match Library::open(paths.clone()) {
        Ok(library) => library,
        Err(error) => {
            println!("db_error={error}");
            return;
        }
    };
    let games = match library.games() {
        Ok(games) => games,
        Err(error) => {
            println!("games_error={error}");
            return;
        }
    };
    println!("games_in_db={}", games.len());

    let Some(game) = games
        .iter()
        .find(|game| game.name.to_lowercase().contains("god of war"))
    else {
        println!("god_of_war_not_found");
        return;
    };
    println!(
        "db_game={} slug={} year={:?} existing_cover={:?}",
        game.name, game.slug, game.year, game.cover_path
    );

    match igdb::find_cover(&credentials, &game.name, game.year, game.platform.as_deref()) {
        Ok(url) => {
            println!("cover_url={url}");
            let backup = LutrisPaths::deck_data_dir().join("backups/coverart");
            match igdb::fetch_cover(
                &paths,
                &game.slug,
                &game.name,
                game.year,
                game.platform.as_deref(),
                &backup,
            ) {
                Ok(path) => println!("saved_cover={}", path.display()),
                Err(error) => println!("save_error={error}"),
            }
        }
        Err(error) => println!("search_error={error}"),
    }
}
