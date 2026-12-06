import { t } from "../../lib/i18n";
export function SaveBar({
  count,
  disabled,
  disabledReason,
  onDiscard,
  onReview,
}: {
  count: number;
  disabled?: boolean;
  disabledReason?: string;
  onDiscard: () => void;
  onReview: () => void;
}) {
  return (
    <div className="savebar" role="region" aria-label={t("Alterações pendentes")}>
      <span className="savebar__count">
        {count === 1
          ? t("{count} alteração", { count })
          : t("{count} alterações", { count })}
      </span>
      {disabled && disabledReason && (
        <span className="savebar__hint">{disabledReason}</span>
      )}
      <div className="savebar__actions">
        <button type="button" className="btn btn--ghost" data-focusable onClick={onDiscard}>{t("Descartar")}</button>
        <button
          type="button"
          className="btn btn--primary"
          data-focusable
          disabled={disabled}
          onClick={onReview}
        >{t("Revisar e salvar")}</button>
      </div>
    </div>
  );
}
