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
from lutris.scanners.tosec import clean_rom_name, guess_platform, search_tosec_by_md5
from lutris.util.strings import slugify
from lutris.util.system import get_md5_hash, get_md5_in_zip


def files_in(directory):
    for root, _dirs, files in os.walk(directory):
        for name in files:
            yield os.path.join(root, name)


def import_file(path):
    if path.lower().endswith(".zip"):
        md5 = get_md5_in_zip(path)
    else:
        md5 = get_md5_hash(path)
    if not md5:
        raise RuntimeError("não foi possível calcular o MD5")

    rom_sets = search_tosec_by_md5(md5)
    if not rom_sets:
        raise RuntimeError("hash não reconhecido pelo Lutris")

    for rom_set in rom_sets:
        roms = rom_set.get("roms") or []
        if not roms:
            continue
        name = clean_rom_name(rom_set["name"])
        platform = guess_platform(rom_set)
        if not platform:
            raise RuntimeError("plataforma desconhecida")
        installer = deepcopy(DEFAULT_INSTALLERS.get(platform))
        if not installer:
            raise RuntimeError("o Lutris não tem instalador padrão para %s" % platform)
        for key, value in list(installer["game"].items()):
            if value == "rom":
                installer["game"][key] = path
        slug = slugify(name)
        if get_game_by_field(slug, "slug"):
            raise RuntimeError("já existe um jogo com o identificador '%s'" % slug)
        configpath = write_game_config(slug, installer)
        game_id = add_game(
            name=name,
            runner=installer["runner"],
            slug=slug,
            directory="",
            installed=1,
            installer_slug="%s-%s" % (slug, installer["runner"]),
            configpath=configpath,
        )
        return {
            "file": path,
            "name": name,
            "platform": platform,
            "id": int(game_id),
            "error": None,
        }
    raise RuntimeError("nenhum ROM correspondente encontrado")


def main():
    directory = sys.argv[1]
    os.makedirs(settings.GAME_CONFIG_DIR, exist_ok=True)
    results = []
    for path in files_in(directory):
        try:
            results.append(import_file(path))
        except Exception as error:
            results.append(
                {
                    "file": path,
                    "name": None,
                    "platform": None,
                    "id": None,
                    "error": str(error),
                }
            )
    print(json.dumps(results))


try:
    main()
except Exception as error:
    print(json.dumps({"error": str(error)}))
    sys.exit(1)
