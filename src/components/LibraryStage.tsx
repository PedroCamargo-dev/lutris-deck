import { useEffect, useState } from "react";
import { ExternalLink, Info, Play, Settings2 } from "lucide-react";
import { api } from "../lib/api";
import {
  formatLastPlayed,
  formatPlaytime,
  gameMeta,
  serviceLabel,
} from "../lib/format";
import { t } from "../lib/i18n";
import type { Game, IgdbDetails } from "../lib/types";
import { gradientFor, hasWideBanner, initials } from "../lib/visual";
import { Cover } from "./Cover";

export function LibraryStage({
  game,
  onPlay,
  onDetails,
  onOpenLutris,
}: {
  game: Game;
  onPlay: (game: Game) => void;
  onDetails: (game: Game) => void;
  onOpenLutris: () => void;
}) {
  const service = serviceLabel(game.service);
  const wide = hasWideBanner(game);
  const hasArt = Boolean(game.bannerPath || game.coverPath);

  return (
    <section
      className="library-stage"
      style={{ background: gradientFor(game.name) }}
      aria-labelledby="library-stage-title"
    >
      <div className="library-stage__art" aria-hidden="true">
        {!hasArt && (
          <span className="library-stage__monogram">{initials(game.name)}</span>
        )}
        <Cover
          path={game.bannerPath ?? game.coverPath}
          version={game.bannerVersion || game.coverVersion}
          className={`library-stage__art-img${wide ? "" : " is-ambient"}`}
          eager
        />
      </div>
      <div className="library-stage__scrim" aria-hidden="true" />

      <div className="library-stage__content">
        <div className="library-stage__main">
          <div className="library-stage__cover">
            <span aria-hidden="true">{initials(game.name)}</span>
            <Cover path={game.coverPath} version={game.coverVersion} />
          </div>
          <div className="library-stage__info">
            <h1 id="library-stage-title">{game.name}</h1>
            <p className="library-stage__meta">{gameMeta(game).join(" · ")}</p>
            <div className="library-stage__chips">
              <span className={`chip ${game.installed ? "chip--state" : ""}`}>
                {game.installed ? t("Instalado") : t("Não instalado")}
              </span>
              {game.favorite && <span className="chip">{t("Favorito")}</span>}
              {service && <span className="chip">{service}</span>}
              {game.genres.slice(0, 2).map((genre) => (
                <span className="chip" key={genre}>
                  {genre}
                </span>
              ))}
            </div>
            <div className="library-stage__actions">
              <button
                type="button"
                className="btn btn--primary library-stage__play"
                data-focusable
                disabled={!game.installed}
                onClick={() => onPlay(game)}
              >
                <Play size={18} fill="currentColor" aria-hidden="true" />
                {game.installed ? t("Jogar") : t("Não instalado")}
              </button>
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                onClick={() => onDetails(game)}
              >
                <Info size={17} aria-hidden="true" /> {t("Detalhes")}
              </button>
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                onClick={onOpenLutris}
              >
                <ExternalLink size={17} aria-hidden="true" /> {t("Abrir no Lutris")}
              </button>
            </div>
          </div>
        </div>
        <IgdbDetailsPanel game={game} />
      </div>
    </section>
  );
}

function IgdbDetailsPanel({ game }: { game: Game }) {
  const [details, setDetails] = useState<IgdbDetails | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setDetails(null);
    const timer = window.setTimeout(() => {
      api
        .igdbDetails(game.id)
        .then((loaded) => {
          if (!cancelled) setDetails(loaded);
        })
        .catch(() => {
          if (!cancelled) {
            setDetails({
              state: "unavailable",
              igdbId: null,
              summary: null,
              rating: null,
              aggregatedRating: null,
              releaseYear: null,
              artwork: null,
              screenshots: [],
            });
          }
        })
        .finally(() => {
          if (!cancelled) setLoading(false);
        });
    }, 220);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [game.id]);

  if (loading) {
    return (
      <aside className="library-stage__panel" aria-busy="true">
        <p className="library-stage__panel-title">{t("Sobre")}</p>
        <div className="skeleton skeleton--panel" />
      </aside>
    );
  }

  if (details?.state === "found") {
    const score = details.aggregatedRating ?? details.rating;
    const images = [
      ...(details.artwork ? [details.artwork] : []),
      ...details.screenshots,
    ].slice(0, 3);
    return (
      <aside className="library-stage__panel">
        <div className="library-stage__panel-head">
          <p className="library-stage__panel-title">{t("Sobre")}</p>
          {score != null && (
            <span className="library-stage__rating">
              {t("Nota {score}", { score: Math.round(score) })}
            </span>
          )}
        </div>
        {details.summary && (
          <p className="library-stage__summary">{details.summary}</p>
        )}
        {images.length > 0 && (
          <div
            className={`library-stage__shots ${
              images.length === 1 ? "is-single" : ""
            }`}
          >
            {images.map((url) => (
              <img
                key={url}
                src={url}
                alt=""
                loading="lazy"
                referrerPolicy="no-referrer"
                onError={(event) => {
                  event.currentTarget.hidden = true;
                }}
              />
            ))}
          </div>
        )}
        {!details.summary && images.length === 0 && <LocalFacts game={game} />}
      </aside>
    );
  }

  return (
    <aside className="library-stage__panel">
      <div className="library-stage__panel-head">
        <p className="library-stage__panel-title">{t("Sobre")}</p>
        <Settings2 size={14} aria-hidden="true" />
      </div>
      <LocalFacts game={game} />
      <p className="library-stage__panel-note">
        {details?.state === "not_found"
          ? t("Sem detalhes do IGDB para este jogo.")
          : t("IGDB indisponível; mostrando dados locais.")}
      </p>
    </aside>
  );
}

function LocalFacts({ game }: { game: Game }) {
  return (
    <dl className="library-stage__facts">
      <div>
        <dt>{t("Tempo no Lutris")}</dt>
        <dd>{formatPlaytime(game.playtimeSeconds)}</dd>
      </div>
      <div>
        <dt>{t("Última sessão")}</dt>
        <dd>{formatLastPlayed(game.lastPlayed)}</dd>
      </div>
      {game.genres.length > 0 && (
        <div>
          <dt>{t("Gêneros")}</dt>
          <dd>{game.genres.join(", ")}</dd>
        </div>
      )}
    </dl>
  );
}
