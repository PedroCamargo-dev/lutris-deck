import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ACCENTS, ROWS } from "../SearchOverlay";

const SYMBOLS = ["=", ":", "/", "\\", ".", "_", "-", "+", ";", ",", '"', "'"];

function accepts(mode: "text" | "number" | "path", char: string): boolean {
  if (mode === "number") return "0123456789-.,".includes(char);
  if (mode === "path") return "/~.-_".includes(char) || /[A-Za-z0-9 ]/.test(char);
  return true;
}

export function TextPrompt({
  title,
  description,
  value: initial,
  mode = "text",
  multiline = false,
  allowEmpty = false,
  onApply,
  onCancel,
}: {
  title: string;
  description?: string;
  value: string;
  mode?: "text" | "number" | "path";
  multiline?: boolean;
  allowEmpty?: boolean;
  onApply: (value: string) => void;
  onCancel: () => void;
}) {
  const [value, setValue] = useState(initial);
  const panelRef = useRef<HTMLDivElement>(null);

  const append = useCallback(
    (char: string) => {
      if (!accepts(mode, char)) return;
      setValue((current) => current + char);
    },
    [mode],
  );

  const backspace = useCallback(() => {
    setValue((current) => current.slice(0, -1));
  }, []);

  const apply = useCallback(() => {
    if (value === "" && !allowEmpty) return;
    if (mode === "number" && value.trim() !== "") {
      const parsed = Number(value.replace(",", "."));
      if (Number.isNaN(parsed)) return;
    }
    onApply(value);
  }, [allowEmpty, mode, onApply, value]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      panelRef.current
        ?.querySelector<HTMLElement>("[data-text-first]")
        ?.focus();
    }, 60);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Enter" && multiline && (event.ctrlKey || event.metaKey)) {
        event.preventDefault();
        event.stopPropagation();
        apply();
        return;
      }
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      if (event.key === "Enter") {
        event.preventDefault();
        event.stopPropagation();
        if (multiline) {
          setValue((current) => current + "\n");
        } else {
          apply();
        }
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onCancel();
        return;
      }
      if (event.key === "Backspace") {
        event.preventDefault();
        event.stopPropagation();
        backspace();
        return;
      }
      if (event.key.length === 1) {
        event.preventDefault();
        event.stopPropagation();
        append(event.key);
      }
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [append, apply, backspace, multiline, onCancel]);

  const placeholder = useMemo(() => {
    if (mode === "number") return "0";
    if (mode === "path") return "~/caminho";
    return "Digite o valor";
  }, [mode]);

  return (
    <div
      className="search-overlay prompt-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={title}
    >
      <div className="search-overlay__scrim" onClick={onCancel} aria-hidden="true" />
      <div className="search-panel prompt-panel" ref={panelRef}>
        <header className="prompt-head">
          <h2 className="prompt-title">{title}</h2>
          {description && <p className="prompt-description">{description}</p>}
        </header>

        <div className={`search-display prompt-display ${multiline ? "prompt-display--multiline" : ""}`}>
          <span className={`search-display__value prompt-display__value ${value ? "" : "is-empty"}`}>
            {value || placeholder}
          </span>
          <span className="search-display__caret" aria-hidden="true" />
        </div>
        {mode === "number" && (
          <p className="prompt-hint">Números, vírgula e ponto. Aplicar valida o valor.</p>
        )}

        <div className="search-accents prompt-symbols" aria-label="Símbolos">
          {SYMBOLS.map((symbol) => (
            <button
              key={symbol}
              type="button"
              className="search-key search-key--accent"
              data-focusable
              onClick={() => append(symbol)}
            >
              {symbol}
            </button>
          ))}
        </div>

        <div className="search-accents" aria-label="Acentos">
          {ACCENTS.map((letter) => (
            <button
              key={letter}
              type="button"
              className="search-key search-key--accent"
              data-focusable
              onClick={() => append(letter)}
            >
              {letter}
            </button>
          ))}
        </div>

        <div className="search-keys">
          {ROWS.map((row, index) => (
            <div className="search-row" key={index}>
              {row.map((letter) => (
                <button
                  key={letter}
                  type="button"
                  className="search-key"
                  data-focusable
                  data-text-first={letter === "q" ? "true" : undefined}
                  onClick={() => append(letter)}
                >
                  {letter}
                </button>
              ))}
              {index === ROWS.length - 1 && (
                <button
                  type="button"
                  className="search-key search-key--accent"
                  data-focusable
                  onClick={() => append(" ")}
                >
                  espaço
                </button>
              )}
            </div>
          ))}
        </div>

        <div className="search-actions">
          <button
            type="button"
            className="search-key search-key--wide"
            data-focusable
            onClick={backspace}
          >
            Apagar
          </button>
          <button
            type="button"
            className="search-key search-key--wide"
            data-focusable
            onClick={() => setValue("")}
          >
            Limpar
          </button>
          <button
            type="button"
            className="search-key search-key--wide search-key--primary"
            data-focusable
            onClick={apply}
          >
            Aplicar
          </button>
          <button
            type="button"
            className="search-key search-key--wide"
            data-focusable
            data-modal-close
            onClick={onCancel}
          >
            Cancelar
          </button>
        </div>

        <p className="search-hint">
          {multiline ? "Ctrl+Enter aplica · B cancela" : "A digita · Enter aplica · B cancela"}
        </p>
      </div>
    </div>
  );
}
