import type { ConfigChange, ConfigEntry, ConfigView } from "./types";

/** Rascunho local: cada mudança pendente indexada por `draftKey`. */
export type Draft = Map<string, ConfigChange>;

export interface DiffRow {
  key: string;
  label: string;
  before: string;
  after: string;
  remove: boolean;
}

export function draftKey(
  change: Pick<ConfigChange, "section" | "key" | "subkey">,
): string {
  return `${change.section}:${change.key}${change.subkey ? `:${change.subkey}` : ""}`;
}

function entryKey(entry: ConfigEntry): string {
  return draftKey({ section: entry.section, key: entry.option, subkey: null });
}

export function changeFor(
  entry: ConfigEntry,
  value: unknown,
  remove = false,
): ConfigChange {
  return {
    section: entry.section,
    key: entry.option,
    subkey: null,
    value: remove ? null : value,
    remove,
  };
}

export function setDraftChange(draft: Draft, change: ConfigChange): Draft {
  const next = new Map(draft);
  next.set(draftKey(change), change);
  return next;
}

export function removeDraftChange(draft: Draft, key: string): Draft {
  const next = new Map(draft);
  next.delete(key);
  return next;
}

function asRecord(value: unknown): Record<string, unknown> {
  if (value && typeof value === "object" && !Array.isArray(value)) {
    return { ...(value as Record<string, unknown>) };
  }
  return {};
}

function isEnv(entry: ConfigEntry): boolean {
  return entry.section === "system" && entry.option === "env";
}

/**
 * Valor exibido no editor: o rascunho quando existir, senão o que está no
 * arquivo local (`local`) ou, na falta dele, o efetivo.
 *
 * Para `env` a base é o mapa **efetivo** (já mesclado): o arquivo local pode
 * sobrescrever só algumas chaves e as herdadas precisam continuar visíveis.
 */
export function resolveValue(
  entry: ConfigEntry,
  draft: Draft,
): { value: unknown; dirty: boolean; willInherit: boolean } {
  if (isEnv(entry)) {
    const whole = draft.get(entryKey(entry));
    if (whole) {
      return {
        value: whole.remove ? undefined : whole.value,
        dirty: true,
        willInherit: whole.remove,
      };
    }

    const base = asRecord(entry.effective);
    let dirty = false;

    for (const change of draft.values()) {
      if (
        change.section === entry.section &&
        change.key === entry.option &&
        change.subkey
      ) {
        dirty = true;
        if (change.remove) delete base[change.subkey];
        else base[change.subkey] = change.value;
      }
    }

    return { value: base, dirty, willInherit: false };
  }

  const change = draft.get(entryKey(entry));
  if (change) {
    return change.remove
      ? { value: undefined, dirty: true, willInherit: true }
      : { value: change.value, dirty: true, willInherit: false };
  }

  return {
    value: entry.local ?? entry.effective,
    dirty: false,
    willInherit: false,
  };
}

function beforeValue(
  entry: ConfigEntry | undefined,
  change: ConfigChange,
): unknown {
  if (!entry) return undefined;

  if (change.subkey) {
    const local = asRecord(entry.local);
    const effective = asRecord(entry.effective);
    return local[change.subkey] ?? effective[change.subkey];
  }

  return entry.local ?? entry.effective;
}

export function buildDiff(view: ConfigView, draft: Draft): DiffRow[] {
  const entries = new Map<string, ConfigEntry>();
  for (const group of view.groups) {
    for (const entry of group.entries) {
      entries.set(draftKey({ section: entry.section, key: entry.option, subkey: null }), entry);
    }
  }

  return [...draft.values()].map((change) => {
    const entry = entries.get(
      draftKey({ section: change.section, key: change.key, subkey: null }),
    );
    const suffix = change.subkey ? ` · ${change.subkey}` : "";
    return {
      key: draftKey(change),
      label: `${entry?.label ?? change.key}${suffix}`,
      before: formatValue(beforeValue(entry, change)),
      after: change.remove ? "herdado" : formatValue(change.value),
      remove: change.remove,
    };
  });
}

export function formatValue(value: unknown): string {
  if (value === null || value === undefined) return "—";
  if (typeof value === "boolean") return value ? "Ligado" : "Desligado";
  if (typeof value === "object") return JSON.stringify(value) ?? String(value);
  return String(value);
}
