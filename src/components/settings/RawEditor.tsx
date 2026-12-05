import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../lib/api";
import { errorText } from "../../lib/errors";
import type {
  ConfigScope,
  ConfigView,
  RawConfig,
  ToastMessage,
} from "../../lib/types";

/** Contagem grosseira de linhas alteradas, alinhada por índice. */
function countLineChanges(
  before: string,
  after: string,
): { added: number; removed: number } {
  const beforeLines = before.split("\n");
  const afterLines = after.split("\n");
  const length = Math.max(beforeLines.length, afterLines.length);
  let same = 0;
  for (let index = 0; index < length; index += 1) {
    if (beforeLines[index] === afterLines[index]) same += 1;
  }
  return {
    added: Math.max(0, afterLines.length - same),
    removed: Math.max(0, beforeLines.length - same),
  };
}

function shortHash(hash: string): string {
  return hash.length > 12 ? hash.slice(0, 12) : hash;
}

export function RawEditor({
  scope,
  blocked,
  onSaved,
  onClose,
  onToast,
}: {
  scope: ConfigScope;
  blocked: boolean;
  onSaved: (view: ConfigView) => void;
  onClose: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
  const panelRef = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<"loading" | "ready" | "error">("loading");
  const [error, setError] = useState("");
  const [raw, setRaw] = useState<RawConfig | null>(null);
  const [text, setText] = useState("");
  const [saving, setSaving] = useState(false);
  const [stale, setStale] = useState(false);

  const scopeKey = JSON.stringify(scope);
  const load = useCallback(async () => {
    setState("loading");
    setStale(false);
    try {
      const next = await api.rawConfig(scope);
      setRaw(next);
      setText(next.text);
      setState("ready");
    } catch (cause) {
      setError(errorText(cause));
      setState("error");
    }
    // `scopeKey` resume o escopo: o objeto literal muda a cada render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scopeKey]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      panelRef.current
        ?.querySelector<HTMLElement>("[data-modal-close]")
        ?.focus();
    }, 60);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || saving) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [onClose, saving]);

  const save = async () => {
    if (!raw) return;
    setSaving(true);
    try {
      const result = await api.saveRawConfig(scope, text, raw.hash);
      onSaved(result.view);
      onClose();
      onToast({
        tone: "success",
        title: "YAML bruto salvo",
        detail: "Backup e entrada no histórico criados.",
        action: {
          label: "Desfazer",
          onClick: () => {
            void api
              .undoConfig(scope)
              .then((undo) => {
                onSaved(undo.view);
                onToast({ tone: "info", title: "YAML bruto restaurado" });
              })
              .catch((cause) => {
                const code = (cause as { code?: string })?.code;
                if (code === "config_stale") {
                  onToast({
                    tone: "danger",
                    title: "O arquivo mudou depois",
                    detail: "Desfaça manualmente pelo YAML bruto.",
                  });
                } else if (code === "lutris_running_config") {
                  onToast({
                    tone: "danger",
                    title: "Feche o Lutris",
                    detail: "O Lutris está aberto; feche-o para desfazer.",
                  });
                } else {
                  onToast({
                    tone: "danger",
                    title: "Não foi possível desfazer",
                    detail: errorText(cause),
                  });
                }
              });
          },
        },
      });
    } catch (cause) {
      const code = (cause as { code?: string })?.code;
      if (code === "config_stale") setStale(true);
      else
        onToast({
          tone: "danger",
          title: "Não foi possível salvar o YAML",
          detail: errorText(cause),
        });
    } finally {
      setSaving(false);
    }
  };

  const lineCount = text === "" ? 0 : text.split("\n").length;
  const diff = raw ? countLineChanges(raw.text, text) : { added: 0, removed: 0 };
  const canSave = state === "ready" && !saving && !blocked && !stale;

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label="YAML bruto"
    >
      <div
        className="modal-overlay__scrim"
        onClick={saving ? undefined : onClose}
        aria-hidden="true"
      />
      <div className="modal-panel raw-editor" ref={panelRef}>
        <header className="modal-head">
          <h2 className="modal-title">YAML bruto</h2>
          {raw && <code className="modal-path">{raw.path}</code>}
          {raw && (
            <p className="modal-hint">
              hash {shortHash(raw.hash)} ·{" "}
              {raw.exists ? "arquivo existente" : "arquivo será criado"}
            </p>
          )}
          <p className="modal-hint modal-hint--warn">
            O Lutris reescreve este arquivo; comentários não sobrevivem.
          </p>
        </header>

        {blocked && (
          <div className="notice notice--warning" role="status">
            O Lutris está aberto. Feche-o para salvar o YAML bruto.
          </div>
        )}

        {stale && (
          <div className="notice notice--warning raw-editor__stale" role="alert">
            <p>
              O arquivo mudou fora do Deck. Recarregue antes de salvar — nada foi
              sobrescrito.
            </p>
            <button
              type="button"
              className="btn"
              data-focusable
              onClick={() => void load()}
            >
              Recarregar
            </button>
          </div>
        )}

        {state === "loading" && <p className="modal-hint">Carregando arquivo…</p>}

        {state === "error" && (
          <div className="state state--inline">
            <p>{error}</p>
            <button
              type="button"
              className="btn"
              data-focusable
              onClick={() => void load()}
            >
              Tentar de novo
            </button>
          </div>
        )}

        {state === "ready" && raw && (
          <>
            <textarea
              className="raw-editor__text"
              spellCheck={false}
              value={text}
              aria-label="Conteúdo do YAML"
              data-focusable
              onChange={(event) => setText(event.target.value)}
            />
            <div className="raw-editor__footer">
              <span className="raw-editor__lines">
                {lineCount} {lineCount === 1 ? "linha" : "linhas"}
              </span>
              <span className="raw-editor__diff">
                <span className="raw-editor__added">+{diff.added}</span>{" "}
                <span className="raw-editor__removed">−{diff.removed}</span>
              </span>
            </div>
            <p className="modal-hint">
              Dica: com o campo em foco, Page Up/Down rola o YAML.
            </p>
          </>
        )}

        <div className="modal-actions">
          <button
            type="button"
            className="btn"
            data-focusable
            data-modal-close
            disabled={saving}
            onClick={onClose}
          >
            Cancelar
          </button>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            disabled={!canSave}
            onClick={() => void save()}
          >
            {saving ? "Salvando…" : "Salvar"}
          </button>
        </div>
      </div>
    </div>
  );
}
