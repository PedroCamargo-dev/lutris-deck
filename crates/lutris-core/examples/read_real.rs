//! Diagnóstico: lê a biblioteca real com o mesmo código do app.
//!
//!   cargo run --manifest-path crates/lutris-core/Cargo.toml --example read_real

use lutris_core::db::Library;
use lutris_core::paths::LutrisPaths;

fn main() {
    let paths = LutrisPaths::discover();
    println!("db: {}", paths.db_path.display());
    let library = Library::open(paths).expect("abrir biblioteca");
    let games = library.games().expect("ler jogos");
    println!("{} jogos", games.len());
    for game in games {
        println!(
            "id={} name={:?} runner={:?} installed={} year={:?} playtime={:.2}s last={:?} cover={:?}",
            game.id,
            game.name,
            game.runner,
            game.installed,
            game.year,
            game.playtime_seconds,
            game.last_played,
            game.cover_path
        );
    }
}
