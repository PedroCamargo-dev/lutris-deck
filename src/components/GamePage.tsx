import {
  ArrowLeft,
  Download,
  ExternalLink,
  FolderOpen,
  Image,
  Play,
  Settings2,
  Trash2,
} from "lucide-react";
import { Cover } from "./Cover";
import {
  formatDuration,
  formatLastPlayed,
  formatPlaytime,
  gameMeta,
  runnerLabel,
  serviceLabel,
} from "../lib/format";
import { t } from "../lib/i18n";
import type { Game, SessionStats } from "../lib/types";
import { gradientFor, hasWideBanner, initials } from "../lib/visual";

export function GamePage({
  game,
  stats,
  onBack,
  onPlay,
  onChangeCover,
  onFetchIgdb,
  onOpenLutris,
  onOpenPath,
  onConfigure,
  onUninstall,
}: {
  game: Game;
  stats: SessionStats | null;
  onBack: () => void;
  onPlay: (game: Game) => void;
  onChangeCover: (game: Game) => void;
  onFetchIgdb: (game: Game) => void;
  onOpenLutris: () => void;
  onOpenPath: (path: string) => void;
  onConfigure: () => void;
  onUninstall: () => void;
}) {
  const service = serviceLabel(game.service);
  const wideBanner = hasWideBanner(game);
  const hasArt = Boolean(game.coverPath || game.bannerPath);

  return (
    <div className="screen screen--game game-page" data-scroll-root>
      <section className="game-page__banner">
        <div
          className="game-page__banner-art"
          style={{ background: gradientFor(game.name) }}
        >
          {!hasArt && (
            <span className="game-page__monogram" aria-hidden="true">
              {initials(game.name)}
            </span>
          )}
          <Cover
            path={game.bannerPath ?? game.coverPath}
            version={game.bannerVersion || game.coverVersion}
            className={`game-page__banner-img${wideBanner ? "" : " game-page__banner-img--ambient"}`}
            eager
          />
        </div>
        <div className={`game-page__scrim${wideBanner ? "" : " game-page__scrim--ambient"}`} />
        <button
          type="button"
          className="btn btn--ghost btn--sm game-page__back"
          data-focusable
          onClick={onBack}
        >
          <ArrowLeft size={16} aria-hidden="true" /> {t("Voltar")}
        </button>

        <div className="game-page__hero">
          <div
            className="game-page__cover"
            style={{ background: gradientFor(game.name) }}
          >
            <span aria-hidden="true">{initials(game.name)}</span>
            <Cover path={game.coverPath} version={game.coverVersion} />
          </div>

          <div className="game-page__info">
            <h1>{game.name}</h1>
            <p className="game-page__meta">{gameMeta(game).join(" · ")}</p>
            <div className="game-page__chips">
              <span className={`chip ${game.installed ? "chip--state" : ""}`}>
                {game.installed ? t("Instalado") : t("Não instalado")}
              </span>
              {game.favorite && <span className="chip">{t("Favorito")}</span>}
              {service && <span className="chip">{service}</span>}
            </div>
            <div className="game-page__actions">
              <button
                type="button"
                className="btn btn--primary game-page__play"
                data-focusable
                onClick={() => onPlay(game)}
                disabled={!game.installed}
              >
                <Play size={18} fill="currentColor" aria-hidden="true" />
                {game.installed ? t("Jogar") : t("Não instalado")}
              </button>
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                onClick={() => onChangeCover(game)}
              >
                <Image size={17} aria-hidden="true" /> {t("Trocar capa")}
              </button>
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                onClick={() => onFetchIgdb(game)}
              >
                <Download size={17} aria-hidden="true" /> {t("Baixar capa do IGDB")}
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
      </section>

      <div className="game-page__body">
        <section className="game-page__section">
          <h2>{t("Tempo jogado")}</h2>
          <dl className="game-page__stats">
            <div>
              <dt>{t("No Lutris")}</dt>
              <dd>{formatPlaytime(game.playtimeSeconds)}</dd>
            </div>
            <div>
              <dt>{t("Sessões do Deck")}</dt>
              <dd>
                {stats && stats.count > 0
                  ? stats.count === 1
                    ? t("{count} sessão", { count: stats.count })
                    : t("{count} sessões", { count: stats.count })
                  : t("Nenhuma sessão")}
              </dd>
            </div>
            <div>
              <dt>{t("Já sincronizado")}</dt>
              <dd>{stats && stats.syncedMs > 0 ? formatDuration(stats.syncedMs) : "—"}</dd>
            </div>
            <div>
              <dt>{t("Pendente de sincronizar")}</dt>
              <dd>{stats && stats.pendingMs > 0 ? formatDuration(stats.pendingMs) : t("Nada")}</dd>
            </div>
            <div>
              <dt>{t("Última sessão")}</dt>
              <dd>{formatLastPlayed(stats?.last?.endedAt ?? game.lastPlayed)}</dd>
            </div>
            <div>
              <dt>{t("Runner")}</dt>
              <dd>{runnerLabel(game)}</dd>
            </div>
            <div>
              <dt>{t("Plataforma")}</dt>
              <dd>{game.platform ?? "—"}</dd>
            </div>
            <div>
              <dt>{t("Ano")}</dt>
              <dd>{game.year ?? "—"}</dd>
            </div>
            <div>
              <dt>{t("Gêneros")}</dt>
              <dd>{game.genres.length > 0 ? game.genres.join(", ") : t("Sem gênero")}</dd>
            </div>
          </dl>
        </section>

        <section className="game-page__section">
          <h2>{t("Ações")}</h2>
          <div className="game-page__actions game-page__actions--stack">
            <button
              type="button"
              className="btn btn--ghost"
              data-focusable
              disabled={!game.directory}
              onClick={() => game.directory && onOpenPath(game.directory)}
            >
              <FolderOpen size={17} aria-hidden="true" /> {t("Abrir pasta")}
            </button>
            <button
              type="button"
              className="btn btn--ghost"
              data-focusable
              data-game-configure
              onClick={onConfigure}
            >
              <Settings2 size={17} aria-hidden="true" /> {t("Configurar")}
            </button>
            {game.coverPath && (
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                onClick={() => onOpenPath(game.coverPath as string)}
              >
                <Image size={17} aria-hidden="true" /> {t("Abrir arquivo da capa")}
              </button>
            )}
            <button
              type="button"
              className="btn btn--danger"
              data-focusable
              onClick={onUninstall}
            >
              <Trash2 size={17} aria-hidden="true" /> {t("Desinstalar no Lutris")}
            </button>
            <button
              type="button"
              className="btn btn--quiet"
              data-focusable
              onClick={onBack}
            >
              <ArrowLeft size={17} aria-hidden="true" /> {t("Voltar")}
            </button>
          </div>
          <p className="game-page__note">
            {t("“Configurar” edita apenas o arquivo deste jogo. As opções de runner e sistema mostradas ali também são gravadas neste arquivo, sem afetar os outros jogos. “Desinstalar” abre o Lutris para você decidir.")}
          </p>
        </section>
      </div>
    </div>
  );
}
