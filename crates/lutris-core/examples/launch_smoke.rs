//! Teste manual do caminho real de lançamento, com o ambiente blindado.
//!
//! Uso:
//!   cargo run --manifest-path crates/lutris-core/Cargo.toml --example launch_smoke [script.sh]
//!
//! Sem argumento, usa o script real mais recente gerado pelo Deck. Ele roda por
//! alguns segundos e encerra o grupo. Não chama o Lutris, então funciona mesmo
//! com uma instância do Lutris aberta.

use std::path::PathBuf;
use std::time::Duration;

use lutris_core::launch::{spawn_script, terminate_group};
use lutris_core::paths::LutrisPaths;

fn main() {
    let explicit = std::env::args().nth(1).map(PathBuf::from);
    let script = explicit.or_else(find_script).expect("nenhum script encontrado");
    println!("script: {}", script.display());

    let log = LutrisPaths::deck_cache_dir().join("logs").join("smoke-safe.log");
    let _ = std::fs::remove_file(&log);

    let mut child = spawn_script(&script, &log).expect("spawn");
    let pid = child.id();
    println!("pid: {pid}; aguardando 10s...");

    std::thread::sleep(Duration::from_secs(10));
    let _ = terminate_group(pid, Duration::from_secs(4));
    let status = child.wait();
    println!("status: {status:?}");

    let text = std::fs::read_to_string(&log).unwrap_or_default();
    println!("log: {} bytes", text.len());
    println!("umu iniciou: {}", text.contains("umu.__main__") || text.contains("umu.umu_run"));
    println!("proton iniciou: {}", text.contains("GE-Proton") || text.contains("Proton"));
    println!("fsync: {}", text.contains("fsync: up and running"));

    let mut leaked = 0;
    for pattern in ["API_KEY", "SECRET", "TOKEN", "PASSWORD", "CREDENTIAL", "AUTH_TOKEN"] {
        if text.contains(pattern) {
            leaked += 1;
            println!("possível segredo no log: {pattern}");
        }
    }
    println!("segredos detectados: {leaked}");

    println!("--- tail ---");
    for line in text.lines().rev().take(18).collect::<Vec<_>>().into_iter().rev() {
        println!("{line}");
    }
}

fn find_script() -> Option<PathBuf> {
    let root = LutrisPaths::deck_cache_dir().join("launch");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let candidate = entry.path().join("ubisoft-connect.sh");
        let Ok(meta) = std::fs::metadata(&candidate) else {
            continue;
        };
        let Ok(modified) = meta.modified() else {
            continue;
        };
        if best.as_ref().map_or(true, |(time, _)| modified > *time) {
            best = Some((modified, candidate));
        }
    }
    best.map(|(_, path)| path)
}
