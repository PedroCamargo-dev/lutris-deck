import type { ReactNode } from "react";
import { ArrowLeft, ExternalLink, RotateCw } from "lucide-react";
import { t } from "../../lib/i18n";

export function SettingsHeader({
  title,
  subtitle,
  path,
  pathNote,
  actions,
  onBack,
  onOpenLutris,
  onReload,
}: {
  title: string;
  subtitle: string;
  path?: string;
  pathNote?: string;
  actions?: ReactNode;
  onBack: () => void;
  onOpenLutris: () => void;
  onReload?: () => void;
}) {
  return (
    <header className="settings__head">
      <button type="button" className="btn btn--ghost settings__back" data-focusable onClick={onBack}>
        <ArrowLeft size={17} aria-hidden="true" /> {t("Voltar")}
      </button>
      <div className="settings__titles">
        <h1>{title}</h1>
        <p>{subtitle}</p>
        {path && <code className="settings__path">{path}</code>}
        {pathNote && <span className="settings__path-note">{pathNote}</span>}
      </div>
      <div className="settings__actions">
        {actions}
        {onReload && (
          <button type="button" className="btn btn--ghost" data-focusable onClick={onReload} title={t("Recarrega o arquivo; com rascunho não salvo, pede confirmação")}>
            <RotateCw size={16} aria-hidden="true" /> {t("Recarregar")}
          </button>
        )}
        <button type="button" className="btn btn--ghost" data-focusable onClick={onOpenLutris}>
          <ExternalLink size={16} aria-hidden="true" /> {t("Abrir Lutris")}
        </button>
      </div>
    </header>
  );
}
