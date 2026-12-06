import { CircleX, ExternalLink, LibraryBig, RefreshCw, Settings2 } from "lucide-react";
import { t } from "../lib/i18n";

export function Splash({ message = t("Lendo a biblioteca do Lutris") }: { message?: string }) {
  return (
    <div className="splash">
      <div className="splash__mark" aria-hidden="true">
        <span />
        <span />
        <span />
      </div>
      <p className="splash__word">Lutris Deck</p>
      <p className="splash__message">{message}</p>
      <div className="splash__bar" aria-hidden="true">
        <span />
      </div>
    </div>
  );
}

export function EmptyState({
  title,
  message,
  actionLabel,
  onAction,
}: {
  title: string;
  message: string;
  actionLabel: string;
  onAction: () => void;
}) {
  return (
    <div className="state">
      <span className="state__icon" aria-hidden="true">
        <LibraryBig size={30} strokeWidth={1.7} />
      </span>
      <h1>{title}</h1>
      <p>{message}</p>
      <button type="button" className="btn btn--primary" data-focusable onClick={onAction}>
        {actionLabel}
      </button>
    </div>
  );
}

export function ErrorScreen({
  title,
  message,
  details,
  onRetry,
  onOpenLutris,
  onSystem,
}: {
  title: string;
  message: string;
  details?: string;
  onRetry: () => void;
  onOpenLutris: () => void;
  onSystem: () => void;
}) {
  return (
    <div className="error-screen">
      <span className="state__icon state__icon--danger" aria-hidden="true">
        <CircleX size={34} strokeWidth={1.7} />
      </span>
      <h1>{title}</h1>
      <p>{message}</p>
      {details && <pre className="error-screen__details">{details}</pre>}
      <div className="error-screen__actions">
        <button type="button" className="btn btn--primary" data-focusable onClick={onRetry}>
          <RefreshCw size={17} aria-hidden="true" /> {t("Tentar novamente")}
        </button>
        <button type="button" className="btn btn--ghost" data-focusable onClick={onOpenLutris}>
          <ExternalLink size={17} aria-hidden="true" /> {t("Abrir Lutris")}
        </button>
        <button type="button" className="btn btn--ghost" data-focusable onClick={onSystem}>
          <Settings2 size={17} aria-hidden="true" /> {t("Ver diagnóstico")}
        </button>
      </div>
    </div>
  );
}
