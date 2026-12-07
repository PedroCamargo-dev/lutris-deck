import { X } from "lucide-react";
import type { ReactNode } from "react";
import type { ConfigEntry } from "../../lib/types";
import { t } from "../../lib/i18n";
import { OriginBadge } from "./OriginBadge";

export function OptionRow({
  entry,
  dirty,
  onRemove,
  children,
}: {
  entry: ConfigEntry;
  dirty: boolean;
  onRemove?: () => void;
  children: ReactNode;
}) {
  return (
    <div className={`option-row ${dirty ? "is-dirty" : ""}`} data-option={entry.option}>
      <div className="option-row__text">
        <div className="option-row__title">
          <span>{entry.label}</span>
          <OriginBadge origin={entry.origin} overridden={entry.overridden} />
          {dirty && <span className="option-row__dirty">{t("alterado")}</span>}
        </div>
        {entry.help && <p className="option-row__help">{entry.help}</p>}
        {entry.dynamicDefault && (entry.effective === null || entry.effective === undefined) && (
          <p className="option-row__help">{t("O padrão é dinâmico e não pôde ser resolvido; defina um valor.")}</p>
        )}
        {entry.dynamicChoices && !entry.choices?.length && (
          <p className="option-row__help">{t("As escolhas são dinâmicas; use o campo de texto.")}</p>
        )}
        <code className="option-row__key">{entry.section}.{entry.option}</code>
      </div>
      <div className="option-row__control">{children}</div>
      {onRemove && (
        <button
          type="button"
          className="btn btn--icon option-row__remove"
          data-focusable
          data-settings-remove
          aria-label={`Remover override de ${entry.label}`}
          onClick={onRemove}
        >
          <X size={18} aria-hidden="true" />
        </button>
      )}
    </div>
  );
}
