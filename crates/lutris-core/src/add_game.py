import json
import os
import sys

import gi

gi.require_version("Gtk", "3.0")

from lutris import settings
from lutris.config import LutrisConfig, make_game_config_id
from lutris.database.games import get_game_by_field
from lutris.game import Game
from lutris.util.strings import slugify


def main() -> None:
    payload = json.loads(sys.argv[1])
    name = (payload.get("name") or "").strip()
    runner = (payload.get("runner") or "").strip()
    executable = (payload.get("executable") or "").strip()
    directory = (payload.get("directory") or "").strip()
    args = (payload.get("args") or "").strip()
    prefix = (payload.get("prefix") or "").strip()
    year = payload.get("year")

    if not name:
        raise RuntimeError("informe o nome do jogo")
    if runner not in ("wine", "linux"):
        raise RuntimeError("runner precisa ser wine ou linux")
    if not executable or not os.path.isfile(executable):
        raise RuntimeError("o executável não existe")
    if not directory or not os.path.isdir(directory):
        raise RuntimeError("o diretório de trabalho não existe")
    if runner == "wine" and prefix and not os.path.isdir(prefix):
        raise RuntimeError("o prefixo Wine não existe")

    slug = slugify(name)
    if not slug:
        raise RuntimeError("nome inválido para gerar o identificador")
    if get_game_by_field(slug, "slug"):
        raise RuntimeError("já existe um jogo com o identificador '%s'" % slug)

    os.makedirs(settings.GAME_CONFIG_DIR, exist_ok=True)

    game = Game()
    game.name = name
    game.sortname = name
    game.slug = slug
    game.runner_name = runner
    game.directory = directory
    game.is_installed = True
    if isinstance(year, int) and year > 0:
        game.year = year

    config = LutrisConfig(runner_slug=runner, level="game")
    config.game_config_id = make_game_config_id(slug)
    game_config = {
        "exe": executable,
        "working_dir": directory,
    }
    if args:
        game_config["args"] = args
    config.game_level["game"] = game_config
    if runner == "wine" and prefix:
        config.game_level["wine"] = {"prefix": prefix}

    game.config = config
    game.save()

    print(
        json.dumps(
            {
                "id": int(game.id),
                "slug": slug,
                "configpath": config.game_config_id,
            }
        )
    )


try:
    main()
except Exception as error:
    print(json.dumps({"error": str(error)}))
    sys.exit(1)
