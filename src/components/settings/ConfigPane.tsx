import { forwardRef, useCallback, useEffect, useImperativeHandle, useState } from "react";
import { api } from "../../lib/api";
import { errorText } from "../../lib/errors";
import type { ConfigScope, ConfigView, ToastMessage } from "../../lib/types";
import { OptionControl } from "./OptionControl";
import { OptionRow } from "./OptionRow";

export interface ConfigPaneHandle {
  reload: () => void;
  isDirty: () => boolean;
  discardDraft: () => void;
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
>(function ConfigPane({ scope, sections, title, lutrisRunning, onView }, ref) {
  const [view, setView] = useState<ConfigView | null>(null);
  const [state, setState] = useState<"loading" | "ready" | "error">("loading");
  const [error, setError] = useState("");
  const [showAdvanced, setShowAdvanced] = useState(false);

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

  useImperativeHandle(
    ref,
    () => ({
      reload: () => void load(),
      isDirty: () => false,
      discardDraft: () => {},
    }),
    [load],
  );

  const groups = (view?.groups ?? [])
    .map((group) => ({
      ...group,
      entries: group.entries.filter(
        (entry) => sections.includes(entry.section) && (showAdvanced || !entry.advanced),
      ),
    }))
    .filter((group) => group.entries.length > 0);

  return (
    <div className="config-pane" aria-busy={state === "loading"}>
      <h2 className="config-pane__title">{title}</h2>
      {lutrisRunning && (
        <div className="notice notice--warning" role="status">
          O Lutris está aberto. Feche-o para editar: o Deck não grava com o Lutris rodando.
        </div>
      )}
      {view?.degraded && (
        <div className="notice notice--warning" role="status">
          Catálogo indisponível; use o YAML bruto. {view.note}
        </div>
      )}
      {view && !view.exists && (
        <div className="notice" role="status">
          Este arquivo ainda não existe. Ele será criado ao salvar.
        </div>
      )}
      {view?.note && !view.degraded && <p className="config-pane__note">{view.note}</p>}

      {state === "loading" && <SkeletonRows />}
      {state === "error" && (
        <div className="state state--inline">
          <p>{error}</p>
          <button type="button" className="btn" data-focusable onClick={() => void load()}>
            Tentar de novo
          </button>
        </div>
      )}
      {state === "ready" && groups.length === 0 && !view?.degraded && (
        <p className="settings__placeholder">Nenhuma opção neste arquivo.</p>
      )}
      {state === "ready" && groups.map((group) => (
        <section className="option-group" key={group.name}>
          <h2>{group.name}</h2>
          {group.entries.map((entry) => (
            <OptionRow key={`${entry.section}.${entry.option}`} entry={entry} dirty={false}>
              <OptionControl entry={entry} value={entry.effective} />
            </OptionRow>
          ))}
        </section>
      ))}

      {state === "ready" && view && view.groups.some((group) =>
        group.entries.some((entry) => entry.advanced && sections.includes(entry.section)),
      ) && (
        <button type="button" className="btn btn--ghost config-pane__advanced" data-focusable onClick={() => setShowAdvanced((value) => !value)}>
          {showAdvanced ? "Ocultar avançadas" : "Mostrar avançadas"}
        </button>
      )}
    </div>
  );
});
