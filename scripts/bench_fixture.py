#!/usr/bin/env python3
"""Cria uma fixture temporária do Lutris para o benchmark do Lutris Deck.

O script usa só a stdlib (sqlite3 + base64) e escreve o mesmo schema que
`crates/lutris-core/src/db.rs` lê:

    <out>/data/lutris/pga.db
    <out>/data/lutris/coverart/<slug>.jpg
    <out>/data/lutris/banners/<slug>.jpg
    <out>/data/lutris/games/<slug>-<timestamp>.yml
    <out>/config/lutris/
    <out>/home/            (HOME temporário)
    <out>/cache/           (XDG_CACHE_HOME temporário)

Nenhum arquivo real do Lutris é lido ou alterado. As capas/banners são JPEGs
válidos (320x427 e 460x215) embutidos no script, escritos um por jogo para que
o cache/decode tenha o mesmo trabalho do app real.

Uso:
    python3 scripts/bench_fixture.py --count 1000 --out /tmp/lutris-deck-bench
    # copie/cole os exports que o script imprime e rode o app nativo

    python3 scripts/bench_fixture.py --count 5000 --out /tmp/lutris-deck-bench-5k

O benchmark nativo precisa de display (o webview não roda headless). Para medir
só layout/filtro/rolagem, use o preview: `pnpm dev` e abra `/?bench=1000`.
"""

from __future__ import annotations

import argparse
import base64
import sqlite3
import time
from pathlib import Path

# JPEGs reais e pequenos, gerados uma vez com ImageMagick:
#   magick -size 320x427 gradient:'#2a1a12-#c96a35' -swirl 40 -quality 78 cover.jpg
#   magick -size 460x215 gradient:'#101318-#5a3826' -swirl 25 -quality 78 banner.jpg
COVER_JPEG = base64.b64decode(
    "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"
)
BANNER_JPEG = base64.b64decode(
    "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAcFBQYFBAcGBgYIBwcICxILCwoKCxYPEA0SGhYbGhkWGRgcICgiHB4mHhgZIzAkJiorLS4tGyIyNTEsNSgsLSz/2wBDAQcICAsJCxULCxUsHRkdLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCwsLCz/wAARCADXAcwDASIAAhEBAxEB/8QAFwABAQEBAAAAAAAAAAAAAAAAAAIBB//EABUQAQEAAAAAAAAAAAAAAAAAAAAR/8QAFgEBAQEAAAAAAAAAAAAAAAAAAAEC/8QAFREBAQAAAAAAAAAAAAAAAAAAABH/2gAMAwEAAhEDEQA/AOBwioRtEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQFQioRlUwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQEwioQFQjYRGmQjYQGQjYQGQjYQGQjYQGQbCAmEVCAmEVCAmEVCAmEVCAmEVCAmEVCAmEVCAyEbCAyEbCAyEbGwEwioQEwioQEwioRCJhFQgRMIqEUiYRUICYRUICYRUZAZCNhAZCNhAZCNhAZCNhAZCNhAXCKhGWkwioQEwioQEwjYQEwioAmEVCBEwigImEVCBEwioQImEVCBEwioQImEUBEwioQImNjY2BEwioQEwioQEwioQImEVCBEwioQImEVCBEwioQImEVCBEwioQImEVCAmEVCAmEVCAmEVCAmEVCAmEVCA2EXCI0iEXCAiEVCAmEVCAmEVCCJhFQgJhGwgJFQgJIqEBMIqEBIqEBkI2NgJhFQgJhFQgqYRcIgmEVCAmEVCAmEXCAiEXCAiEXCBEQi4QEQi4yAmEVCAmEVCAiEXCAiEXCAiEXCAiEXCKIhFwgNhFQjKphFQgJhFQgJhFQgJhGwgMI2EBkZFQiiYRRATCKhATCKhATCKhATGxoDCNhEGQioQExsbGwEwioQVMIqNgIhFwgJhFQgJhFQgJjIuEBEIuECIhFQgJhFQgJhFQgiYRUZATCKhATCKhATCKhAXCNhEaiYRUIETCKhAiYRUIETGRcICIRUIImEVCAmEVCAmEVCAiEXCAmEVCAmEVCAmEVCAyEVCCshGwgRkIqEQjIRsILGQjY2BEwioQImEVCBEwioQImEbCBGQjYQImEVCBEwioQSJhFRkCMhGwikZCNhAjIRsIEVCKhGWkwioQomEVCAmMioQEwioQEwioRRMIqEETCKhAiIRUIETCKhATCKhAZCNjYETCKhBUwioRBkIqEBMbGxsKJFQgJhFQiCYRcIKiEXCAiEXCAiEXGQRMIqEUTCKhCiYRUIURCKhCiYRUIUTCKhATCKhAVCKhGWkwioQRMIqEBMI2EUZCNhATCKhATCKhATCKhATCKhATGRcICYRUICYRUICYRUICY2NhAZCNjYgmEVCCshGwgMhGxsBMIqEBMIqEBMIqEBMIqEBMIqMgMhGwgMhGwgJhFQgJhFQgJhFQgiYRUIKqEVCIqYRUICYRUICYRUICIRcIERCLhARCLhARCLjICYRUIETCKhATCKhAiYRUbARCLhARCLhATCKhATCKhCiY2NhCjIRsbCiYRUICYRUICYRUICYRUIUTCNhAZGRUIUTCKIUTCKhCiYRUICYRUICYRUICoRsIzWoyEbCFIyEbCFIyEbCLSMhGwhSJhFQhSJhFQhSJhFQhSJhFQhSJhFQhSJhFQhSJhFQhSJhFQgRMbGwhSMhGwhSMhFQiUiYRUCkTCKhCkTCKhCkTCKhCkTCKhCkTCKgUiYRRCkTCKhCkTCKhCkTCNhCkZCNhCkZCNhCkZCNhCkXCKhEaTCKhATCKhATCKhATCKhATCKjIDIRsIDIRsICYRUICYRUICYRUICYRUIDIRsIDIRsIDIRsbATCKhATCKhATCKhATCKhATCKhATCKhATCKhATCKhATCKhATCKhATCKhATCKhATCKhATCKhAbCLhEVEIuEBEIuEBEIuEBEIuEBEIuEBEIuEBEIuEBEIuEBEIuEBEIuEFRCLhARCLhBEQi4QEQi4QEQi4QEQi4QEwioQVMIqEBMZFwgIhFwgiIRcICIRcICIRcICIRcICIRcICIRcICIRcICIRcIDYQGWiEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEACEAH/2Q=="
)

WORDS = (
    "Ashen Orbit Ember Signal Harbor Static Neon Iron Solstice Paper Glass "
    "Copper Hollow Cinder Salt Winter Copper Moss Redline Quiet Saltwater "
    "Aster Waveform Blackglass Tide Pocket Lantern Drift Marble Echo"
).split()

RUNNERS = ("wine", "linux")
FAVORITE_CATEGORY = "favorite"
EXTRA_CATEGORY = "rpg"


def build_rows(count: int) -> list[tuple]:
    now = int(time.time())
    rows = []
    for index in range(count):
        word = WORDS[index % len(WORDS)]
        suffix = index // len(WORDS)
        name = f"Bench {index:04d} {word.title()}"
        slug = f"bench-{index:04d}-{word.lower()}{suffix:02d}"
        installed = 0 if index % 50 == 49 else 1
        rows.append(
            (
                index + 1,
                name,
                slug,
                RUNNERS[index % 2],
                "Windows" if index % 2 == 0 else "Linux",
                2010 + (index % 15),
                f"/tmp/lutris-deck-bench-games/{slug}",
                float((index % 50) * 900),
                now - index * 600 if index % 3 == 0 else None,
                installed,
                now - index * 60 if installed else None,
                "gog" if index % 11 == 0 else None,
                None,  # configpath é preenchido depois; o arquivo precisa existir
            )
        )
    return rows


def write_jpeg(path: Path) -> None:
    path.write_bytes(COVER_JPEG)


def main() -> None:
    parser = argparse.ArgumentParser(description="Fixture de benchmark do Lutris Deck")
    parser.add_argument("--count", type=int, default=1000, help="jogos a gerar (1000/5000)")
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("/tmp/lutris-deck-bench"),
        help="diretório temporário da fixture",
    )
    args = parser.parse_args()

    count = max(1, args.count)
    out = args.out.resolve()
    data = out / "data" / "lutris"
    config = out / "config" / "lutris"
    home = out / "home"
    cache = out / "cache"

    for directory in (
        data / "coverart",
        data / "banners",
        data / "games",
        config,
        home,
        cache,
    ):
        directory.mkdir(parents=True, exist_ok=True)

    db_path = data / "pga.db"
    if db_path.exists():
        db_path.unlink()

    rows = build_rows(count)
    now = int(time.time())

    conn = sqlite3.connect(db_path)
    try:
        conn.executescript(
            """
            CREATE TABLE games (
                id INTEGER PRIMARY KEY,
                name TEXT,
                slug TEXT UNIQUE,
                runner TEXT,
                platform TEXT,
                year INTEGER,
                directory TEXT,
                playtime REAL DEFAULT 0,
                lastplayed INTEGER DEFAULT 0,
                installed INTEGER DEFAULT 0,
                installed_at INTEGER DEFAULT 0,
                service TEXT,
                configpath TEXT
            );
            CREATE TABLE categories (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL UNIQUE
            );
            CREATE TABLE games_categories (
                game_id INTEGER NOT NULL,
                category_id INTEGER NOT NULL,
                UNIQUE (game_id, category_id)
            );
            """
        )
        conn.execute("INSERT INTO categories (id, name) VALUES (1, ?)", (FAVORITE_CATEGORY,))
        conn.execute("INSERT INTO categories (id, name) VALUES (2, ?)", (EXTRA_CATEGORY,))

        prepared = []
        favorite_links = []
        extra_links = []
        for number, row in enumerate(rows, start=1):
            slug = row[2]
            config_path = data / "games" / f"{slug}-{now}.yml"
            config_path.write_text(
                "game:\n"
                f"  exe: drive_c/{slug}/game.exe\n"
                "  args: -bench\n"
                f"  working_dir: drive_c/{slug}\n",
                encoding="utf-8",
            )
            write_jpeg(data / "coverart" / f"{slug}.jpg")
            (data / "banners" / f"{slug}.jpg").write_bytes(BANNER_JPEG)

            prepared.append((*row[:-1], str(config_path)))
            if number % 5 == 0:
                favorite_links.append((number, 1))
            if number % 17 == 0:
                extra_links.append((number, 2))

        conn.executemany(
            """
            INSERT INTO games (
                id, name, slug, runner, platform, year, directory, playtime,
                lastplayed, installed, installed_at, service, configpath
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            prepared,
        )
        conn.executemany(
            "INSERT INTO games_categories (game_id, category_id) VALUES (?, ?)",
            favorite_links + extra_links,
        )
        conn.commit()
    finally:
        conn.close()

    print(f"fixture: {db_path}")
    print(f"jogos:   {count}  (favoritos: {len(favorite_links)})")
    print()
    print("Use a fixture em um terminal com display (o webview não roda headless):")
    print()
    print(f'  export LUTRIS_DECK_DATA_DIR="{data}"')
    print(f'  export LUTRIS_DECK_CONFIG_DIR="{config}"')
    print(f'  export HOME="{home}"')
    print(f'  export XDG_CACHE_HOME="{cache}"')
    print(f'  export XDG_DATA_HOME="{home / ".local/share"}"')
    print("  cargo run --manifest-path src-tauri/Cargo.toml --release")
    print()
    print("Preview (só layout/filtro/rolagem, sem capas):")
    print("  pnpm dev  # abra http://localhost:5173/?bench=1000 (ou 5000)")


if __name__ == "__main__":
    main()
