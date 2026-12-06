import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../lib/api";
import { actionLabel, physicalLabel } from "../../lib/controller";
import { errorText } from "../../lib/errors";
import { formatDuration, formatPlaytime } from "../../lib/format";
import { setLanguage, t } from "../../lib/i18n";
import { configure as configureSounds, test as testSound } from "../../lib/sounds";
import type {
  BehaviorSettings,
  ControllerMap,
  DeckSettings,
  Language,
  PhysicalButton,
  PlaytimePreview,
  PlaytimeSyncResult,
  Theme,
  ToastMessage,
} from "../../lib/types";
import type { PhysicalPress } from "../../screens/Settings";
import { ChoiceModal } from "./ChoiceModal";

const ACTION_ORDER: Array<keyof ControllerMap> = [
  "confirm",
  "back",
  "context",
  "secondary",
  "menu",
  "view",
  "lb",
  "rb",
  "lt",
  "rt",
];

const PHYSICAL_ORDER: PhysicalButton[] = [
  "south",
  "east",
  "north",
  "west",
  "start",
  "select",
  "lb",
  "rb",
  "lt",
  "rt",
];



function SkeletonRows() {
  return (
    <div className="deck-pane__skeleton" aria-hidden="true">
      {Array.from({ length: 8 }, (_, index) => (
        <div className="skeleton" key={index} />
      ))}
    </div>
  );
}

export function DeckPane({
  physicalPress,
  onSaved,
  onToast,
  onPlaytimeSynced,
  lutrisRunning,
  gameRunning,
}: {
  physicalPress: PhysicalPress | null;
  onSaved: (settings: DeckSettings) => void;
  onToast: (toast: Omit<ToastMessage, "id">) => void;
  onPlaytimeSynced: () => void;
  lutrisRunning: boolean;
  gameRunning: boolean;
}) {
  const [settings, setSettings] = useState<DeckSettings | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [capturing, setCapturing] = useState<keyof ControllerMap | null>(null);
  const [listAction, setListAction] = useState<keyof ControllerMap | null>(null);
  const [saving, setSaving] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [preview, setPreview] = useState<PlaytimePreview[]>([]);
  const [syncing, setSyncing] = useState(false);
  const physicalChoices = PHYSICAL_ORDER.map((value) => ({
    value,
    label: physicalLabel(value),
  }));

  const captureBaseline = useRef(0);
  const capturePanel = useRef<HTMLDivElement>(null);

  const load = useCallback(() => {
    setLoading(true);
    setError("");
    api
      .deckSettings()
      .then((loaded) => {
        setLanguage(loaded.language);
        setSettings(loaded);
      })
      .catch((cause) => {
        setSettings(null);
        setError(errorText(cause));
      })
      .finally(() => {
        setLoading(false);
      });
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const save = useCallback(
    async (next: DeckSettings, successTitle?: string) => {
      const previous = settings;
      setSettings(next);
      setSaving(true);
      try {
        const saved = await api.saveDeckSettings(next);
        setLanguage(saved.language);
        setSettings(saved);
        onSaved(saved);
        onToast({
          tone: "success",
          title: successTitle ?? t("Ajuste do Deck salvo"),
        });
      } catch (cause) {
        setSettings(previous);
        onToast({
          tone: "danger",
          title: t("Não foi possível salvar o ajuste"),
          detail: errorText(cause),
        });
      } finally {
        setSaving(false);
        setCapturing(null);
        setListAction(null);
      }
    },
    [onSaved, onToast, settings],
  );

  const assign = useCallback(
    (action: keyof ControllerMap, physical: PhysicalButton) => {
      if (!settings) return;
      const current = settings.controller[action];
      if (physical === current) return;
      const owner = ACTION_ORDER.find(
        (key) =>
          key !== action && settings.controller[key] === physical,
      );
      const controller: ControllerMap = {
        ...settings.controller,
        [action]: physical,
      };
      if (owner) controller[owner] = current;
      const next: DeckSettings = { ...settings, controller };
      void save(
        next,
        owner ? `Trocado com ${actionLabel(owner)}` : undefined,
      );
    },
    [save, settings],
  );

  useEffect(() => {
    if (!capturing) return;
    // O clique em "Capturar" pode ser disparado pelo mesmo press físico que
    // abriu o overlay (A). O state `physicalPress` só chega a este render,
    // então a base é sincronizada aqui para não capturar o botão de abertura.
    // Depende apenas de `capturing`: presses seguintes devem ser capturados.
    captureBaseline.current = physicalPress?.seq ?? 0;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [capturing]);

  useEffect(() => {
    if (!capturing || !physicalPress) return;
    if (physicalPress.seq <= captureBaseline.current) return;
    assign(capturing, physicalPress.button);
    setCapturing(null);
  }, [assign, capturing, physicalPress]);

  useEffect(() => {
    if (!capturing) return;
    const timer = window.setTimeout(() => {
      capturePanel.current
        ?.querySelector<HTMLElement>("[data-modal-close]")
        ?.focus();
    }, 60);
    return () => window.clearTimeout(timer);
  }, [capturing]);

  useEffect(() => {
    if (!capturing) return;
    const handler = (event: KeyboardEvent) => {
      if (event.key !== "Escape" && event.key !== "Enter") return;
      event.preventDefault();
      event.stopImmediatePropagation();
      setCapturing(null);
    };
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [capturing]);

  const startCapture = useCallback(
    (action: keyof ControllerMap) => {
      if (saving) return;
      captureBaseline.current = physicalPress?.seq ?? 0;
      setListAction(null);
      setCapturing(action);
    },
    [physicalPress, saving],
  );

  const openList = useCallback(
    (action: keyof ControllerMap) => {
      if (saving) return;
      setCapturing(null);
      setListAction(action);
    },
    [saving],
  );

  const pickPhysical = useCallback(
    (value: unknown) => {
      const action = listAction;
      setListAction(null);
      if (!action) return;
      assign(action, value as PhysicalButton);
    },
    [assign, listAction],
  );

  const toggleBehavior = useCallback(
    (key: keyof BehaviorSettings) => {
      if (!settings || saving) return;
      const next: DeckSettings = {
        ...settings,
        behavior: { ...settings.behavior, [key]: !settings.behavior[key] },
      };
      void save(next);
    },
    [save, saving, settings],
  );

  const chooseTheme = useCallback(
    (theme: Theme) => {
      if (!settings || saving || settings.theme === theme) return;
      void save({ ...settings, theme }, t("Ajuste do Deck salvo"));
    },
    [save, saving, settings],
  );

  const chooseLanguage = useCallback(
    (language: Language) => {
      if (!settings || saving || settings.language === language) return;
      void save({ ...settings, language }, t("Ajuste do Deck salvo"));
    },
    [save, saving, settings],
  );

  const toggleSounds = useCallback(() => {
    if (!settings || saving) return;
    const enabled = !settings.sounds.enabled;
    configureSounds({ enabled });
    if (enabled) testSound();
    void save(
      { ...settings, sounds: { enabled } },
      enabled ? t("Sons ligados") : t("Sons desligados"),
    );
  }, [save, saving, settings]);

  const playTest = useCallback(() => {
    if (!settings?.sounds.enabled) return;
    configureSounds({ enabled: true });
    testSound();
  }, [settings]);

  const openPlaytimePreview = useCallback(async () => {
    setPreviewOpen(true);
    setPreviewLoading(true);
    setPreview([]);
    try {
      setPreview(await api.playtimePreview());
    } catch (cause) {
      setPreviewOpen(false);
      onToast({
        tone: "danger",
        title: t("Não foi possível calcular a prévia"),
        detail: errorText(cause),
      });
    } finally {
      setPreviewLoading(false);
    }
  }, [onToast]);

  const confirmPlaytimeSync = useCallback(async () => {
    setSyncing(true);
    try {
      const result: PlaytimeSyncResult = await api.syncPlaytime();
      setPreviewOpen(false);
      onPlaytimeSynced();
      if (result.sessions === 0) {
        onToast({
          tone: "success",
          title: t("Nada novo para sincronizar"),
          detail: result.skippedSessions
            ? t("{count} sessão(ões) de jogos removidos foram ignoradas.", { count: result.skippedSessions })
            : undefined,
        });
      } else {
        onToast({
          tone: "success",
          title: t("{count} sessão(ões) sincronizadas", { count: result.sessions }),
          detail: t("{duration} em {games} jogo(s).", {
            duration: formatDuration(result.addedMs),
            games: result.games,
          }),
        });
      }
    } catch (cause) {
      onToast({
        tone: "danger",
        title: t("Não foi possível sincronizar o tempo"),
        detail: errorText(cause),
      });
    } finally {
      setSyncing(false);
    }
  }, [onPlaytimeSynced, onToast]);

  const playtimeBlocked = lutrisRunning || gameRunning;
  const totalPending = preview.reduce((sum, row) => sum + row.pendingMs, 0);

  if (loading && !settings) {
    return (
      <div className="deck-pane" aria-busy="true">
        <p className="deck-pane__status">{t("Carregando ajustes do Deck…")}</p>
        <SkeletonRows />
      </div>
    );
  }

  if (error && !settings) {
    return (
      <div className="deck-pane">
        <div className="notice notice--warning" role="status">
          {t("Não foi possível carregar os ajustes do Deck.")} {error}
        </div>
        <button
          type="button"
          className="btn btn--ghost deck-pane__retry"
          data-focusable
          onClick={load}
        >
          {t("Tentar de novo")}
        </button>
      </div>
    );
  }

  if (!settings) {
    return null;
  }

  return (
    <div className="deck-pane" aria-busy={saving || undefined}>
      <section className="deck-section" aria-label={t("Controle")}>
        <div className="deck-section__head">
          <h2>{t("Controle")}</h2>
          <p>{t("Escolha qual botão físico dispara cada ação. O Guide fica fixo e não pode ser remapeado.")}</p>
        </div>

        <div className="deck-list">
          {ACTION_ORDER.map((action) => {
            const physical = settings.controller[action];
            return (
              <div className="deck-row" key={action}>
                <div className="deck-row__text">
                  <span className="deck-row__title">{actionLabel(action)}</span>
                  <span className="deck-row__physical">
                    {physicalLabel(physical)}
                  </span>
                </div>
                <div className="deck-row__actions">
                  <button
                    type="button"
                    className="btn btn--ghost deck-row__button"
                    data-focusable
                    disabled={saving}
                    onClick={() => startCapture(action)}
                  >
                    {t("Capturar")}
                  </button>
                  <button
                    type="button"
                    className="btn btn--ghost deck-row__button"
                    data-focusable
                    disabled={saving}
                    onClick={() => openList(action)}
                  >
                    {t("Escolher na lista")}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      <section className="deck-section" aria-label={t("Comportamento")}>
        <div className="deck-section__head">
          <h2>{t("Comportamento")}</h2>
          <p>{t("Estes ajustes salvam na hora, sem botão de confirmar.")}</p>
        </div>

        <div className="deck-list">
          <div className="deck-row deck-row--behavior">
            <div className="deck-row__text">
              <span className="deck-row__title">
                {t("Confirmar antes de desinstalar")}
              </span>
              <span className="deck-row__help">
                {t("Abre uma confirmação antes de chamar o Lutris para desinstalar.")}
              </span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.behavior.confirmDestructive}
              aria-label={t("Confirmar antes de desinstalar")}
              className={`deck-switch ${
                settings.behavior.confirmDestructive ? "is-on" : ""
              }`}
              data-focusable
              disabled={saving}
              onClick={() => toggleBehavior("confirmDestructive")}
            >
              <span className="deck-switch__track" aria-hidden="true">
                <span className="deck-switch__thumb" />
              </span>
              <span className="deck-switch__label">
                {settings.behavior.confirmDestructive ? t("Ligado") : t("Desligado")}
              </span>
            </button>
          </div>

          <div className="deck-row deck-row--behavior">
            <div className="deck-row__text">
              <span className="deck-row__title">{t("Reduzir movimento")}</span>
              <span className="deck-row__help">
                {t("Remove transições e animações do Deck.")}
              </span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.behavior.reduceMotion}
              aria-label={t("Reduzir movimento")}
              className={`deck-switch ${
                settings.behavior.reduceMotion ? "is-on" : ""
              }`}
              data-focusable
              disabled={saving}
              onClick={() => toggleBehavior("reduceMotion")}
            >
              <span className="deck-switch__track" aria-hidden="true">
                <span className="deck-switch__thumb" />
              </span>
              <span className="deck-switch__label">
                {settings.behavior.reduceMotion ? t("Ligado") : t("Desligado")}
              </span>
            </button>
          </div>
        </div>
      </section>

      <section className="deck-section" aria-label={t("Aparência e som")}>
        <div className="deck-section__head">
          <h2>{t("Aparência e som")}</h2>
          <p>{t("Estes ajustes também salvam na hora.")}</p>
        </div>

        <div className="deck-list">
          <div className="deck-row">
            <div className="deck-row__text">
              <span className="deck-row__title">{t("Tema")}</span>
              <span className="deck-row__help">
                {t("Papel quente para ambientes claros; o escuro é o padrão.")}
              </span>
            </div>
            <div className="deck-row__actions">
              <button
                type="button"
                className={`btn btn--sm ${
                  settings.theme === "dark" ? "btn--primary" : "btn--ghost"
                }`}
                data-focusable
                disabled={saving}
                onClick={() => chooseTheme("dark")}
              >
                {t("Escuro")}
              </button>
              <button
                type="button"
                className={`btn btn--sm ${
                  settings.theme === "light" ? "btn--primary" : "btn--ghost"
                }`}
                data-focusable
                disabled={saving}
                onClick={() => chooseTheme("light")}
              >
                {t("Claro")}
              </button>
            </div>
          </div>

          <div className="deck-row">
            <div className="deck-row__text">
              <span className="deck-row__title">{t("Idioma")}</span>
              <span className="deck-row__help">
                {t("Muda a interface na hora.")}
              </span>
            </div>
            <div className="deck-row__actions">
              <button
                type="button"
                className={`btn btn--sm ${
                  settings.language === "pt-BR" ? "btn--primary" : "btn--ghost"
                }`}
                data-focusable
                disabled={saving}
                onClick={() => chooseLanguage("pt-BR")}
              >
                {t("Português (Brasil)")}
              </button>
              <button
                type="button"
                className={`btn btn--sm ${
                  settings.language === "en-US" ? "btn--primary" : "btn--ghost"
                }`}
                data-focusable
                disabled={saving}
                onClick={() => chooseLanguage("en-US")}
              >
                {t("English (US)")}
              </button>
            </div>
          </div>

          <div className="deck-row">
            <div className="deck-row__text">
              <span className="deck-row__title">{t("Sons de navegação")}</span>
              <span className="deck-row__help">
                {t("Foco, confirmar, voltar e erro. Desligado por padrão.")}
              </span>
            </div>
            <div className="deck-row__actions">
              <button
                type="button"
                role="switch"
                aria-checked={settings.sounds.enabled}
                aria-label={t("Sons de navegação")}
                className={`deck-switch ${
                  settings.sounds.enabled ? "is-on" : ""
                }`}
                data-focusable
                disabled={saving}
                onClick={toggleSounds}
              >
                <span className="deck-switch__track" aria-hidden="true">
                  <span className="deck-switch__thumb" />
                </span>
                <span className="deck-switch__label">
                  {settings.sounds.enabled ? t("Ligado") : t("Desligado")}
                </span>
              </button>
              <button
                type="button"
                className="btn btn--ghost btn--sm"
                data-focusable
                disabled={saving || !settings.sounds.enabled}
                onClick={playTest}
              >
                {t("Testar som")}
              </button>
            </div>
          </div>
        </div>
      </section>

      <section className="deck-section" aria-label={t("Tempo jogado")}>
        <div className="deck-section__head">
          <h2>{t("Tempo jogado")}</h2>
          <p>{t("O Deck registra as sessões que lançou. Sincronizar grava esse tempo no pga.db do Lutris, com backup e transação.")}</p>
        </div>

        <div className="deck-list">
          <div className="deck-row">
            <div className="deck-row__text">
              <span className="deck-row__title">{t("Sincronizar tempo do Deck")}</span>
              <span className="deck-row__help">
                {playtimeBlocked
                  ? t("Feche o Lutris e o jogo para liberar a sincronização.")
                  : t("Manual, com prévia e confirmação. Nunca roda sozinho.")}
              </span>
            </div>
            <div className="deck-row__actions">
              <button
                type="button"
                className="btn btn--ghost btn--sm"
                data-focusable
                disabled={saving || syncing || playtimeBlocked}
                onClick={() => void openPlaytimePreview()}
              >
                {t("Ver prévia…")}
              </button>
            </div>
          </div>
        </div>
      </section>

      <p className="deck-note">
        {t("Guide continua fixo: segure para voltar ao jogo. O mapeamento vale na hora, sem reiniciar. Tema, sons, tempo e idioma salvam sem reiniciar.")}
      </p>

      {saving && (
        <p className="deck-pane__saving" role="status">
          {t("Salvando…")}
        </p>
      )}

      {capturing && (
        <div
          className="modal-overlay"
          data-capture-modal
          role="dialog"
          aria-modal="true"
          aria-label={t("Capturar {action}", { action: actionLabel(capturing) })}
        >
          <div
            className="modal-overlay__scrim"
            onClick={() => setCapturing(null)}
            aria-hidden="true"
          />
          <div className="modal-panel deck-capture" ref={capturePanel}>
            <header className="modal-head">
              <h2 className="modal-title">
                {t("Capturar {action}", { action: actionLabel(capturing) })}
              </h2>
              <p className="modal-message">
                {t("Pressione qualquer botão do controle (A/B, LB/RB, Start…).")}
              </p>
            </header>

            <div className="modal-actions">
              <button
                type="button"
                className="btn"
                data-focusable
                data-modal-close
                onClick={() => setCapturing(null)}
              >
                {t("Cancelar")}
              </button>
            </div>
          </div>
        </div>
      )}

      {listAction && (
        <ChoiceModal
          title={t("Botão para {action}", { action: actionLabel(listAction) })}
          choices={physicalChoices}
          current={settings.controller[listAction]}
          onPick={pickPhysical}
          onClose={() => setListAction(null)}
        />
      )}

      {previewOpen && (
        <div
          className="modal-overlay"
          role="dialog"
          aria-modal="true"
          aria-label={t("Prévia da sincronização")}
        >
          <div
            className="modal-overlay__scrim"
            onClick={syncing ? undefined : () => setPreviewOpen(false)}
            aria-hidden="true"
          />
          <div className="modal-panel playtime-preview">
            <header className="modal-head">
              <h2 className="modal-title">{t("Prévia da sincronização")}</h2>
              <p className="modal-message">
                {t("O tempo do Deck será somado ao tempo que o Lutris já registra. Um backup do pga.db é criado antes.")}
              </p>
            </header>

            {previewLoading ? (
              <p className="modal-hint">{t("Calculando…")}</p>
            ) : preview.length === 0 ? (
              <p className="modal-hint">
                {t("Nenhuma sessão pendente. Nada será escrito no banco.")}
              </p>
            ) : (
              <div className="playtime-preview__table" role="table">
                <div className="playtime-preview__row playtime-preview__row--head" role="row">
                  <span role="columnheader">{t("Jogo")}</span>
                  <span role="columnheader">{t("No Lutris")}</span>
                  <span role="columnheader">{t("Do Deck")}</span>
                  <span role="columnheader">{t("Depois")}</span>
                </div>
                {preview.map((row) => (
                  <div className="playtime-preview__row" role="row" key={row.gameId}>
                    <span role="cell">{row.name}</span>
                    <span role="cell">{formatPlaytime(row.dbSeconds)}</span>
                    <span role="cell">{formatDuration(row.pendingMs)}</span>
                    <span role="cell">{formatPlaytime(row.newSeconds)}</span>
                  </div>
                ))}
                <div className="playtime-preview__row playtime-preview__row--total" role="row">
                  <span role="cell">{t("Total pendente")}</span>
                  <span role="cell" />
                  <span role="cell">{formatDuration(totalPending)}</span>
                  <span role="cell" />
                </div>
              </div>
            )}

            <div className="modal-actions">
              <button
                type="button"
                className="btn"
                data-focusable
                data-modal-close
                disabled={syncing}
                onClick={() => setPreviewOpen(false)}
              >
                {t("Cancelar")}
              </button>
              <button
                type="button"
                className="btn btn--primary"
                data-focusable
                disabled={syncing || previewLoading || preview.length === 0}
                onClick={() => void confirmPlaytimeSync()}
              >
                {syncing ? t("Sincronizando…") : t("Sincronizar")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
