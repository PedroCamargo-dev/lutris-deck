import { useEffect, useRef } from "react";
import { ArrowRight } from "lucide-react";
import { t } from "../../lib/i18n";
import type { DiffRow } from "../../lib/settings-draft";

export function DiffModal({
  rows,
  saving,
  blockedReason,
  onConfirm,
  onClose,
}: {
  rows: DiffRow[];
  saving: boolean;
  blockedReason?: string;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const panelRef = useRef<HTMLDivElement>(null);
  const blocked = Boolean(blockedReason);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      panelRef.current
        ?.querySelector<HTMLElement>("[data-modal-close]")
        ?.focus();
    }, 60);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || saving) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [onClose, saving]);

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={t("Revisar alterações")}
    >
      <div className="modal-overlay__scrim" onClick={saving ? undefined : onClose} aria-hidden="true" />
      <div className="modal-panel diff-modal" ref={panelRef}>
        <header className="modal-head">
          <h2 className="modal-title">{t("Revisar alterações")}</h2>
          <p className="modal-hint">
            {rows.length === 1
              ? t("1 alteração será gravada no arquivo.")
              : t("{count} alterações serão gravadas no arquivo.", { count: rows.length })}
          </p>
        </header>

        <div className="diff-list">
          {rows.map((row) => (
            <div className={`diff-row ${row.remove ? "is-remove" : ""}`} key={row.key}>
              <span className="diff-row__label">{row.label}</span>
              <span className="diff-row__change">
                <span className="diff-row__before">{row.before}</span>
                <span className="diff-row__arrow" aria-hidden="true">
                  <ArrowRight size={14} />
                </span>
                <span className="diff-row__after">{row.after}</span>
              </span>
            </div>
          ))}
          {rows.length === 0 && <p className="modal-hint">{t("Nada para salvar.")}</p>}
        </div>

        <div className="modal-actions">
          {blockedReason && (
            <p className="modal-hint modal-hint--warn">{blockedReason}</p>
          )}
          <button
            type="button"
            className="btn"
            data-focusable
            data-modal-close
            disabled={saving}
            onClick={onClose}
          >
            {t("Cancelar")}
          </button>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            disabled={saving || blocked || rows.length === 0}
            onClick={onConfirm}
          >
            {saving ? "Salvando…" : "Aplicar"}
          </button>
        </div>
      </div>
    </div>
  );
}
