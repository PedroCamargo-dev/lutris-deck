import { useEffect, useRef } from "react";
import type { Choice } from "../../lib/types";
import { t } from "../../lib/i18n";
import { formatValue } from "../../lib/settings-draft";

function sameValue(left: unknown, right: unknown): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export function ChoiceModal({
  title,
  choices,
  current,
  allowCustom,
  onPick,
  onCustom,
  onClose,
}: {
  title: string;
  choices: Choice[];
  current?: unknown;
  allowCustom?: boolean;
  onPick: (value: unknown) => void;
  onCustom?: () => void;
  onClose: () => void;
}) {
  const panelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      const panel = panelRef.current;
      if (!panel) return;
      const first =
        panel.querySelector<HTMLElement>("[data-choice-first]") ??
        panel.querySelector<HTMLElement>("[data-modal-close]");
      first?.focus();
    }, 60);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [onClose]);

  return (
    <div className="modal-overlay" role="dialog" aria-modal="true" aria-label={title}>
      <div className="modal-overlay__scrim" onClick={onClose} aria-hidden="true" />
      <div className="modal-panel choice-modal" ref={panelRef}>
        <header className="modal-head">
          <h2 className="modal-title">{title}</h2>
        </header>

        <div className="choice-list">
          {choices.map((choice, index) => {
            const selected = sameValue(choice.value, current);
            return (
              <button
                key={`${choice.label}-${index}`}
                type="button"
                className="choice-option"
                data-focusable
                data-choice-first={index === 0 ? "true" : undefined}
                aria-current={selected ? "true" : undefined}
                onClick={() => onPick(choice.value)}
              >
                <span className="choice-option__label">{choice.label}</span>
                {selected && <span className="choice-option__current">{t("atual")}</span>}
              </button>
            );
          })}
          {choices.length === 0 && (
            <p className="modal-hint">{t("Nenhuma escolha disponível.")}</p>
          )}
          {allowCustom && (
            <button
              type="button"
              className="choice-option choice-option--custom"
              data-focusable
              onClick={onCustom}
            >
              <span className="choice-option__label">{t("Personalizado…")}</span>
            </button>
          )}
        </div>

        <p className="modal-hint">
          {t("O valor atual aparece marcado. {value}.", { value: formatValue(current) })}
        </p>

        <div className="modal-actions">
          <button
            type="button"
            className="btn"
            data-focusable
            data-modal-close
            onClick={onClose}
          >
            {t("Cancelar")}
          </button>
        </div>
      </div>
    </div>
  );
}
