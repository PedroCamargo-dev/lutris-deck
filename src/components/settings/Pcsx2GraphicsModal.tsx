import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../../lib/api";
import { errorText } from "../../lib/errors";
import { t } from "../../lib/i18n";
import type {
  Pcsx2Change,
  Pcsx2Entry,
  Pcsx2Section,
  Pcsx2Settings,
  ToastMessage,
} from "../../lib/types";

const SCALES = [1, 2, 3, 4, 5, 6];
const SECTION = "EmuCore/GS";
const UPSCALE = "upscale_multiplier";

function findEntry(
  settings: Pcsx2Settings | null,
  section: string,
  key: string,
): Pcsx2Entry | null {
  const found = settings?.sections.find((item) => item.name === section);
  return found?.entries.find((entry) => entry.key === key) ?? null;
}

function withValue(
  settings: Pcsx2Settings,
  section: string,
  key: string,
  value: string,
): Pcsx2Settings {
  return {
    ...settings,
    sections: settings.sections.map((item) =>
      item.name === section
        ? {
            ...item,
            entries: item.entries.map((entry) =>
              entry.key === key ? { ...entry, value } : entry,
            ),
          }
        : item,
    ),
  };
}

export function Pcsx2GraphicsModal({
  open,
  onClose,
  onToast,
}: {
  open: boolean;
  onClose: () => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
}) {
  const [settings, setSettings] = useState<Pcsx2Settings | null>(null);
  const [original, setOriginal] = useState<Pcsx2Settings | null>(null);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [tab, setTab] = useState<"essential" | "advanced">("essential");
  const [query, setQuery] = useState("");

  useEffect(() => {
    if (!open) return;
    let disposed = false;
    setLoading(true);
    setSettings(null);
    setOriginal(null);
    setTab("essential");
    setQuery("");
    api
      .pcsx2Settings()
      .then((loaded) => {
        if (disposed) return;
        setSettings(loaded);
        setOriginal(structuredClone(loaded));
      })
      .catch((error) => {
        if (disposed) return;
        onToast({
          tone: "danger",
          title: t("Não foi possível ler as configurações do PCSX2"),
          detail: errorText(error),
        });
        onClose();
      })
      .finally(() => {
        if (!disposed) setLoading(false);
      });
    return () => {
      disposed = true;
    };
    // O modal recarrega só ao abrir.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const upscale = findEntry(settings, SECTION, UPSCALE);

  const changes = useMemo<Pcsx2Change[]>(() => {
    if (!settings || !original) return [];
    const list: Pcsx2Change[] = [];
    for (const section of settings.sections) {
      const previous = original.sections.find((item) => item.name === section.name);
      for (const entry of section.entries) {
        const before = previous?.entries.find((item) => item.key === entry.key);
        if (!before || before.value !== entry.value) {
          list.push({ section: section.name, key: entry.key, value: entry.value });
        }
      }
    }
    return list;
  }, [settings, original]);

  const filtered = useMemo(() => {
    if (!settings) return [];
    const needle = query.trim().toLowerCase();
    if (!needle) return settings.sections;
    return settings.sections
      .map((section) => {
        if (section.name.toLowerCase().includes(needle)) return section;
        return {
          ...section,
          entries: section.entries.filter((entry) =>
            entry.key.toLowerCase().includes(needle),
          ),
        };
      })
      .filter((section) => section.entries.length > 0);
  }, [settings, query]);

  const sparseChange = useCallback(
    (section: string, entry: Pcsx2Entry) => {
      const before = original?.sections
        .find((item) => item.name === section)
        ?.entries.find((item) => item.key === entry.key);
      return Boolean(before && before.value !== entry.value);
    },
    [original],
  );

  const setScale = (scale: number) => {
    if (!settings) return;
    setSettings(withValue(settings, SECTION, UPSCALE, String(scale)));
  };

  const setEntry = (section: Pcsx2Section, entry: Pcsx2Entry, value: string) => {
    if (!settings) return;
    setSettings(withValue(settings, section.name, entry.key, value));
  };

  const save = useCallback(async () => {
    if (!settings || changes.length === 0) return;
    setSaving(true);
    try {
      const saved = await api.savePcsx2Settings(changes);
      setSettings(saved);
      setOriginal(structuredClone(saved));
      onToast({
        tone: "success",
        title: t("Configurações do PCSX2 salvas"),
        detail: t("Reinicie o PCSX2 para ver a mudança."),
      });
    } catch (error) {
      onToast({
        tone: "danger",
        title: t("Não foi possível salvar as configurações do PCSX2"),
        detail: errorText(error),
      });
    } finally {
      setSaving(false);
    }
  }, [changes, onToast, settings]);

  if (!open) return null;

  const running = Boolean(settings?.running);

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={t("Configurações do PCSX2")}
    >
      <div
        className="modal-overlay__scrim"
        onClick={saving ? undefined : onClose}
        aria-hidden="true"
      />
      <div className="modal-panel pcsx2-settings">
        <header className="modal-head">
          <h2 className="modal-title">{t("Configurações do PCSX2")}</h2>
          <p className="modal-message">
            {t("Edita o PCSX2.ini inteiro. Reinicie o PCSX2 para valer.")}
          </p>
        </header>

        {loading && <p className="modal-hint">{t("Carregando configurações…")}</p>}

        {!loading && settings && (
          <>
            {running && (
              <p className="notice notice--warning" role="status">
                {t("Feche o PCSX2 para salvar as configurações.")}
              </p>
            )}

            <div className="pcsx2-tabs" role="tablist" aria-label={t("Seções do PCSX2")}>
              <button
                type="button"
                role="tab"
                aria-selected={tab === "essential"}
                className={`chip chip--button ${tab === "essential" ? "chip--active" : ""}`}
                data-focusable
                onClick={() => setTab("essential")}
              >
                {t("Essencial")}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tab === "advanced"}
                className={`chip chip--button ${tab === "advanced" ? "chip--active" : ""}`}
                data-focusable
                onClick={() => setTab("advanced")}
              >
                {t("Avançado (todas as chaves)")}
              </button>
            </div>

            {tab === "essential" ? (
              <>
                <p className="pcsx2-label">{t("Resolução interna (upscaling)")}</p>
                <div
                  className="pcsx2-scale"
                  role="group"
                  aria-label={t("Resolução interna (upscaling)")}
                >
                  {SCALES.map((scale) => (
                    <button
                      key={scale}
                      type="button"
                      className={`chip chip--button ${
                        upscale?.value === String(scale) ? "chip--active" : ""
                      }`}
                      data-focusable
                      aria-pressed={upscale?.value === String(scale)}
                      onClick={() => setScale(scale)}
                    >
                      {scale}x{scale === 1 ? ` (${t("Nativo")})` : ""}
                    </button>
                  ))}
                </div>
                <p className="modal-hint">
                  {t("Aumentar a resolução interna melhora a imagem, mas pesa mais na GPU.")}{" "}
                  {t("3x–4x costuma dar um bom ganho de imagem.")}
                </p>
                <p className="modal-hint">{t("A mudança vale para todos os jogos PCSX2.")}</p>
              </>
            ) : (
              <>
                <input
                  className="pcsx2-search"
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  placeholder={t("Buscar chave ou seção…")}
                  aria-label={t("Buscar chave ou seção…")}
                  spellCheck={false}
                  data-focusable
                />
                <p className="modal-hint">
                  {t("As chaves mantêm o nome real do PCSX2.ini. Valor inválido pode quebrar o emulador; o backup permite voltar.")}
                </p>
                <div className="pcsx2-sections" data-scroll-root>
                  {filtered.map((section) => (
                    <details
                      className="pcsx2-section"
                      key={section.name}
                      open={query.trim().length > 0 ? true : undefined}
                    >
                      <summary>
                        {section.name}
                        <span>{section.entries.length}</span>
                      </summary>
                      <div className="pcsx2-entries">
                        {section.entries.map((entry) => (
                          <label
                            className={`pcsx2-entry ${
                              sparseChange(section.name, entry) ? "is-dirty" : ""
                            }`}
                            key={`${section.name}.${entry.key}`}
                          >
                            <code>{entry.key}</code>
                            <input
                              value={entry.value}
                              onChange={(event) =>
                                setEntry(section, entry, event.target.value)
                              }
                              aria-label={`${section.name}.${entry.key}`}
                              spellCheck={false}
                              data-focusable
                            />
                          </label>
                        ))}
                      </div>
                    </details>
                  ))}
                  {filtered.length === 0 && (
                    <p className="modal-hint">{t("Nenhuma chave encontrada.")}</p>
                  )}
                </div>
              </>
            )}

            <code className="modal-path">{t("Arquivo: {path}", { path: settings.path })}</code>
            {changes.length > 0 && (
              <p className="modal-hint">
                {t("{count} alteração(ões) pendente(s)", { count: changes.length })}
              </p>
            )}
          </>
        )}

        {!loading && !settings && (
          <p className="modal-hint">
            {t("Não foi possível ler as configurações do PCSX2")}
          </p>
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
            {t("Cancelar")}
          </button>
          <button
            type="button"
            className="btn btn--primary"
            data-focusable
            disabled={
              !settings || running || saving || loading || changes.length === 0
            }
            onClick={() => void save()}
          >
            {saving ? t("Salvando…") : t("Salvar configurações")}
          </button>
        </div>
      </div>
    </div>
  );
}
