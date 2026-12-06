import json
import os
import sys
from copy import deepcopy

import gi

gi.require_version("Gtk", "3.0")

from lutris.config import write_game_config
from lutris import settings
from lutris.database.games import add_game, get_game_by_field
from lutris.scanners.default_installers import DEFAULT_INSTALLERS
from lutris.util.strings import slugify


def main():
    payload = json.loads(sys.argv[1])
    path = (payload.get("file") or "").strip()
    name = (payload.get("name") or "").strip()
    platform = (payload.get("platform") or "").strip()
    platform_label = (payload.get("platform_label") or "").strip()

    if not os.path.isfile(path):
        raise RuntimeError("o arquivo da ROM não existe")
    if not name:
        raise RuntimeError("informe o nome do jogo")
    if platform not in DEFAULT_INSTALLERS:
        raise RuntimeError("plataforma sem instalador padrão: %s" % platform)

    slug = slugify(name)
    if not slug:
        raise RuntimeError("nome inválido para gerar o identificador")
    if get_game_by_field(slug, "slug"):
        raise RuntimeError("já existe um jogo com o identificador '%s'" % slug)

    installer = deepcopy(DEFAULT_INSTALLERS[platform])
    for key, value in list(installer["game"].items()):
        if value == "rom":
            installer["game"][key] = path

    os.makedirs(settings.GAME_CONFIG_DIR, exist_ok=True)
    configpath = write_game_config(slug, installer)
    game_id = add_game(
        name=name,
        runner=installer["runner"],
        slug=slug,
        platform=platform_label,
        directory=os.path.dirname(path),
        installed=1,
        installer_slug="%s-%s" % (slug, installer["runner"]),
        configpath=configpath,
    )
    print(
        json.dumps(
            {
                "id": int(game_id),
                "slug": slug,
                "name": name,
                "platform": platform_label,
                "runner": installer["runner"],
                "configpath": configpath,
            }
        )
    )


try:
    main()
except Exception as error:
    print(json.dumps({"error": str(error)}))
    sys.exit(1)
