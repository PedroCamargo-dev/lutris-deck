import type { Origin } from "../../lib/types";

const labels: Record<Origin, string> = {
  game: "Jogo",
  runner: "Runner",
  system: "Sistema",
  default: "Padrão",
  unset: "Não definido",
};

export function OriginBadge({ origin, overridden }: { origin: Origin; overridden?: boolean }) {
  return (
    <span className={`origin origin--${origin}`} title={overridden ? "Há um override neste arquivo" : undefined}>
      {labels[origin]}
      {overridden && <span className="origin__override">override</span>}
    </span>
  );
}
