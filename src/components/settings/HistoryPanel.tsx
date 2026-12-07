import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowRight } from "lucide-react";
import { api } from "../../lib/api";
import { errorText } from "../../lib/errors";
import { formatValue } from "../../lib/settings-draft";
import type {
  ConfigScope,
  ConfigView,
  JournalChange,
  JournalEntry,
  ToastMessage,
} from "../../lib/types";
import { getLanguage, t } from "../../lib/i18n";
import type { MessageKey } from "../../lib/i18n";
import { ConfirmModal } from "../ConfirmModal";

const KIND_LABEL: Record<string, MessageKey> = {
  apply: "Gravação",
  raw: "YAML bruto",
  undo: "Desfazer",
};

function changeLabel(change: JournalChange): string {
  return change.subkey
    ? `${change.key}.${change.subkey}`
    : `${change.section}.${change.key}`;
}

export function HistoryPanel({
  scope,
  blocked,
  undoDisabledReason,
  onRestored,
  onClose,
  onToast,
}: {
  scope: ConfigScope;
  blocked: boolean;
  undoDisabledReason?: string;
  onRestored: (view: ConfigView) => void;
  onClose: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
  const panelRef = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<"loading" | "ready" | "error">("loading");
  const [error, setError] = useState("");
  const [entries, setEntries] = useState<JournalEntry[]>([]);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [undoing, setUndoing] = useState(false);

  const scopeKey = JSON.stringify(scope);
  const load = useCallback(
    async (silent = false) => {
      if (!silent) setState("loading");
      try {
        const list = await api.configHistory(scope);
        setEntries(list);
        setState("ready");
      } catch (cause) {
        setError(errorText(cause));
        setState("error");
      }
      // `scopeKey` resume o escopo: o objeto literal muda a cada render.
      // eslint-disable-next-line react-hooks/exhaustive-deps
    },
    [scopeKey],
  );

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
      if (event.key !== "Escape" || undoing || confirmOpen) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [confirmOpen, onClose, undoing]);

  const undone = new Set(
    entries
      .map((entry) => entry.undoes)
      .filter((id): id is string => typeof id === "string"),
  );
  const canUndo = entries.some(
    (entry) => entry.kind !== "undo" && !undone.has(entry.id),
  );

  const blockedReason = blocked
    ? t("Feche o Lutris para desfazer.")
    : undoDisabledReason ?? (!canUndo ? t("Nada para desfazer.") : undefined);

  const undo = async () => {
    setUndoing(true);
    try {
      const result = await api.undoConfig(scope);
      onRestored(result.view);
      setConfirmOpen(false);
      await load(true);
      onToast({
        tone: "success",
        title: t("Gravação desfeita"),
        detail: t("O estado anterior foi restaurado e o atual está no backup."),
      });
    } catch (cause) {
      const code = (cause as { code?: string })?.code;
      setConfirmOpen(false);
      if (code === "config_stale") {
        onToast({
          tone: "danger",
          title: t("O arquivo mudou depois"),
          detail: t("Desfaça manualmente pelo YAML bruto."),
        });
      } else if (code === "lutris_running_config") {
        onToast({
          tone: "danger",
          title: t("Feche o Lutris"),
          detail: t("O Lutris está aberto; feche-o para desfazer."),
        });
      } else {
        onToast({
          tone: "danger",
          title: t("Não foi possível desfazer"),
          detail: errorText(cause),
        });
      }
    } finally {
      setUndoing(false);
    }
  };

  const ordered = [...entries].reverse();

  return (
    <>
      <div
        className="modal-overlay modal-overlay--drawer"
        role="dialog"
        aria-modal="true"
        aria-label={t("Histórico de alterações")}
      >
        <div
          className="modal-overlay__scrim"
          onClick={undoing ? undefined : onClose}
          aria-hidden="true"
        />
        <div className="modal-panel history-panel" ref={panelRef}>
          <header className="modal-head">
            <h2 className="modal-title">{t("Histórico")}</h2>
            <p className="modal-hint">{t("Gravações deste arquivo, da mais recente para a mais antiga.")}</p>
          </header>

          {state === "loading" && (
            <p className="modal-hint">{t("Carregando histórico…")}</p>
          )}

          {state === "error" && (
            <div className="state state--inline">
              <p>{error}</p>
              <button
                type="button"
                className="btn"
                data-focusable
                onClick={() => void load()}
              >{t("Tentar de novo")}</button>
            </div>
          )}

          {state === "ready" && ordered.length === 0 && (
            <p className="modal-hint">{t("Nenhuma gravação registrada para este arquivo.")}</p>
          )}

          {state === "ready" && ordered.length > 0 && (
            <ol className="history-list" data-scroll-root>
              {ordered.map((entry) => (
                <li
                  className="history-entry"
                  key={entry.id}
                  data-focusable
                  tabIndex={-1}
                >
                  <div className="history-entry__head">
                    <span className={`history-entry__kind history-entry__kind--${entry.kind}`}>
                      {t(KIND_LABEL[entry.kind])}
                    </span>
                    <time
                      className="history-entry__date"
                      dateTime={new Date(entry.at * 1000).toISOString()}
                    >
                      {new Date(entry.at * 1000).toLocaleString(getLanguage())}
                    </time>
                  </div>

                  {entry.kind === "undo" ? (
                    <p className="history-entry__summary">
                      {t("desfaz a entrada")} <code>{entry.undoes ?? "—"}</code>
                    </p>
                  ) : entry.changes.length === 0 ? (
                    <p className="history-entry__summary">{t("arquivo inteiro")}</p>
                  ) : (
                    <ul className="history-changes">
                      {entry.changes.map((change, index) => (
                        <li
                          className="history-change"
                          key={`${changeLabel(change)}-${index}`}
                        >
                          <code className="history-change__key">
                            {changeLabel(change)}
                          </code>
                          <span className="history-change__before">
                            {formatValue(change.before)}
                          </span>
                          <span className="history-change__arrow" aria-hidden="true">
                            <ArrowRight size={14} />
                          </span>
                          <span className="history-change__after">
                            {formatValue(change.after)}
                          </span>
                        </li>
                      ))}
                    </ul>
                  )}

                  {((entry.created && entry.kind !== "undo") || entry.backup) && (
                    <div className="history-entry__meta">
                      {entry.created && entry.kind !== "undo" && (
                        <span className="history-entry__tag">{t("arquivo criado")}</span>
                      )}
                      {entry.backup && (
                        <code
                          className="history-entry__backup"
                          title={entry.backup}
                        >
                          {t("backup: {path}", { path: entry.backup })}
                        </code>
                      )}
                    </div>
                  )}
                </li>
              ))}
            </ol>
          )}

          <div className="modal-actions">
            {blockedReason && (
              <p className="modal-hint modal-hint--warn">{blockedReason}</p>
            )}
            <button
              type="button"
              className="btn"
              data-focusable
              data-modal-close
              disabled={undoing}
              onClick={onClose}
            >{t("Fechar")}</button>
            <button
              type="button"
              className="btn btn--primary"
              data-focusable
              disabled={
                state !== "ready" || Boolean(blockedReason) || undoing
              }
              onClick={() => setConfirmOpen(true)}
            >{t("Desfazer última")}</button>
          </div>
        </div>
      </div>

      {confirmOpen && (
        <ConfirmModal
          title={t("Desfazer a última gravação?")}
          message={t("O estado atual será salvo em backup.")}
          confirmLabel={t("Desfazer")}
          cancelLabel={t("Cancelar")}
          tone="danger"
          busy={undoing}
          onConfirm={() => void undo()}
          onCancel={() => setConfirmOpen(false)}
        />
      )}
    </>
  );
}
