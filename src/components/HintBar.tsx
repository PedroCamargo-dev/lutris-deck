import { Glyph } from "./Glyph";
import { t } from "../lib/i18n";
import type { MessageKey } from "../lib/i18n";
import type {
  ControllerMap,
  GlyphButton,
  GlyphFamily,
  PhysicalButton,
  Route,
} from "../lib/types";

type Hint = [GlyphButton, MessageKey];

const physicalFor = (
  controller: ControllerMap | null | undefined,
  action: GlyphButton,
): PhysicalButton | undefined => controller?.[action];

export function HintBar({
  family,
  route,
  zone,
  panelOpen,
  launching,
  controller,
  libraryInstalled = true,
}: {
  family: GlyphFamily;
  route: Route;
  zone: "nav" | "grid";
  panelOpen: boolean;
  launching: boolean;
  controller?: ControllerMap | null;
  libraryInstalled?: boolean;
}) {
  if (launching) {
    return (
      <footer className="hintbar" data-focus-scope="off">
        <span className="hintbar__launching">
          <span className="pulse" aria-hidden="true" />
          {t("Preparando o jogo. O Deck solta o controle agora.")}
        </span>
      </footer>
    );
  }

  let hints: Hint[];
  if (panelOpen) {
    hints = [
      ["confirm", "Abrir"],
      ["back", "Fechar"],
      ["lb", "Seções"],
    ];
  } else if (route === "game") {
    hints = [
      ["confirm", "Abrir"],
      ["back", "Voltar"],
      ["menu", "Sistema"],
    ];
  } else if (route === "settings") {
    hints = [
      ["confirm", "Editar"],
      ["back", "Voltar"],
      ["context", "Remover"],
      ["secondary", "Histórico"],
      ["lb", "Seção"],
      ["rb", "Seção"],
    ];
  } else if (route === "add") {
    hints = [
      ["confirm", "Abrir"],
      ["back", "Voltar"],
      ["lb", "Seção"],
      ["rb", "Seção"],
    ];
  } else if (route === "runners") {
    hints = [
      ["confirm", "Abrir"],
      ["back", "Voltar"],
    ];
  } else if (route === "system") {
    hints = [
      ["confirm", "Abrir"],
      ["back", "Voltar"],
      ["lb", "Seções"],
    ];
  } else {
    hints = [
      [
        "confirm",
        route === "home" || route === "library"
          ? libraryInstalled
            ? "Jogar"
            : "Detalhes"
          : "Abrir",
      ],
      ["back", "Voltar"],
      ["context", "Detalhes"],
    ];
    if (route === "library") hints.push(["secondary", "Buscar"]);
    hints.push(["lb", "Seções"], ["menu", "Sistema"]);
  }

  if (zone === "grid" && !panelOpen && route === "library") {
    hints.splice(2, 0, ["lt", "Página"]);
  }

  return (
    <footer className="hintbar" data-focus-scope="off">
      <div className="hintbar__hints">
        <span className="hint">
          <span className="glyph glyph--sm glyph--dpad">
            <DPadGlyph />
          </span>
          <span className="hint__label">{t("Navegar")}</span>
        </span>
        {hints.map(([button, label]) => (
          <span className="hint" key={`${button}-${label}`}>
            <Glyph
              button={button}
              family={family}
              size="sm"
              physical={physicalFor(controller, button)}
            />
            <span className="hint__label">{t(label)}</span>
          </span>
        ))}
      </div>
      <div className="hintbar__end">
        <span className="hintbar__family">{family === "keyboard" ? t("Teclado e mouse") : t("Controle")}</span>
        <span className="hintbar__version">Lutris Deck</span>
      </div>
    </footer>
  );
}

function DPadGlyph() {
  return (
    <svg viewBox="0 0 20 20" className="glyph__svg glyph__svg--dpad" aria-hidden="true">
      <path d="M10 3.5v13M3.5 10h13" />
      <path d="M7.6 5.9 10 3.5l2.4 2.4M7.6 14.1 10 16.5l2.4-2.4M5.9 7.6 3.5 10l2.4 2.4M14.1 7.6 16.5 10l-2.4 2.4" />
    </svg>
  );
}
