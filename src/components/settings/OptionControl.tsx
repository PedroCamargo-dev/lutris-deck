import type { ConfigEntry } from "../../lib/types";
import { formatValue } from "../../lib/settings-draft";

export function OptionControl({ entry, value }: { entry: ConfigEntry; value: unknown }) {
  if (value === undefined) {
    return <span className="option-value is-unset">—</span>;
  }
  if (entry.kind === "bool") {
    return (
      <span className={`option-toggle ${value ? "is-on" : ""}`} aria-hidden="true">
        {value ? "Ligado" : "Desligado"}
      </span>
    );
  }
  if (entry.kind === "choice" || entry.kind === "choiceWithEntry" || entry.kind === "choiceWithSearch") {
    const choice = entry.choices?.find((item) => JSON.stringify(item.value) === JSON.stringify(value));
    return <span className="option-value">{choice?.label ?? formatValue(value)}</span>;
  }
  if (entry.kind === "mapping") {
    const count = value && typeof value === "object" ? Object.keys(value).length : 0;
    return <span className="option-value">{count} {count === 1 ? "chave" : "chaves"}</span>;
  }
  return <span className="option-value option-value--mono">{formatValue(value)}</span>;
}
