import { useEffect } from "react";
import { Play } from "lucide-react";
import { formatLastPlayed, formatPlaytime, gameMeta } from "../lib/format";
import type { Game, GlyphFamily, HomeData, LibraryIntent } from "../lib/types";
import { gradientFor, hasWideBanner, initials } from "../lib/visual";
import { EmptyState } from "./States";
import { GameCard } from "./GameCard";
import { Glyph } from "./Glyph";
import { Cover } from "./Cover";

export function Home({
  data,
  family,
  onPlay,
  onDetails,
  onFocusGame,
  onOpenLutris,
  onOpenGame,
  onOpenLibrary,
}: {
  data: HomeData;
  family: GlyphFamily;
  onPlay: (game: Game) => void;
  onDetails: (game: Game) => void;
  onFocusGame: (game: Game) => void;
  onOpenLutris: () => void;
  onOpenGame: (game: Game) => void;
  /** Abre a Biblioteca já filtrada pelos totais da Home. */
  onOpenLibrary?: (intent: LibraryIntent) => void;
}) {
  const hero =
    data.continuePlaying[0] ?? data.installed[0] ?? data.recent[0] ?? null;

  useEffect(() => {
    if (hero) onFocusGame(hero);
  }, [hero, onFocusGame]);

  if (!hero) {
    return (
      <div className="screen screen--home">
        <EmptyState
          title="Sua biblioteca está vazia"
          message="Adicione jogos no Lutris. O Deck lê a mesma biblioteca, sem duplicar nada."
          actionLabel="Abrir Lutris"
          onAction={onOpenLutris}
        />
      </div>
    );
  }

  const wideBanner = hasWideBanner(hero);
  const posterPath = wideBanner
    ? hero.coverPath !== hero.bannerPath
      ? hero.coverPath
      : null
    : (hero.coverPath ?? hero.bannerPath);
  const hasArt = Boolean(hero.coverPath || hero.bannerPath);

  return (
    <div className="screen screen--home" data-scroll-root>
      <section className="hero" aria-labelledby="hero-title">
        <div className="hero__art" style={{ background: gradientFor(hero.name) }}>
          {!hasArt && (
            <span className="hero__monogram" aria-hidden="true">
              {initials(hero.name)}
            </span>
          )}
          <Cover
            path={hero.bannerPath ?? hero.coverPath}
            version={hero.bannerVersion || hero.coverVersion}
            className={`hero__img${wideBanner ? "" : " hero__img--ambient"}`}
            eager
          />
        </div>
        <div className={`hero__scrim${wideBanner ? "" : " hero__scrim--ambient"}`} />
        <div className="hero__content">
          <h1 className="hero__title" id="hero-title">
            {hero.name}
          </h1>
          <div className="hero__meta">
            {gameMeta(hero).map((item, index) => (
              <span className="hero__meta-item" key={`${item}-${index}`}>
                {item}
              </span>
            ))}
          </div>
          <p className="hero__last">
            {hero.lastPlayed
              ? `Última sessão ${formatLastPlayed(hero.lastPlayed).toLowerCase()}`
              : "Ainda não jogado"}
            {hero.playtimeSeconds > 0
              ? ` · ${formatPlaytime(hero.playtimeSeconds)} no total`
              : ""}
          </p>
          <div className="hero__actions">
            <button
              type="button"
              className="btn btn--primary"
              data-focusable
              onClick={() => onPlay(hero)}
              disabled={!hero.installed}
            >
              <Play size={18} fill="currentColor" aria-hidden="true" />
              {hero.installed ? "Jogar" : "Não instalado"}
              {hero.installed && <Glyph button="confirm" family={family} size="sm" />}
            </button>
            <button
              type="button"
              className="btn btn--ghost"
              data-focusable
              onClick={() => onOpenGame(hero)}
            >
              Ver detalhes
              <Glyph button="context" family={family} size="sm" />
            </button>
          </div>
        </div>
        {posterPath && (
          <div className="hero__poster">
            <Cover
              path={posterPath}
              version={hero.coverVersion || hero.bannerVersion}
              eager
            />
          </div>
        )}
      </section>

      <div className="rows">
        {data.continuePlaying.length > 0 && (
          <Row
            title="Continuar jogando"
            games={data.continuePlaying}
            onPlay={onPlay}
            onDetails={onDetails}
            onFocusGame={onFocusGame}
          />
        )}
        {data.installed.length > 0 && (
          <Row
            title="Instalados"
            games={data.installed}
            total={data.counts.installed}
            onOpenLibrary={
              onOpenLibrary ? () => onOpenLibrary("installed") : undefined
            }
            onPlay={onPlay}
            onDetails={onDetails}
            onFocusGame={onFocusGame}
          />
        )}
        {data.favorites.length > 0 && (
          <Row
            title="Favoritos"
            games={data.favorites}
            total={data.counts.favorites}
            onOpenLibrary={
              onOpenLibrary ? () => onOpenLibrary("favorites") : undefined
            }
            onPlay={onPlay}
            onDetails={onDetails}
            onFocusGame={onFocusGame}
          />
        )}
        {data.recent.length > 0 && (
          <Row
            title="Recentes"
            games={data.recent}
            onPlay={onPlay}
            onDetails={onDetails}
            onFocusGame={onFocusGame}
          />
        )}
      </div>
    </div>
  );
}

function Row({
  title,
  games,
  total = games.length,
  onOpenLibrary,
  onPlay,
  onDetails,
  onFocusGame,
}: {
  title: string;
  games: Game[];
  /** Total real da fileira antes do preview; habilita “Ver todos”. */
  total?: number;
  onOpenLibrary?: () => void;
  onPlay: (game: Game) => void;
  onDetails: (game: Game) => void;
  onFocusGame: (game: Game) => void;
}) {
  const id = `row-${title.toLowerCase().replace(/\s+/g, "-")}`;
  const truncated = total > games.length;
  return (
    <section className="row" aria-labelledby={id}>
      <div className="row__head">
        <h2 id={id}>{title}</h2>
        <span className="row__count">
          {truncated ? `${games.length} de ${total}` : games.length}
        </span>
        {truncated && onOpenLibrary && (
          <button
            type="button"
            className="btn btn--ghost btn--sm"
            data-focusable
            style={{ marginLeft: "auto" }}
            onClick={onOpenLibrary}
          >
            Ver todos
          </button>
        )}
      </div>
      <div className="row__track">
        {games.map((game) => (
          <GameCard
            key={game.id}
            game={game}
            variant="row"
            onFocus={onFocusGame}
            onActivate={onPlay}
            onContext={onDetails}
          />
        ))}
      </div>
    </section>
  );
}
