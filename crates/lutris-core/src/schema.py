"""Extrai o catálogo de opções do Lutris como JSON para o Lutris Deck.

Uso (o Rust chama exatamente assim):

    python3 -I -c "<este script>" -- wine linux

Regras:
- só JSON vai para o stdout; qualquer aviso vai para o stderr;
- o ambiente é limpo pelo Rust (`env::apply`), então não dependemos do shell;
- o script é somente leitura: não abre o Lutris, não lê `pga.db` e não inicia
  nenhum jogo.
"""

import gettext
import json
import sys


# O Lutris traduz os labels com `from gettext import gettext as _` no momento do
# import. Sem instalar o domínio antes, os textos saem em inglês.
gettext.bindtextdomain("lutris", "/usr/share/locale")
gettext.textdomain("lutris")

import gi  # noqa: E402

gi.require_version("Gtk", "3.0")

import lutris  # noqa: E402
from lutris import sysoptions  # noqa: E402
from lutris.runners import import_runner  # noqa: E402


TYPE_ALIASES = {
    "choice_with_entry": "choiceWithEntry",
    "choice_with_search": "choiceWithSearch",
    "command_line": "commandLine",
    "multiple_file": "multipleFile",
}


def _log(message):
    print("[schema] %s" % message, file=sys.stderr)


def _jsonable(value):
    """Converte valores que o `json` não conhece em string estável."""
    if value is None or isinstance(value, (str, int, float, bool)):
        return value
    return str(value)


def _resolve(raw, key):
    """Resolve um campo que pode ser callable.

    Devolve `(valor, dinâmico)`. Callables que falham viram `(None, True)` para
    a UI saber que o valor precisa ser preenchido no cliente.
    """
    value = raw.get(key)
    if not callable(value):
        return value, False
    try:
        return value(), False
    except Exception as error:  # noqa: BLE001 - schema de terceiros
        _log("%s: falha ao resolver %s: %s" % (raw.get("option"), key, error))
        return None, True


def _normalize_choices(choices):
    """Normaliza `[(label, value), ...]` para `[{"label": ..., "value": ...}]`."""
    if choices is None:
        return None
    if isinstance(choices, dict):
        choices = list(choices.items())
    normalized = []
    for item in choices:
        if isinstance(item, dict) and "label" in item and "value" in item:
            label = item["label"]
            value = item["value"]
        elif isinstance(item, (list, tuple)) and len(item) == 2:
            label, value = item
        else:
            label, value = item, item
        normalized.append({"label": str(label), "value": _jsonable(value)})
    return normalized


def _emit_option(raw, section, fallback_group):
    option = str(raw.get("option", ""))
    kind = raw.get("type") or "string"
    default, dynamic_default = _resolve(raw, "default")
    choices, dynamic_choices = _resolve(raw, "choices")
    return {
        "section": section,
        "option": option,
        "kind": str(TYPE_ALIASES.get(kind, kind)),
        "label": str(raw.get("label") or option),
        "help": str(raw.get("help") or ""),
        "group": str(raw.get("section") or fallback_group),
        "default": _jsonable(default),
        "choices": _normalize_choices(choices),
        "advanced": bool(raw.get("advanced", False)),
        "dynamicDefault": dynamic_default,
        "dynamicChoices": dynamic_choices,
    }


def _defaults_for(options):
    defaults = {}
    for raw in options or []:
        option = str(raw.get("option", ""))
        if not option:
            continue
        default, _ = _resolve(raw, "default")
        if default is not None:
            defaults[option] = _jsonable(default)
    return defaults


def _runner_label(cls, slug):
    # O Lutris exibe `human_name`; `name` é a property com o slug da classe.
    label = getattr(cls, "human_name", None)
    if not isinstance(label, str) or not label:
        label = getattr(cls, "name", None)
    if not isinstance(label, str) or not label:
        label = slug
    return label


def _runner_entry(slug):
    entry = {"slug": slug, "label": slug, "game": [], "runner": [], "error": None}
    try:
        cls = import_runner(slug)
        entry["label"] = _runner_label(cls, slug)
        entry["game"] = [
            _emit_option(raw, "game", "Jogo")
            for raw in (getattr(cls, "game_options", None) or [])
        ]
        entry["runner"] = [
            _emit_option(raw, slug, "Geral")
            for raw in (getattr(cls, "runner_options", None) or [])
        ]
    except Exception as error:  # noqa: BLE001 - um runner não derruba o catálogo
        _log("runner %s: %s" % (slug, error))
        entry["error"] = str(error)
    return entry


def _runner_defaults(slug, system_defaults):
    try:
        options = sysoptions.with_runner_overrides(slug)
    except Exception as error:  # noqa: BLE001 - slug antigo/desconhecido
        _log("defaults de %s: %s" % (slug, error))
        return dict(system_defaults)
    return _defaults_for(options)


def main():
    slugs = [argument for argument in sys.argv[1:] if argument != "--"]

    system = [
        _emit_option(raw, "system", "Sistema") for raw in sysoptions.system_options
    ]
    system_defaults = _defaults_for(sysoptions.system_options)

    runners = []
    system_defaults_by_runner = {}
    for slug in slugs:
        system_defaults_by_runner[slug] = _runner_defaults(slug, system_defaults)
        runners.append(_runner_entry(slug))

    payload = {
        "ok": True,
        "lutrisVersion": getattr(lutris, "__version__", None),
        "system": system,
        "systemDefaults": system_defaults,
        "systemDefaultsByRunner": system_defaults_by_runner,
        "runners": runners,
    }
    json.dump(payload, sys.stdout, ensure_ascii=False, default=str)


if __name__ == "__main__":
    main()
