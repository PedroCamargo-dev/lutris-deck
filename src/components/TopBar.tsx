import { Gamepad2, House, Info, Keyboard, LayoutGrid, SlidersHorizontal } from "lucide-react";
import { t } from "../lib/i18n";
import type { EnvironmentInfo, GlyphFamily, Route } from "../lib/types";

const tabs = [
  { route: "home", label: "Início", icon: House },
  { route: "library", label: "Biblioteca", icon: LayoutGrid },
  { route: "settings", label: "Ajustes", icon: SlidersHorizontal },
  { route: "system", label: "Sistema", icon: Info },
] satisfies Array<{ route: Route; label: "Início" | "Biblioteca" | "Ajustes" | "Sistema"; icon: typeof House }>;

const familyLabel: Record<GlyphFamily, string> = {
  xbox: "Xbox",
  playstation: "PlayStation",
  switch: "Switch",
  generic: "Controle",
  keyboard: "Teclado",
};

function familyName(family: GlyphFamily): string {
  if (family === "generic") return t("Controle");
  if (family === "keyboard") return t("Teclado");
  return familyLabel[family];
}

export function TopBar({
  route,
  onRoute,
  environment,
  family,
  demo,
  inert = false,
}: {
  route: Route;
  onRoute: (route: Route) => void;
  environment: EnvironmentInfo | null;
  family: GlyphFamily;
  demo: boolean;
  inert?: boolean;
}) {
  const installed = environment?.gameCount ?? 0;

  return (
    <header className="topbar" inert={inert ? true : undefined}>
      <div className="brand" aria-label="Lutris Deck">
        <svg viewBox="0 0 32 32" aria-hidden="true" className="brand__mark">
          <rect x="3" y="6" width="26" height="8" rx="4" />
          <rect x="7" y="18" width="18" height="8" rx="4" />
        </svg>
        <span className="brand__name">
          Lutris <span>Deck</span>
        </span>
      </div>

      <nav className="tabs" aria-label={t("Seções")}>
        {tabs.map((tab) => {
          const Icon = tab.icon;
          return (
            <button
              key={tab.route}
              type="button"
              className="tab"
              data-focusable
              aria-current={route === tab.route ? "page" : undefined}
              onClick={() => onRoute(tab.route)}
            >
              <Icon size={16} strokeWidth={1.9} aria-hidden="true" />
              {t(tab.label)}
            </button>
          );
        })}
      </nav>

      <div className="topbar__status">
        <span className="pill">
          <span className="dot" aria-hidden="true" />
          {installed} {installed === 1 ? t("jogo") : t("jogos")}
        </span>
        {demo && <span className="pill pill--demo">{t("Demonstração")}</span>}
        <span className="pill pill--controller">
          {family === "keyboard" ? (
            <Keyboard size={15} strokeWidth={1.9} aria-hidden="true" />
          ) : (
            <Gamepad2 size={15} strokeWidth={1.9} aria-hidden="true" />
          )}
          {familyName(family)}
        </span>
      </div>
    </header>
  );
}
