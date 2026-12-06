import { useEffect, useRef } from "react";
import {
  CircleCheck,
  CircleX,
  ExternalLink,
  FileText,
  FolderOpen,
  Info,
  Play,
  X,
} from "lucide-react";
import { Cover } from "./Cover";
import {
  formatDuration,
  formatLastPlayed,
  formatPlaytime,
  gameMeta,
  runnerLabel,
} from "../lib/format";
import { t } from "../lib/i18n";
import type { Game, RunningInfo, ToastMessage } from "../lib/types";
import { gradientFor, initials } from "../lib/visual";

export function QuickPanel({
  game,
  onClose,
  onPlay,
  onOpenLutris,
  onOpenPath,
}: {
  game: Game;
  onClose: () => void;
  onPlay: (game: Game) => void;
  onOpenLutris: () => void;
  onOpenPath: (path: string) => void;
}) {
  const panelRef = useRef<HTMLElement>(null);

  useEffect(() => {
    const frame = window.requestAnimationFrame(() => {
      panelRef.current?.querySelector<HTMLElement>("[data-focusable]")?.focus();
    });
    return () => window.cancelAnimationFrame(frame);
  }, []);

  return (
    <>
      <div className="panel-scrim" onClick={onClose} aria-hidden="true" />
      <aside
        className="quick-panel"
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-label={t("Detalhes de {name}", { name: game.name })}
      >
        <div className="quick-panel__head">
          <div
            className="quick-panel__cover"
            style={{ background: gradientFor(game.name) }}
          >
            <span aria-hidden="true">{initials(game.name)}</span>
            <Cover
              path={game.coverPath ?? game.bannerPath}
              version={game.coverVersion || game.bannerVersion}
            />
          </div>
          <div className="quick-panel__title">
            <h2>{game.name}</h2>
            <p>{gameMeta(game).join(" · ")}</p>
            <div className="quick-panel__chips">
              <span className="chip chip--state">
                {game.installed ? t("Instalado") : t("Não instalado")}
              </span>
              {game.favorite && <span className="chip">{t("Favorito")}</span>}
            </div>
          </div>
        </div>

        <div className="quick-panel__actions">
          {game.installed ? (
            <button type="button" className="btn btn--primary" data-focusable onClick={() => onPlay(game)}>
              <Play size={17} fill="currentColor" aria-hidden="true" /> {t("Jogar")}
            </button>
          ) : (
            <button type="button" className="btn btn--primary" data-focusable onClick={onOpenLutris}>
              <ExternalLink size={17} aria-hidden="true" /> {t("Abrir no Lutris")}
            </button>
          )}
          <button type="button" className="btn btn--ghost" data-focusable onClick={onOpenLutris}>
            <ExternalLink size={17} aria-hidden="true" /> {t("Abrir no Lutris")}
          </button>
          {game.directory && (
            <button
              type="button"
              className="btn btn--ghost"
              data-focusable
              onClick={() => onOpenPath(game.directory as string)}
            >
              <FolderOpen size={17} aria-hidden="true" /> {t("Abrir pasta")}
            </button>
          )}
          {game.configPath && (
            <button
              type="button"
              className="btn btn--ghost"
              data-focusable
              onClick={() => onOpenPath(game.configPath as string)}
            >
              <FileText size={17} aria-hidden="true" /> {t("Abrir config")}
            </button>
          )}
          <button type="button" className="btn btn--quiet" data-focusable onClick={onClose}>
            <X size={17} aria-hidden="true" /> {t("Fechar")}
          </button>
        </div>

        <dl className="quick-panel__facts">
          <div>
            <dt>{t("Runner")}</dt>
            <dd>{runnerLabel(game)}</dd>
          </div>
          <div>
            <dt>{t("Tempo jogado")}</dt>
            <dd>{formatPlaytime(game.playtimeSeconds)}</dd>
          </div>
          <div>
            <dt>{t("Última sessão")}</dt>
            <dd>{formatLastPlayed(game.lastPlayed)}</dd>
          </div>
          <div>
            <dt>{t("Plataforma")}</dt>
            <dd>{game.platform ?? "—"}</dd>
          </div>
          <div>
            <dt>{t("Pasta")}</dt>
            <dd className="mono">{game.directory ?? "—"}</dd>
          </div>
          <div>
            <dt>{t("Config")}</dt>
            <dd className="mono">{game.configPath ?? "—"}</dd>
          </div>
        </dl>

        <p className="quick-panel__note">
          {t("Ajustes por jogo, runner e globais chegam no Marco 3. O que não está aqui abre no Lutris, sem inventar suporte.")}
        </p>
      </aside>
    </>
  );
}

export function LaunchOverlay({ game }: { game: Game }) {
  return (
    <div className="launch" aria-live="polite" aria-busy="true">
      <div
        className="launch__art"
        style={{ background: gradientFor(game.name) }}
      >
        <Cover
          path={game.bannerPath ?? game.coverPath}
          version={game.bannerVersion || game.coverVersion}
          eager
        />
      </div>
      <div className="launch__box">
        <span className="launch__eyebrow" aria-hidden="true">
          Lutris Deck
        </span>
        <h2>{game.name}</h2>
        <p>{t("Preparando o jogo. O Deck vai soltar o controle.")}</p>
        <div className="launch__bar" aria-hidden="true">
          <span />
        </div>
      </div>
    </div>
  );
}

export function ToastStack({
  toasts,
  onDismiss,
}: {
  toasts: ToastMessage[];
  onDismiss: (id: number) => void;
}) {
  if (toasts.length === 0) return null;
  return (
    <div className="toasts" data-focus-scope="off" aria-live="polite">
      {toasts.map((toast) => {
        const Icon =
          toast.tone === "success" ? CircleCheck : toast.tone === "danger" ? CircleX : Info;
        return (
          <div className={`toast toast--${toast.tone}`} key={toast.id} role="status">
            <Icon size={19} strokeWidth={1.8} aria-hidden="true" />
            <div className="toast__body">
              <p className="toast__title">{toast.title}</p>
              {toast.detail && <p className="toast__detail">{toast.detail}</p>}
              {toast.action && (
                <button type="button" className="toast__action" onClick={toast.action.onClick}>
                  {toast.action.label}
                </button>
              )}
            </div>
            <button
              type="button"
              className="toast__close"
              aria-label={t("Fechar aviso")}
              onClick={() => onDismiss(toast.id)}
            >
              <X size={15} aria-hidden="true" />
            </button>
          </div>
        );
      })}
    </div>
  );
}

export function RunningBanner({
  game,
  onReturn,
  onStop,
  inert = false,
}: {
  game: RunningInfo;
  onReturn: () => void;
  onStop: () => void;
  inert?: boolean;
}) {
  return (
    <div
      className="running-banner"
      role="status"
      inert={inert ? true : undefined}
    >
      <span className="running-banner__dot" aria-hidden="true" />
      <div className="running-banner__text">
        <strong>{game.name}</strong>
        <span>{t("em execução")}</span>
      </div>
      <div className="running-banner__actions">
        <button
          type="button"
          className="btn btn--ghost btn--sm"
          data-focusable
          onClick={onReturn}
        >
          {t("Voltar ao jogo")}
        </button>
        <button
          type="button"
          className="btn btn--danger btn--sm"
          data-focusable
          onClick={onStop}
        >
          {t("Encerrar")}
        </button>
      </div>
      <p className="running-banner__hint">
        {t("Segure Guide para alternar o Deck")}
      </p>
    </div>
  );
}

export function SessionSummary({ durationMs }: { durationMs: number }) {
  return <span>{formatDuration(durationMs)}</span>;
}
