import { useEffect, useState } from "react";
import { Download, ExternalLink, Info, Play, Settings2 } from "lucide-react";
import { api } from "../lib/api";
import { errorText } from "../lib/errors";
import {
  formatLastPlayed,
  formatPlaytime,
  gameMeta,
  serviceLabel,
} from "../lib/format";
import { t } from "../lib/i18n";
import type { Game, IgdbDetails, ToastMessage } from "../lib/types";
import { gradientFor, initials } from "../lib/visual";
import { Cover } from "./Cover";

export function LibraryStage({
  game,
  onPlay,
  onDetails,
  onOpenLutris,
  onRefreshLibrary,
  onToast,
}: {
  game: Game;
  onPlay: (game: Game) => void;
  onDetails: (game: Game) => void;
  onOpenLutris: () => void;
  onRefreshLibrary: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
  const service = serviceLabel(game.service);
  const [artWidth, setArtWidth] = useState<number | null>(null);
  const hasArt = Boolean(game.bannerPath || game.coverPath);

  useEffect(() => {
    setArtWidth(null);
  }, [game.bannerPath, game.bannerVersion, game.id]);

  // Banners antigos do Lutris costumam ter 184x69; nesse caso o palco usa a
  // capa ambiente (desfocada) em vez de ampliar uma imagem minúscula.
  const wide = artWidth != null && artWidth >= 960;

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
          onNaturalSize={(width) => setArtWidth(width)}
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
        <IgdbDetailsPanel
          game={game}
          onRefreshLibrary={onRefreshLibrary}
          onToast={onToast}
        />
      </div>
    </section>
  );
}

function IgdbDetailsPanel({
  game,
  onRefreshLibrary,
  onToast,
}: {
  game: Game;
  onRefreshLibrary: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
  const [details, setDetails] = useState<IgdbDetails | null>(null);
  const [loading, setLoading] = useState(true);
  const [applyingArt, setApplyingArt] = useState(false);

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

  const applyArt = async (url: string) => {
    setApplyingArt(true);
    try {
      await api.fetchIgdbBanner(game.id, url);
      onToast({
        tone: "success",
        title: t("Arte do IGDB aplicada"),
        detail: t("O banner anterior foi salvo em backup."),
      });
      onRefreshLibrary();
    } catch (cause) {
      onToast({
        tone: "danger",
        title: t("Não foi possível baixar a arte do IGDB"),
        detail: errorText(cause),
      });
    } finally {
      setApplyingArt(false);
    }
  };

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
    ].slice(0, 4);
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
          <>
            <div
              className={`library-stage__shots ${
                images.length === 1 ? "is-single" : ""
              }`}
            >
              {images.map((url) => (
                <button
                  key={url}
                  type="button"
                  className="library-stage__shot"
                  data-focusable
                  disabled={applyingArt}
                  title={t("Usar esta imagem no palco")}
                  onClick={() => applyArt(url)}
                >
                  <img
                    src={url}
                    alt=""
                    loading="lazy"
                    referrerPolicy="no-referrer"
                    onError={(event) => {
                      event.currentTarget.hidden = true;
                    }}
                  />
                  <span className="library-stage__shot-action">
                    <Download size={12} aria-hidden="true" />
                    {applyingArt ? t("Baixando…") : t("Usar")}
                  </span>
                </button>
              ))}
            </div>
            <p className="library-stage__shot-note">
              {t("Clique em uma imagem para baixá-la e usá-la no palco.")}
            </p>
          </>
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
