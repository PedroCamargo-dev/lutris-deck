import { useCallback, useEffect, useRef } from "react";
import { Search, X } from "lucide-react";
import { moveFocus } from "../lib/focus";
import { t } from "../lib/i18n";

export const ROWS: string[][] = [
  ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
  ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
  ["a", "s", "d", "f", "g", "h", "j", "k", "l", "ç"],
  ["z", "x", "c", "v", "b", "n", "m", "&", "-", "'"],
];

export const ACCENTS = ["á", "à", "â", "ã", "é", "ê", "í", "ó", "ô", "õ", "ú", "ü"];

export function SearchOverlay({
  query,
  resultCount,
  onChange,
  onClose,
}: {
  query: string;
  resultCount: number;
  onChange: (value: string) => void;
  onClose: () => void;
}) {
  const panelRef = useRef<HTMLDivElement>(null);
  const queryRef = useRef(query);
  queryRef.current = query;

  const append = useCallback(
    (value: string) => {
      const next = queryRef.current + value;
      queryRef.current = next;
      onChange(next);
    },
    [onChange],
  );

  const backspace = useCallback(() => {
    const next = queryRef.current.slice(0, -1);
    queryRef.current = next;
    onChange(next);
  }, [onChange]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      panelRef.current
        ?.querySelector<HTMLElement>("[data-search-first]")
        ?.focus();
    }, 60);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      const arrows: Record<string, "left" | "right" | "up" | "down"> = {
        ArrowLeft: "left",
        ArrowRight: "right",
        ArrowUp: "up",
        ArrowDown: "down",
      };
      const direction = arrows[event.key];
      if (direction) {
        event.preventDefault();
        event.stopPropagation();
        if (panelRef.current) moveFocus(direction, panelRef.current);
        return;
      }
      if (event.key === "Escape" || event.key === "Enter") {
        event.preventDefault();
        event.stopPropagation();
        onClose();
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
  }, [append, backspace, onClose]);

  return (
    <div className="search-overlay" role="dialog" aria-modal="true" aria-label={t("Buscar jogos")}>
      <div className="search-overlay__scrim" onClick={onClose} aria-hidden="true" />
      <div className="search-panel" ref={panelRef}>
        <div className="search-display">
          <Search size={20} strokeWidth={1.8} aria-hidden="true" />
          <span className={`search-display__value ${query ? "" : "is-empty"}`}>
            {query || t("Digite o nome do jogo")}
          </span>
          <span className="search-display__caret" aria-hidden="true" />
          <span className="search-display__count">
            {resultCount} {resultCount === 1 ? t("jogo") : t("jogos")}
          </span>
        </div>

        <div className="search-accents" aria-label={t("Acentos")}>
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
                  data-search-first={letter === "q" ? "true" : undefined}
                  onClick={() => append(letter)}
                >
                  {letter}
                </button>
              ))}
            </div>
          ))}
        </div>

        <div className="search-actions">
          <button
            type="button"
            className="search-key search-key--wide"
            data-focusable
            data-search-action="space"
            onClick={() => append(" ")}
          >
            {t("Espaço")}
          </button>
          <button
            type="button"
            className="search-key search-key--wide"
            data-focusable
            data-search-action="backspace"
            onClick={backspace}
          >
            {t("Apagar")}
          </button>
          <button
            type="button"
            className="search-key search-key--wide"
            data-focusable
            onClick={() => {
              queryRef.current = "";
              onChange("");
            }}
          >
            {t("Limpar")}
          </button>
          <button
            type="button"
            className="search-key search-key--wide search-key--primary"
            data-focusable
            onClick={onClose}
          >
            {t("Buscar")}
          </button>
          <button
            type="button"
            className="search-key search-key--wide"
            data-focusable
            onClick={onClose}
            aria-label={t("Fechar busca")}
          >
            <X size={16} aria-hidden="true" /> {t("Fechar")}
          </button>
        </div>

        <p className="search-hint">
          {t("D-pad/setas navegam · A digita · B fecha · X apaga · Y espaço")}
        </p>
      </div>
    </div>
  );
}
