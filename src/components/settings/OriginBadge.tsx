import { t } from "../../lib/i18n";
import type { MessageKey } from "../../lib/i18n";
import type { Origin } from "../../lib/types";

const labels: Record<Origin, MessageKey> = {
  game: "Jogo",
  runner: "Runner",
  system: "Sistema",
  default: "Padrão",
  unset: "Não definido",
};

export function OriginBadge({ origin, overridden }: { origin: Origin; overridden?: boolean }) {
  return (
    <span className={`origin origin--${origin}`} title={overridden ? t("Há um override neste arquivo") : undefined}>
      {t(labels[origin])}
      {overridden && <span className="origin__override">{t("override")}</span>}
    </span>
  );
}
