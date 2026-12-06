import { forwardRef, useCallback, useEffect, useImperativeHandle, useRef, useState } from "react";
import { api } from "../../lib/api";
import { errorText } from "../../lib/errors";
import { t } from "../../lib/i18n";
import {
  buildDiff,
  changeFor,
  draftKey,
  removeDraftChange,
  resolveValue,
  setDraftChange,
} from "../../lib/settings-draft";
import type { Draft } from "../../lib/settings-draft";
import type {
  ConfigChange,
  ConfigEntry,
  ConfigScope,
  ConfigView,
  Origin,
  ToastMessage,
} from "../../lib/types";
import { ConfirmModal } from "../ConfirmModal";
import { ChoiceModal } from "./ChoiceModal";
import { DiffModal } from "./DiffModal";
import { HistoryPanel } from "./HistoryPanel";
import { MappingEditor } from "./MappingEditor";
import { OptionControl } from "./OptionControl";
import { OptionRow } from "./OptionRow";
import { RawEditor } from "./RawEditor";
import { SaveBar } from "./SaveBar";
import { TextPrompt } from "./TextPrompt";

export interface ConfigPaneHandle {
  reload: () => void;
  openRaw: () => void;
  openHistory: () => void;
  isDirty: () => boolean;
  discardDraft: () => void;
}

function entryDraftKey(entry: ConfigEntry): string {
  return draftKey({ section: entry.section, key: entry.option, subkey: null });
}

function SkeletonRows() {
  return (
    <div className="config-pane__skeleton" aria-hidden="true">
      {Array.from({ length: 6 }, (_, index) => (
        <div className="skeleton" key={index} />
      ))}
    </div>
  );
}

function RawGate({
  onSave,
  onDiscard,
  onCancel,
}: {
  onSave: () => void;
  onDiscard: () => void;
  onCancel: () => void;
}) {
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
    const handler = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onCancel();
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [onCancel]);

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={t("Abrir YAML bruto")}
    >
      <div className="modal-overlay__scrim" onClick={onCancel} aria-hidden="true" />
      <div className="modal-panel confirm-modal" ref={panelRef}>
        <header className="modal-head">
          <h2 className="modal-title">{t("Abrir YAML bruto?")}</h2>
          <p className="modal-message">
            {t("Há alterações não salvas. Salve-as antes de abrir o editor bruto ou descarte o rascunho.")}
          </p>
        </header>

        <div className="modal-actions">
          <button
            type="button"
            className="btn"
            data-focusable
            data-modal-close
            onClick={onCancel}
          >
            {t("Cancelar")}
          </button>
          <button type="button" className="btn" data-focusable onClick={onDiscard}>
            {t("Descartar e abrir")}
          </button>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            onClick={onSave}
          >
            {t("Salvar e abrir")}
          </button>
        </div>
      </div>
    </div>
  );
}

export const ConfigPane = forwardRef<
  ConfigPaneHandle,
  {
    scope: ConfigScope;
    sections: string[];
    title: string;
    lutrisRunning: boolean;
    onToast: (toast: Omit<ToastMessage, "id">) => void;
    onDirtyChange?: (dirty: boolean) => void;
    onView?: (view: ConfigView) => void;
  }
>(function ConfigPane(
  { scope, sections, title, lutrisRunning, onToast, onDirtyChange, onView },
  ref,
) {
  const [view, setView] = useState<ConfigView | null>(null);
  const [state, setState] = useState<"loading" | "ready" | "error">("loading");
  const [error, setError] = useState("");
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [draft, setDraft] = useState<Draft>(new Map());
  const [diffOpen, setDiffOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [stale, setStale] = useState(false);
  const [textPrompt, setTextPrompt] = useState<{
    entry: ConfigEntry;
    mode: "text" | "number";
    value: string;
  } | null>(null);
  const [choiceEntry, setChoiceEntry] = useState<ConfigEntry | null>(null);
  const [mappingEntry, setMappingEntry] = useState<ConfigEntry | null>(null);
  const [blockedByLutris, setBlockedByLutris] = useState(lutrisRunning);
  const [rawOpen, setRawOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [pendingRaw, setPendingRaw] = useState(false);
  const [rawGate, setRawGate] = useState(false);
  const [reloadGate, setReloadGate] = useState(false);

  useEffect(() => {
    setBlockedByLutris(lutrisRunning);
  }, [lutrisRunning]);

  const scopeKey = JSON.stringify(scope);
  const load = useCallback(async () => {
    setState("loading");
    try {
      const next = await api.config(scope);
      setView(next);
      onView?.(next);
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

  const setChange = useCallback((change: ConfigChange) => {
    setDraft((current) => setDraftChange(current, change));
  }, []);

  const discardDraft = useCallback(() => {
    setDraft(new Map());
    onDirtyChange?.(false);
  }, [onDirtyChange]);

  const openRaw = useCallback(() => {
    if (draft.size === 0) setRawOpen(true);
    else setRawGate(true);
  }, [draft.size]);

  const openHistory = useCallback(() => setHistoryOpen(true), []);

  // Recarregar com rascunho precisa de confirmação; sem rascunho o caminho
  // continua sendo descartar (no-op) e ler o arquivo de novo.
  const performReload = useCallback(() => {
    discardDraft();
    setReloadGate(false);
    void load();
  }, [discardDraft, load]);

  const reload = useCallback(() => {
    if (draft.size > 0) setReloadGate(true);
    else performReload();
  }, [draft.size, performReload]);

  useEffect(() => {
    onDirtyChange?.(draft.size > 0);
    // O callback pode mudar de identidade; o rascunho é o que interessa.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draft]);

  useImperativeHandle(
    ref,
    () => ({
      reload,
      openRaw,
      openHistory,
      isDirty: () => draft.size > 0,
      discardDraft,
    }),
    [discardDraft, draft, openHistory, openRaw, reload],
  );

  const removeEntry = (entry: ConfigEntry) => {
    const envEntry = entry.section === "system" && entry.option === "env";
    if (envEntry) {
      setDraft((current) => {
        let next = new Map(current);
        for (const [key, change] of current) {
          if (change.section === entry.section && change.key === entry.option) {
            next.delete(key);
          }
        }
        if (entry.local !== null && entry.local !== undefined) {
          next = setDraftChange(next, changeFor(entry, null, true));
        }
        return next;
      });
      return;
    }

    const key = entryDraftKey(entry);
    if (draft.has(key) && (entry.local === null || entry.local === undefined)) {
      setDraft((current) => removeDraftChange(current, key));
      return;
    }
    setChange(changeFor(entry, null, true));
  };

  const openText = (entry: ConfigEntry, mode: "text" | "number") => {
    const resolved = resolveValue(entry, draft);
    const raw =
      resolved.value === undefined || resolved.value === null
        ? ""
        : String(resolved.value);
    setTextPrompt({ entry, mode, value: raw });
  };

  const pickPath = async (entry: ConfigEntry) => {
    const picked = await api.pickPath(
      entry.kind === "directory" || entry.kind === "folder",
    );
    if (picked) setChange(changeFor(entry, picked));
  };

  const blocked = lutrisRunning || blockedByLutris;
  const localOrigin: Origin =
    scope.kind === "system"
      ? "system"
      : scope.kind === "runner"
        ? "runner"
        : "game";

  const save = async () => {
    if (!view) return;
    setSaving(true);
    try {
      const result = await api.applyConfigChanges(
        scope,
        [...draft.values()],
        view.hash,
      );
      setView(result.view);
      onView?.(result.view);
      setDraft(new Map());
      setDiffOpen(false);
      setBlockedByLutris(false);
      onDirtyChange?.(false);
      if (pendingRaw) {
        setPendingRaw(false);
        setRawOpen(true);
      }
      onToast({
        tone: "success",
        title: t("Configuração salva"),
        detail: t("{count} alteração(ões) · backup criado", { count: result.entry.changes.length }),
        action: {
          label: t("Desfazer"),
          onClick: () => {
            void api
              .undoConfig(scope)
              .then((undo) => {
                setView(undo.view);
                onView?.(undo.view);
                onToast({ tone: "info", title: t("Alteração desfeita") });
              })
              .catch((cause) =>
                onToast({
                  tone: "danger",
                  title: t("Não foi possível desfazer"),
                  detail: errorText(cause),
                }),
              );
          },
        },
      });
    } catch (cause) {
      const code = (cause as { code?: string })?.code;
      if (code === "config_stale") setStale(true);
      else if (code === "lutris_running_config") {
        setBlockedByLutris(true);
        onToast({
          tone: "info",
          title: t("O Lutris está aberto"),
          detail: t("Feche o Lutris para salvar a configuração."),
        });
      } else {
        onToast({
          tone: "danger",
          title: t("Não foi possível salvar"),
          detail: errorText(cause),
        });
      }
    } finally {
      setSaving(false);
    }
  };

  const replaceView = (next: ConfigView) => {
    setView(next);
    onView?.(next);
    setDraft(new Map());
    onDirtyChange?.(false);
  };

  const scopedEntries = (view?.groups ?? []).flatMap((group) =>
    group.entries.filter((entry) => sections.includes(entry.section)),
  );
  const groups = (view?.groups ?? [])
    .map((group) => ({
      ...group,
      entries: group.entries.filter(
        (entry) =>
          sections.includes(entry.section) && (showAdvanced || !entry.advanced),
      ),
    }))
    .filter((group) => group.entries.length > 0);

  const mappingValue = mappingEntry
    ? resolveValue(mappingEntry, draft).value
    : undefined;
  const mappingRecord =
    mappingValue && typeof mappingValue === "object"
      ? (mappingValue as Record<string, unknown>)
      : {};

  return (
    <div className="config-pane" aria-busy={state === "loading"}>
      <h2 className="config-pane__title">{title}</h2>
      {blocked && (
        <div className="notice notice--warning" role="status">
          {t("O Lutris está aberto. Feche-o para editar: o Deck não grava com o Lutris rodando.")}
        </div>
      )}
      {state === "ready" && view?.degraded && (
        <div className="notice notice--warning" role="status">
          {t("Catálogo indisponível; edite pelo YAML bruto.")} {view.note}
        </div>
      )}
      {state === "ready" && view && !view.exists && (
        <div className="notice" role="status">
          {t("Este arquivo ainda não existe. Ele será criado ao salvar.")}
        </div>
      )}
      {state === "ready" && view?.note && !view.degraded && (
        <p className="config-pane__note">{view.note}</p>
      )}

      {state === "loading" && <SkeletonRows />}
      {state === "error" && (
        <div className="state state--inline">
          <p>{error}</p>
          <button type="button" className="btn" data-focusable onClick={() => void load()}>
            {t("Tentar de novo")}
          </button>
        </div>
      )}
      {state === "ready" && groups.length === 0 && !view?.degraded && (
        <p className="settings__placeholder">
          {scopedEntries.length === 0
            ? t("Nenhuma opção neste arquivo.")
            : t("Todas as opções deste arquivo estão ocultas em avançadas.")}
        </p>
      )}
      {state === "ready" &&
        groups.map((group) => (
          <section className="option-group" key={group.name}>
            <h2>{group.name}</h2>
            {group.entries.map((entry) => {
              const resolved = resolveValue(entry, draft);
              const removable =
                resolved.dirty ||
                (entry.local !== null && entry.local !== undefined);
              return (
                <OptionRow
                  key={`${entry.section}.${entry.option}`}
                  entry={entry}
                  dirty={resolved.dirty}
                  onRemove={removable ? () => removeEntry(entry) : undefined}
                >
                  <OptionControl
                    entry={entry}
                    value={resolved.value}
                    dirty={resolved.dirty}
                    onToggle={(next) => setChange(changeFor(entry, next))}
                    onRequestText={(mode) => openText(entry, mode)}
                    onRequestChoice={() => setChoiceEntry(entry)}
                    onRequestMapping={() => setMappingEntry(entry)}
                    onPickPath={() => void pickPath(entry)}
                  />
                </OptionRow>
              );
            })}
          </section>
        ))}

      {state === "ready" && view && view.groups.some((group) =>
        group.entries.some((entry) => entry.advanced && sections.includes(entry.section)),
      ) && (
        <button type="button" className="btn btn--ghost config-pane__advanced" data-focusable onClick={() => setShowAdvanced((value) => !value)}>
          {showAdvanced ? t("Ocultar avançadas") : t("Mostrar avançadas")}
        </button>
      )}

      {draft.size > 0 && (
        <SaveBar
          count={draft.size}
          disabled={saving || blocked}
          disabledReason={blocked ? t("Feche o Lutris para salvar.") : undefined}
          onDiscard={discardDraft}
          onReview={() => setDiffOpen(true)}
        />
      )}

      {textPrompt && (
        <TextPrompt
          key={`${textPrompt.entry.section}.${textPrompt.entry.option}:${textPrompt.mode}`}
          title={textPrompt.entry.label}
          description={`${textPrompt.entry.section}.${textPrompt.entry.option}`}
          value={textPrompt.value}
          mode={textPrompt.mode}
          allowEmpty={textPrompt.mode === "text"}
          onApply={(raw) => {
            const value =
              textPrompt.mode === "number"
                ? Number(raw.replace(",", "."))
                : raw;
            setChange(changeFor(textPrompt.entry, value));
            setTextPrompt(null);
          }}
          onCancel={() => setTextPrompt(null)}
        />
      )}

      {choiceEntry && (
        <ChoiceModal
          title={choiceEntry.label}
          choices={choiceEntry.choices ?? []}
          current={resolveValue(choiceEntry, draft).value}
          allowCustom={
            choiceEntry.kind === "choiceWithEntry" ||
            choiceEntry.dynamicChoices ||
            !choiceEntry.choices?.length
          }
          onPick={(value) => {
            setChange(changeFor(choiceEntry, value));
            setChoiceEntry(null);
          }}
          onCustom={() => {
            const entry = choiceEntry;
            setChoiceEntry(null);
            openText(entry, "text");
          }}
          onClose={() => setChoiceEntry(null)}
        />
      )}

      {mappingEntry && (
        <MappingEditor
          title={mappingEntry.label}
          mode={
            mappingEntry.section === "system" && mappingEntry.option === "env"
              ? "env"
              : "map"
          }
          section={mappingEntry.section}
          option={mappingEntry.option}
          value={mappingRecord}
          origins={mappingEntry.effectiveOrigins ?? undefined}
          canRemoveKey={(key) => {
            const origin = mappingEntry.effectiveOrigins?.[key];
            return !origin || origin === localOrigin;
          }}
          onApply={(changes) => {
            setDraft((current) =>
              changes.reduce(
                (next, change) => setDraftChange(next, change),
                current,
              ),
            );
            setMappingEntry(null);
          }}
          onClose={() => setMappingEntry(null)}
        />
      )}

      {diffOpen && view && (
        <DiffModal
          rows={buildDiff(view, draft)}
          saving={saving}
          blockedReason={blocked ? t("Feche o Lutris para salvar.") : undefined}
          onConfirm={() => void save()}
          onClose={() => {
            setDiffOpen(false);
            setPendingRaw(false);
            setRawGate(false);
          }}
        />
      )}

      {rawGate && (
        <RawGate
          onSave={() => {
            setPendingRaw(true);
            setRawGate(false);
            setDiffOpen(true);
          }}
          onDiscard={() => {
            discardDraft();
            setRawGate(false);
            setRawOpen(true);
          }}
          onCancel={() => setRawGate(false)}
        />
      )}

      {rawOpen && (
        <RawEditor
          scope={scope}
          blocked={blocked}
          onSaved={replaceView}
          onClose={() => setRawOpen(false)}
          onToast={onToast}
        />
      )}

      {historyOpen && (
        <HistoryPanel
          scope={scope}
          blocked={blocked}
          undoDisabledReason={
            draft.size > 0 ? t("Descarte o rascunho antes de desfazer.") : undefined
          }
          onRestored={replaceView}
          onClose={() => setHistoryOpen(false)}
          onToast={onToast}
        />
      )}

      {reloadGate && (
        <ConfirmModal
          title={t("Descartar alterações e recarregar?")}
          message={t("Há alterações ainda não salvas. Recarregar agora descarta o rascunho.")}
          confirmLabel={t("Descartar e recarregar")}
          cancelLabel={t("Cancelar")}
          tone="danger"
          onConfirm={performReload}
          onCancel={() => setReloadGate(false)}
        />
      )}

      {stale && (
        <ConfirmModal
          title={t("Arquivo alterado")}
          message={t("O arquivo mudou fora do Deck. Recarregue antes de salvar.")}
          confirmLabel={t("Recarregar")}
          onConfirm={() => {
            discardDraft();
            setStale(false);
            setDiffOpen(false);
            setPendingRaw(false);
            void load();
          }}
          onCancel={() => setStale(false)}
        />
      )}
    </div>
  );
});
