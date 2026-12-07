import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
} from "react";
import {
  ExternalLink,
  FileCode2,
  FolderOpen,
  History,
  RefreshCw,
} from "lucide-react";
import { ConfirmModal } from "../components/ConfirmModal";
import { ConfigPane } from "../components/settings/ConfigPane";
import type { ConfigPaneHandle } from "../components/settings/ConfigPane";
import { DeckPane } from "../components/settings/DeckPane";
import { Pcsx2GraphicsModal } from "../components/settings/Pcsx2GraphicsModal";
import { SettingsHeader } from "../components/settings/SettingsHeader";
import { SettingsTabs } from "../components/settings/SettingsTabs";
import { api } from "../lib/api";
import { runnerName } from "../lib/format";
import { t } from "../lib/i18n";
import type {
  ConfigView,
  DeckSettings,
  Game,
  PhysicalButton,
  SchemaResponse,
  ToastMessage,
} from "../lib/types";

export type SettingsTab = "system" | "runner" | "deck" | "game";

export interface SettingsHandle {
  requestClose: () => void;
  switchTab: (delta: number) => void;
  openHistory: () => void;
  openRunner: (slug: string) => void;
  isDirty: () => boolean;
  removeFocused: () => void;
}

export interface PhysicalPress {
  button: PhysicalButton;
  seq: number;
}

export const SettingsScreen = forwardRef<
  SettingsHandle,
  {
    game: Game | null;
    onBack: () => void;
    onOpenLutris: () => void;
    onToast: (toast: Omit<ToastMessage, "id">) => void;
    onDeckSettingsChange: (settings: DeckSettings) => void;
    onPlaytimeSynced: () => void;
    physicalPress: PhysicalPress | null;
    lutrisRunning: boolean;
    gameRunning: boolean;
  }
>(function SettingsScreen(
  {
    game,
    onBack,
    onOpenLutris,
    onToast,
    onDeckSettingsChange,
    onPlaytimeSynced,
    physicalPress,
    lutrisRunning,
    gameRunning,
  },
  ref,
) {
  const gameId = game?.id ?? null;
  const gameRunner = game?.runner ?? null;
  const [tab, setTab] = useState<SettingsTab>(gameId === null ? "system" : "game");
  const [schema, setSchema] = useState<SchemaResponse | null>(null);
  const [schemaError, setSchemaError] = useState(false);
  const [selectedRunner, setSelectedRunner] = useState("wine");
  const [visitedRunners, setVisitedRunners] = useState<string[]>([]);
  const [activeView, setActiveView] = useState<ConfigView | null>(null);
  const [dirtyCount, setDirtyCount] = useState(0);
  const [discardOpen, setDiscardOpen] = useState(false);
  const [schemaReloadOpen, setSchemaReloadOpen] = useState(false);
  const [schemaReloading, setSchemaReloading] = useState(false);
  const [schemaEpoch, setSchemaEpoch] = useState(0);
  const [pcsx2Open, setPcsx2Open] = useState(false);

  const paneRefs = useRef(new Map<string, ConfigPaneHandle>());
  const viewsRef = useRef(new Map<string, ConfigView>());
  const dirtyScopes = useRef(new Map<string, boolean>());

  useEffect(() => {
    setSchemaError(false);
    api
      .configSchema()
      .then(setSchema)
      .catch(() => {
        setSchema(null);
        setSchemaError(true);
      });
  }, []);

  useEffect(() => {
    if (!schema) return;
    const slugs = schema.runners.map((runner) => runner.slug);
    if (slugs.length === 0) return;
    const initial = slugs.includes(selectedRunner) ? selectedRunner : slugs[0];
    setSelectedRunner(initial);
    setVisitedRunners((list) => (list.length > 0 ? list : [initial]));
    // Só a chegada do schema define o runner inicial.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [schema]);

  useEffect(() => {
    setTab(gameId === null ? "system" : "game");
  }, [gameId]);

  const tabs: Array<{ id: SettingsTab; label: string }> = game
    ? [
        { id: "game", label: t("Jogo") },
        ...(gameRunner
          ? [{ id: "runner" as SettingsTab, label: runnerName(gameRunner) ?? t("Runner") }]
          : []),
        { id: "system", label: t("Sistema") },
      ]
    : [
        { id: "system", label: t("Sistema") },
        { id: "runner", label: t("Runners") },
        { id: "deck", label: t("Deck") },
      ];

  const activeKey = game
    ? `game:${game.id}`
    : tab === "system"
      ? "system"
      : tab === "runner"
        ? `runner:${selectedRunner}`
        : "deck";

  // Um único pane para o arquivo do jogo; a aba só filtra as seções.
  const gameSections =
    tab === "runner" && gameRunner
      ? [gameRunner]
      : tab === "system" && game
        ? ["system"]
        : ["game"];

  const gameFileMissing = Boolean(game) && !game?.configPath;

  const activeKeyRef = useRef(activeKey);
  activeKeyRef.current = activeKey;

  useEffect(() => {
    setActiveView(viewsRef.current.get(activeKey) ?? null);
  }, [activeKey]);

  const handleView = useCallback((key: string, view: ConfigView) => {
    viewsRef.current.set(key, view);
    if (key === activeKeyRef.current) setActiveView(view);
  }, []);

  const chooseRunner = useCallback((slug: string) => {
    setSelectedRunner(slug);
    setVisitedRunners((list) => (list.includes(slug) ? list : [...list, slug]));
  }, []);

  const switchTab = useCallback(
    (delta: number) => {
      setTab((current) => {
        const index = tabs.findIndex((item) => item.id === current);
        return tabs[(index + delta + tabs.length) % tabs.length].id;
      });
      window.setTimeout(() => {
        document
          .querySelector<HTMLElement>(".settings-tab[aria-selected='true']")
          ?.focus();
      }, 0);
    },
    [tabs],
  );

  const handleDirtyChange = useCallback((key: string, dirty: boolean) => {
    const previous = dirtyScopes.current.get(key);
    if (previous === dirty) return;
    dirtyScopes.current.set(key, dirty);
    if (dirty) {
      setDirtyCount((count) => count + 1);
    } else if (previous) {
      setDirtyCount((count) => Math.max(0, count - 1));
    }
  }, []);

  const discardAll = useCallback(() => {
    paneRefs.current.forEach((pane) => pane.discardDraft());
    setDiscardOpen(false);
  }, []);

  // Força uma nova extração do catálogo. O epoch remonta os panes para que
  // todos leiam a view com o schema atualizado; um catálogo degradado
  // transitório deixa de exigir reiniciar o app.
  const reloadSchema = useCallback(async () => {
    setSchemaReloading(true);
    try {
      const next = await api.configSchema(true);
      setSchema(next);
      setSchemaError(false);
    } catch {
      setSchema(null);
      setSchemaError(true);
    } finally {
      setSchemaReloading(false);
      setSchemaEpoch((value) => value + 1);
    }
  }, []);

  const requestSchemaReload = useCallback(() => {
    if (dirtyCount > 0) setSchemaReloadOpen(true);
    else void reloadSchema();
  }, [dirtyCount, reloadSchema]);

  const requestClose = useCallback(() => {
    if (dirtyCount === 0) {
      onBack();
      return;
    }
    setDiscardOpen(true);
  }, [dirtyCount, onBack]);

  const removeFocused = useCallback(() => {
    const active = document.activeElement as HTMLElement | null;
    const row = active?.closest(".option-row");
    row?.querySelector<HTMLElement>("[data-settings-remove]")?.click();
  }, []);

  const openRunner = useCallback((slug: string) => {
    setTab("runner");
    setSelectedRunner(slug);
    setVisitedRunners((list) => (list.includes(slug) ? list : [...list, slug]));
  }, []);

  useImperativeHandle(
    ref,
    () => ({
      requestClose,
      switchTab,
      openHistory: () => paneRefs.current.get(activeKey)?.openHistory(),
      openRunner,
      isDirty: () => dirtyCount > 0,
      removeFocused,
    }),
    [activeKey, dirtyCount, openRunner, removeFocused, requestClose, switchTab],
  );

  const subtitle = game
    ? t("As mudanças vão apenas para o arquivo deste jogo.")
    : tab === "system"
      ? t("Opções globais do Lutris, herdadas por todos os jogos.")
      : tab === "runner"
        ? t("Configuração do runner selecionado.")
        : tab === "deck"
          ? t("Comportamento do Deck e dos controles.")
          : t("Sistema, runners e comportamento do Deck.");

  const headerPath = game ? game.configPath ?? undefined : activeView?.targetPath;
  const headerPathNote = game
    ? game.configPath
      ? activeView && !activeView.exists
        ? t("arquivo será criado")
        : undefined
      : t("sem arquivo de configuração")
    : activeView && !activeView.exists
      ? t("arquivo será criado")
      : undefined;

  const runnerTrail =
    !game && tab === "runner" && schema ? (
      <div className="settings__trail chips" role="group" aria-label={t("Runners")}>
        {schema.runners.map((runner) => (
          <button
            key={runner.slug}
            type="button"
            className={`chip chip--button settings__runner-chip ${
              runner.slug === selectedRunner ? "chip--active" : ""
            }`}
            aria-pressed={runner.slug === selectedRunner}
            data-focusable
            onClick={() => chooseRunner(runner.slug)}
          >
            {runner.label}
          </button>
        ))}
      </div>
    ) : undefined;

  return (
    <section className="settings" aria-label={t("Ajustes")}>
      <SettingsHeader
        title={game ? t("{name} · Configuração", { name: game.name }) : t("Ajustes")}
        subtitle={subtitle}
        path={headerPath}
        pathNote={headerPathNote}
        actions={
          tab === "deck" || gameFileMissing ? undefined : (
            <>
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                disabled={schemaReloading}
                onClick={requestSchemaReload}
                title={t("Reextrai o catálogo de opções do Lutris")}
              >
                <RefreshCw size={16} aria-hidden="true" />{" "}
                {schemaReloading ? t("Recarregando catálogo…") : t("Recarregar catálogo")}
              </button>
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                disabled={!activeView}
                onClick={() =>
                  activeView && void api.openPath(activeView.targetPath)
                }
              >
                <FolderOpen size={16} aria-hidden="true" /> {t("Abrir arquivo")}
              </button>
              <button
                type="button"
                className={`btn ${activeView?.degraded ? "btn--primary" : "btn--ghost"}`}
                data-focusable
                title={
                  activeView?.degraded
                    ? t("Catálogo indisponível; edite pelo YAML bruto.")
                    : undefined
                }
                onClick={() => paneRefs.current.get(activeKey)?.openRaw()}
              >
                <FileCode2 size={16} aria-hidden="true" /> YAML bruto
              </button>
              <button
                type="button"
                className="btn btn--ghost"
                data-focusable
                onClick={() => paneRefs.current.get(activeKey)?.openHistory()}
              >
                <History size={16} aria-hidden="true" /> {t("Histórico")}
              </button>
            </>
          )
        }
        onBack={requestClose}
        onOpenLutris={onOpenLutris}
        onReload={
          activeKey === "deck" || gameFileMissing
            ? undefined
            : () => paneRefs.current.get(activeKey)?.reload()
        }
      />
      <SettingsTabs tabs={tabs} active={tab} onChange={setTab} trail={runnerTrail} />
      <div className="settings__body" data-scroll-root>
        {((gameRunner === "pcsx2" && tab === "runner") ||
          (!game && tab === "runner" && selectedRunner === "pcsx2")) && (
          <div className="settings__pcsx2-shortcut">
            <button
              type="button"
              className="btn btn--primary"
              data-focusable
              onClick={() => setPcsx2Open(true)}
            >
              {t("Abrir configurações do PCSX2")}
            </button>
            <p>{t("Inclui upscaling e todas as chaves do PCSX2.ini.")}</p>
          </div>
        )}
        {!schema && !schemaError && (
          <p className="settings__status">{t("Carregando catálogo…")}</p>
        )}
        {schemaError && (
          <div className="notice notice--warning" role="status">
            {t("Catálogo indisponível; use o YAML bruto.")}
          </div>
        )}

        {!game && (
          <div hidden={tab !== "system"}>
            <ConfigPane
              key={`system:${schemaEpoch}`}
              ref={(handle) => {
                if (handle) paneRefs.current.set("system", handle);
                else paneRefs.current.delete("system");
              }}
              scope={{ kind: "system" }}
              sections={["system"]}
              title={t("Sistema")}
              lutrisRunning={lutrisRunning}
              onToast={onToast}
              onDirtyChange={(dirty) => handleDirtyChange("system", dirty)}
              onView={(view) => handleView("system", view)}
            />
          </div>
        )}

        {game &&
          (game.configPath ? (
            <ConfigPane
              key={`game:${game.id}:${schemaEpoch}`}
              ref={(handle) => {
                if (handle) paneRefs.current.set(`game:${game.id}`, handle);
                else paneRefs.current.delete(`game:${game.id}`);
              }}
              scope={{ kind: "game", gameId: game.id }}
              sections={gameSections}
              title={game.name}
              lutrisRunning={lutrisRunning}
              onToast={onToast}
              onDirtyChange={(dirty) =>
                handleDirtyChange(`game:${game.id}`, dirty)
              }
              onView={(view) => handleView(`game:${game.id}`, view)}
            />
          ) : (
            <div
              className="settings__missing"
              role="region"
              aria-label={t("Configuração indisponível")}
            >
              <p>{t("O Lutris não registrou um arquivo de configuração para este jogo.")}</p>
              <p>
                {t("Sem esse arquivo o Deck não tem onde gravar as mudanças e não adivinha caminhos. Configure o jogo pelo Lutris.")}
              </p>
              <button
                type="button"
                className="btn"
                data-focusable
                onClick={onOpenLutris}
              >
                <ExternalLink size={16} aria-hidden="true" /> {t("Abrir Lutris")}
              </button>
            </div>
          ))}

        {!game && tab === "runner" && !schema && (
          <p className="settings__placeholder">
            {schemaError
              ? t("Runners indisponíveis; edite pelo YAML bruto.")
              : t("Carregando catálogo…")}
          </p>
        )}

        {!game &&
          schema &&
          visitedRunners.map((slug) => {
            const runner = schema.runners.find((item) => item.slug === slug);
            const label = runner?.label ?? slug;
            const key = `runner:${slug}`;
            return (
              <div key={key} hidden={tab !== "runner" || selectedRunner !== slug}>
                <ConfigPane
                  key={`${key}:${schemaEpoch}`}
                  ref={(handle) => {
                    if (handle) paneRefs.current.set(key, handle);
                    else paneRefs.current.delete(key);
                  }}
                  scope={{ kind: "runner", runner: slug }}
                  sections={[slug, "system"]}
                  title={label}
                  lutrisRunning={lutrisRunning}
                  onToast={onToast}
                  onDirtyChange={(dirty) => handleDirtyChange(key, dirty)}
                  onView={(view) => handleView(key, view)}
                />
              </div>
            );
          })}

        {!game && tab === "deck" && (
          <DeckPane
            physicalPress={physicalPress}
            onSaved={onDeckSettingsChange}
            onPlaytimeSynced={onPlaytimeSynced}
            onToast={onToast}
            lutrisRunning={lutrisRunning}
            gameRunning={gameRunning}
          />
        )}
      </div>

      {schemaReloadOpen && (
        <ConfirmModal
          title={t("Descartar alterações e recarregar o catálogo?")}
          message={t("Há rascunhos não salvos. Recarregar o catálogo agora descarta essas alterações.")}
          confirmLabel={t("Descartar e recarregar")}
          cancelLabel={t("Cancelar")}
          tone="danger"
          onConfirm={() => {
            setSchemaReloadOpen(false);
            discardAll();
            void reloadSchema();
          }}
          onCancel={() => setSchemaReloadOpen(false)}
        />
      )}

      <Pcsx2GraphicsModal
        open={pcsx2Open}
        onClose={() => setPcsx2Open(false)}
        onToast={onToast}
      />

      {discardOpen && (
        <ConfirmModal
          title={t("Descartar alterações?")}
          message={t("Há alterações ainda não salvas. Se sair agora, elas serão perdidas.")}
          confirmLabel={t("Descartar e sair")}
          cancelLabel={t("Continuar editando")}
          tone="danger"
          onConfirm={() => {
            discardAll();
            onBack();
          }}
          onCancel={() => setDiscardOpen(false)}
        />
      )}
    </section>
  );
});
