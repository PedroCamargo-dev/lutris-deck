import { Star } from "lucide-react";
import type { CSSProperties } from "react";
import { runnerLabel } from "../lib/format";
import { t } from "../lib/i18n";
import type { Game } from "../lib/types";
import { gradientFor, initials } from "../lib/visual";
import { Cover } from "./Cover";

export function GameCard({
  game,
  variant = "grid",
  style,
  onFocus,
  onActivate,
  onContext,
}: {
  game: Game;
  variant?: "grid" | "row";
  style?: CSSProperties;
  onFocus: (game: Game) => void;
  onActivate: (game: Game) => void;
  onContext: (game: Game) => void;
}) {
  const gradient = gradientFor(game.name);

  return (
    <button
      type="button"
      className={`game-card game-card--${variant}`}
      data-focusable
      data-game-id={game.id}
      data-grid-card={variant === "grid" ? "true" : undefined}
      style={style}
      aria-label={`${game.name}. ${runnerLabel(game)}${game.installed ? "" : `. ${t("Não instalado")}`}`}
      title={game.name}
      onClick={() => onActivate(game)}
      onFocus={() => onFocus(game)}
      onMouseEnter={() => onFocus(game)}
      onContextMenu={(event) => {
        event.preventDefault();
        onContext(game);
      }}
    >
      <span className="game-card__art">
        <span className="game-card__fallback" style={{ background: gradient }} aria-hidden="true">
          <span className="game-card__initial">{initials(game.name)}</span>
        </span>
        <Cover
          path={game.coverPath ?? game.bannerPath}
          version={game.coverVersion || game.bannerVersion}
          className="game-card__img"
        />
        {!game.installed && <span className="game-card__badge">{t("Não instalado")}</span>}
        {game.favorite && (
          <span className="game-card__fav" aria-label={t("Favorito")}>
            <Star size={13} fill="currentColor" strokeWidth={0} aria-hidden="true" />
          </span>
        )}
      </span>
      <span className="game-card__body">
        <span className="game-card__title">{game.name}</span>
        <span className="game-card__meta">
          {runnerLabel(game)}
          {game.year ? ` · ${game.year}` : ""}
        </span>
      </span>
    </button>
  );
}
