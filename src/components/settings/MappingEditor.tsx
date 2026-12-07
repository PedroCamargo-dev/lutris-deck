import { useEffect, useRef, useState } from "react";
import { ArrowRight, X } from "lucide-react";
import type { ConfigChange, Origin } from "../../lib/types";
import { t } from "../../lib/i18n";
import { OriginBadge } from "./OriginBadge";
import { TextPrompt } from "./TextPrompt";

interface Row {
  id: number;
  key: string;
  value: string;
}

type PromptState =
  | { kind: "add"; value: string }
  | { kind: "key"; id: number; value: string }
  | { kind: "value"; id: number; value: string };

export function MappingEditor({
  title,
  mode,
  section,
  option,
  value,
  origins,
  canRemoveKey,
  onApply,
  onClose,
}: {
  title: string;
  mode: "env" | "map";
  section: string;
  option: string;
  value: Record<string, unknown>;
  origins?: Record<string, Origin>;
  canRemoveKey?: (key: string) => boolean;
  onApply: (changes: ConfigChange[]) => void;
  onClose: () => void;
}) {
  const initialRef = useRef(
    new Map(
      Object.entries(value).map(([key, item]) => [
        key,
        typeof item === "string" ? item : String(item),
      ]),
    ),
  );
  const idRef = useRef(initialRef.current.size);
  const nextId = () => {
    idRef.current += 1;
    return idRef.current;
  };

  const [rows, setRows] = useState<Row[]>(() =>
    [...initialRef.current.entries()].map(([key, item], index) => ({
      id: index,
      key,
      value: item,
    })),
  );
  const [prompt, setPrompt] = useState<PromptState | null>(null);
  const panelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      panelRef.current
        ?.querySelector<HTMLElement>("[data-modal-close]")
        ?.focus();
    }, 60);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    if (prompt) return;
    const handler = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [onClose, prompt]);

  const setRow = (id: number, patch: Partial<Row>) => {
    setRows((current) =>
      current.map((row) => (row.id === id ? { ...row, ...patch } : row)),
    );
  };

  const removeRow = (id: number) => {
    setRows((current) => current.filter((row) => row.id !== id));
  };

  const keys = rows.map((row) => row.key.trim());
  const emptyKey = keys.some((key) => key === "");
  const duplicateKey = new Set(keys).size !== keys.length;
  const invalid = emptyKey || duplicateKey;

  const applyChanges = () => {
    if (invalid) return;
    if (mode === "env") {
      const changes: ConfigChange[] = [];
      const present = new Set(rows.map((row) => row.key.trim()));
      for (const key of initialRef.current.keys()) {
        if (!present.has(key) && canRemoveKey?.(key) !== false) {
          changes.push({
            section,
            key: option,
            subkey: key,
            value: null,
            remove: true,
          });
        }
      }
      for (const row of rows) {
        const key = row.key.trim();
        const before = initialRef.current.get(key);
        if (before === undefined || before !== row.value) {
          changes.push({
            section,
            key: option,
            subkey: key,
            value: row.value,
            remove: false,
          });
        }
      }
      onApply(changes);
    } else {
      const next: Record<string, string> = {};
      for (const row of rows) next[row.key.trim()] = row.value;
      onApply([
        { section, key: option, subkey: null, value: next, remove: false },
      ]);
    }
  };

  const applyPrompt = (raw: string) => {
    if (!prompt) return;
    const text = raw.trim();
    if (prompt.kind === "add") {
      if (!text) {
        setPrompt(null);
        return;
      }
      if (rows.some((row) => row.key === text)) {
        setPrompt(null);
        return;
      }
      const id = nextId();
      setRows((current) => [...current, { id, key: text, value: "" }]);
      setPrompt({ kind: "value", id, value: "" });
      return;
    }
    if (prompt.kind === "key") {
      if (!text || rows.some((row) => row.id !== prompt.id && row.key === text)) {
        setPrompt(null);
        return;
      }
      setRow(prompt.id, { key: text });
      setPrompt(null);
      return;
    }
    setRow(prompt.id, { value: raw });
    setPrompt(null);
  };

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={title}
    >
      <div className="modal-overlay__scrim" onClick={onClose} aria-hidden="true" />
      <div className="modal-panel mapping-editor" ref={panelRef}>
        <header className="modal-head">
          <h2 className="modal-title">{title}</h2>
          <code className="modal-path">{section}.{option}</code>
          <p className="modal-hint">
            {mode === "env"
              ? t("Cada variável é uma chave do mapa. Só as chaves alteradas são gravadas.")
              : t("O mapa inteiro substitui o valor atual ao salvar.")}
          </p>
        </header>

        <div className="mapping-list">
          {rows.map((row) => {
            const inherited =
              mode === "env" &&
              canRemoveKey !== undefined &&
              canRemoveKey(row.key) === false;
            return (
              <div className="mapping-row" key={row.id}>
                {inherited ? (
                  <span className="mapping-row__key mapping-row__key--static">
                    {row.key || t("(chave vazia)")}
                  </span>
                ) : (
                  <button
                    type="button"
                    className="mapping-row__key"
                    data-focusable
                    onClick={() =>
                      setPrompt({ kind: "key", id: row.id, value: row.key })
                    }
                  >
                    {row.key || t("(chave vazia)")}
                  </button>
                )}
                <span className="mapping-row__arrow" aria-hidden="true">
                  <ArrowRight size={14} />
                </span>
                <button
                  type="button"
                  className="mapping-row__value"
                  data-focusable
                  onClick={() =>
                    setPrompt({ kind: "value", id: row.id, value: row.value })
                  }
                >
                  {row.value || <span className="mapping-row__empty">{t("(vazio)")}</span>}
                </button>
                {mode === "env" && origins?.[row.key] && (
                  <OriginBadge origin={origins[row.key]} />
                )}
                {inherited ? (
                  <span className="mapping-row__note">
                    {t("herdado; só pode ser sobrescrito neste arquivo")}
                  </span>
                ) : (
                  <button
                    type="button"
                    className="btn btn--icon mapping-row__remove"
                    data-focusable
                    aria-label={t("Remover {key}", { key: row.key })}
                    onClick={() => removeRow(row.id)}
                  >
                    <X size={18} aria-hidden="true" />
                  </button>
                )}
              </div>
            );
          })}
          {rows.length === 0 && (
            <p className="modal-hint">{t("Nenhuma chave. Adicione a primeira.")}</p>
          )}
        </div>

        {invalid && (
          <p className="mapping-editor__error" role="alert">
            {duplicateKey
              ? t("Há chaves repetidas; corrija antes de aplicar.")
              : t("Chaves vazias não são aceitas.")}
          </p>
        )}

        <div className="modal-actions">
          <button
            type="button"
            className="btn btn--ghost"
            data-focusable
            onClick={() => setPrompt({ kind: "add", value: "" })}
          >{t("Adicionar")}</button>
          <button
            type="button"
            className="btn"
            data-focusable
            data-modal-close
            onClick={onClose}
          >{t("Cancelar")}</button>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            disabled={invalid}
            onClick={applyChanges}
          >{t("Aplicar")}</button>
        </div>
      </div>

      {prompt && (
        <TextPrompt
          key={prompt.kind === "add" ? "add" : `${prompt.kind}:${prompt.id}`}
          title={
            prompt.kind === "add"
              ? t("Adicionar chave")
              : prompt.kind === "key"
                ? t("Editar chave")
                : t("Editar valor")
          }
          description={
            prompt.kind === "value"
              ? t("Valor de {key}", { key: rows.find((row) => row.id === prompt.id)?.key ?? t("chave") })
              : undefined
          }
          value={prompt.value}
          allowEmpty={prompt.kind === "value"}
          onApply={applyPrompt}
          onCancel={() => setPrompt(null)}
        />
      )}
    </div>
  );
}
