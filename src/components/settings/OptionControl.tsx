import type { ConfigEntry } from "../../lib/types";
import { t } from "../../lib/i18n";
import { formatValue } from "../../lib/settings-draft";

function choiceLabel(entry: ConfigEntry, value: unknown): string {
  const choice = entry.choices?.find(
    (item) => JSON.stringify(item.value) === JSON.stringify(value),
  );
  return choice?.label ?? formatValue(value);
}

function isUnset(value: unknown): boolean {
  return value === undefined || value === null;
}

function valueText(value: unknown): string {
  if (isUnset(value)) return t("Herdado");
  const text = formatValue(value);
  return text === "" ? t("(vazio)") : text;
}

function ValueButton({
  text,
  mono,
  unset,
  dirty,
  onClick,
}: {
  text: string;
  mono?: boolean;
  unset?: boolean;
  dirty?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className={`option-value ${mono ? "option-value--mono" : ""} ${
        unset ? "is-unset" : ""
      } ${dirty ? "is-dirty" : ""}`}
      data-focusable
      onClick={onClick}
    >
      <span className="option-value__text">{text}</span>
    </button>
  );
}

export function OptionControl({
  entry,
  value,
  dirty,
  onToggle,
  onRequestText,
  onRequestChoice,
  onRequestMapping,
  onPickPath,
}: {
  entry: ConfigEntry;
  value: unknown;
  dirty: boolean;
  onToggle: (next: boolean) => void;
  onRequestText: (mode: "text" | "number") => void;
  onRequestChoice: () => void;
  onRequestMapping: () => void;
  onPickPath: () => void;
}) {
  if (entry.kind === "bool") {
    const inherited =
      isUnset(value) ||
      (!dirty && (entry.local === null || entry.local === undefined));
    return (
      <button
        type="button"
        role="switch"
        aria-checked={Boolean(value)}
        aria-label={entry.label}
        className={`option-toggle ${value ? "is-on" : ""} ${
          inherited ? "is-unset" : ""
        } ${dirty ? "is-dirty" : ""}`}
        data-focusable
        onClick={() => onToggle(!value)}
      >
        {value ? t("Ligado") : t("Desligado")}
        {inherited && <span className="option-toggle__inherited">{t("herdado")}</span>}
      </button>
    );
  }

  if (
    entry.kind === "choice" ||
    entry.kind === "choiceWithEntry" ||
    entry.kind === "choiceWithSearch"
  ) {
    return (
      <ValueButton
        text={isUnset(value) ? t("Herdado") : choiceLabel(entry, value)}
        unset={isUnset(value)}
        dirty={dirty}
        onClick={onRequestChoice}
      />
    );
  }

  if (entry.kind === "mapping") {
    const count =
      value && typeof value === "object" ? Object.keys(value).length : 0;
    return (
      <ValueButton
        text={
          count === 1
            ? t("Editar mapa ({count} chave)", { count })
            : t("Editar mapa ({count} chaves)", { count })
        }
        dirty={dirty}
        onClick={onRequestMapping}
      />
    );
  }

  if (
    entry.kind === "file" ||
    entry.kind === "directory" ||
    entry.kind === "folder"
  ) {
    return (
      <div className={`option-control ${dirty ? "is-dirty" : ""}`}>
        <span
          className={`option-value option-value--mono ${
            isUnset(value) ? "is-unset" : ""
          }`}
        >
          <span className="option-value__text">{valueText(value)}</span>
        </span>
        <button
          type="button"
          className="btn btn--ghost btn--compact"
          data-focusable
          onClick={onPickPath}
        >{t("Escolher…")}</button>
        <button
          type="button"
          className="btn btn--ghost btn--compact"
          data-focusable
          onClick={() => onRequestText("text")}
        >{t("Digitar")}</button>
      </div>
    );
  }

  if (entry.kind === "range") {
    return (
      <ValueButton
        text={valueText(value)}
        mono
        unset={isUnset(value)}
        dirty={dirty}
        onClick={() => onRequestText("number")}
      />
    );
  }

  return (
    <ValueButton
      text={valueText(value)}
      mono
      unset={isUnset(value)}
      dirty={dirty}
      onClick={() => onRequestText("text")}
    />
  );
}
