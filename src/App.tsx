import { useCallback, useEffect, useRef, useState } from "react";
import { api, isDemo } from "./lib/api";
import { errorText } from "./lib/errors";
import { formatDuration } from "./lib/format";
import { activateActive, focusFirst, moveFocus, scrollPage } from "./lib/focus";
import { useGameEvents, useGamepad, useKeyboard } from "./lib/gamepad";
import { setLanguage, t } from "./lib/i18n";
import { configure as configureSounds, play as playSound } from "./lib/sounds";
import type {
  DeckSettings,
  Dir,
  EnvironmentInfo,
  Game,
  GameExitedEvent,
  GamepadMessage,
  GameRunningEvent,
  GlyphFamily,
  HomeData,
  LibraryIntent,
  Route,
  RunningInfo,
  SessionRecord,
  SessionStats,
  ToastMessage,
} from "./lib/types";
import { Backdrop } from "./components/Backdrop";
import { ConfirmModal } from "./components/ConfirmModal";
import { HintBar } from "./components/HintBar";
import { Home } from "./components/Home";
import { GamePage } from "./components/GamePage";
import type { LibraryShelfHandle } from "./components/LibraryShelf";
import { LaunchOverlay, QuickPanel, RunningBanner, ToastStack } from "./components/Overlays";
import { SearchOverlay } from "./components/SearchOverlay";
import { ErrorScreen, Splash } from "./components/States";
import { TopBar } from "./components/TopBar";
import { Library } from "./screens/Library";
import { AddGamesScreen } from "./screens/AddGames";
import { RunnersScreen } from "./screens/Runners";
import { SettingsScreen } from "./screens/Settings";
import type { PhysicalPress, SettingsHandle } from "./screens/Settings";
import { System } from "./screens/System";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/app.css";

const routeOrder: Route[] = ["home", "library", "settings", "system"];

function normalizeFamily(value: string | null | undefined): GlyphFamily {
  if (value === "xbox" || value === "playstation" || value === "switch" || value === "keyboard") {
    return value;
  }
  return value ? "generic" : "keyboard";
}

export default function App() {
  const [boot, setBoot] = useState<"loading" | "ready" | "error">("loading");
  const [bootError, setBootError] = useState("");
  const [environment, setEnvironment] = useState<EnvironmentInfo | null>(null);
  const [home, setHome] = useState<HomeData | null>(null);
  const [games, setGames] = useState<Game[]>([]);
  const [gamesLoading, setGamesLoading] = useState(true);
  const [librarySelection, setLibrarySelection] = useState<number | null>(null);
  const [libraryIntent, setLibraryIntent] = useState<LibraryIntent | null>(null);
  const [route, setRoute] = useState<Route>("home");
  const [zone, setZone] = useState<"nav" | "grid">("nav");
  const [family, setFamily] = useState<GlyphFamily>("keyboard");
  const [focusedGame, setFocusedGame] = useState<Game | null>(null);
  const [panelGame, setPanelGame] = useState<Game | null>(null);
  const [launching, setLaunching] = useState<Game | null>(null);
  const [runningGame, setRunningGame] = useState<RunningInfo | null>(null);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [version, setVersion] = useState<string | null>(null);
  const [lastSession, setLastSession] = useState<SessionRecord | null>(null);
  const [gamePage, setGamePage] = useState<Game | null>(null);
  const [returnRoute, setReturnRoute] = useState<Route>("library");
  const [gameStats, setGameStats] = useState<SessionStats | null>(null);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResultCount, setSearchResultCount] = useState(0);
  const [settingsGame, setSettingsGame] = useState<Game | null>(null);
  const [deckSettings, setDeckSettings] = useState<DeckSettings | null>(null);
  const [physicalPress, setPhysicalPress] = useState<PhysicalPress | null>(null);
  const [pendingUninstall, setPendingUninstall] = useState(false);

  const gridRef = useRef<LibraryShelfHandle | null>(null);
  const settingsRef = useRef<SettingsHandle | null>(null);
  const settingsReturnFocus = useRef(false);
  const toastSeq = useRef(0);
  const physicalSeq = useRef(0);
  const stateRef = useRef({
    route,
    zone,
    panelGame,
    launching,
    focusedGame,
    runningGame,
    gamePage,
    returnRoute,
    searchOpen,
    settingsGame,
    pendingUninstall,
  });
  stateRef.current = {
    route,
    zone,
    panelGame,
    launching,
    focusedGame,
    runningGame,
    gamePage,
    returnRoute,
    searchOpen,
    settingsGame,
    pendingUninstall,
  };

  const pushToast = useCallback((toast: Omit<ToastMessage, "id">) => {
    if (toast.tone === "danger") playSound("error");
    const id = ++toastSeq.current;
    setToasts((list) => [...list.slice(-2), { id, ...toast }]);
    const ttl = toast.tone === "danger" ? 12_000 : 6_500;
    window.setTimeout(() => {
      setToasts((list) => list.filter((item) => item.id !== id));
    }, ttl);
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((list) => list.filter((item) => item.id !== id));
  }, []);

  const applyDeckAppearance = useCallback((settings: DeckSettings | null) => {
    const theme = settings?.theme ?? "dark";
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem("lutris-deck.theme", theme);
    } catch {
      /* espelho é conveniência; o app segue com o tema em memória */
    }
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) {
      meta.setAttribute("content", theme === "light" ? "#f4efe4" : "#07080b");
    }
    configureSounds({ enabled: settings?.sounds.enabled ?? false });
  }, []);

  const load = useCallback(async () => {
    setBoot("loading");
    setBootError("");
    setGamesLoading(true);
    try {
      const [env, homeData, settings] = await Promise.all([
        api.environment(),
        api.home(),
        api.deckSettings().catch(() => null),
      ]);
      setEnvironment(env);
      setHome(homeData);
      setLanguage(settings?.language ?? "pt-BR");
      setDeckSettings(settings);
      applyDeckAppearance(settings);
      if (env.gamepad.family) setFamily(normalizeFamily(env.gamepad.family));
      setBoot("ready");
      const last = await api.lastSession().catch(() => null);
      setLastSession(last);
      void api
        .games()
        .then(setGames)
        .catch(() => setGames([]))
        .finally(() => setGamesLoading(false));
    } catch (error) {
      setBootError(errorText(error));
      setBoot("error");
      setGamesLoading(false);
    }
  }, [applyDeckAppearance]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    applyDeckAppearance(deckSettings);
  }, [applyDeckAppearance, deckSettings]);

  const go = useCallback(
    (next: Route) => {
      if (stateRef.current.route === "settings" && settingsRef.current?.isDirty()) {
        pushToast({
          tone: "info",
          title: t("Salve ou descarte as alterações"),
          detail: t("Pressione B para sair e descartar o rascunho."),
        });
        return;
      }
      setPanelGame(null);
      setZone("nav");
      setSearchOpen(false);
      if (next !== "game") setGamePage(null);
      if (next !== "settings") setSettingsGame(null);
      setRoute(next);
    },
    [pushToast],
  );

  const handleOpenLibrary = useCallback(
    (intent: LibraryIntent) => {
      setLibraryIntent(intent);
      go("library");
    },
    [go],
  );

  const consumeLibraryIntent = useCallback(() => setLibraryIntent(null), []);

  const cancelUninstall = useCallback(() => {
    playSound("back");
    setPendingUninstall(false);
  }, []);

  const openSettings = useCallback(() => {
    setSettingsGame(null);
    setPanelGame(null);
    setSearchOpen(false);
    setZone("nav");
    setRoute("settings");
    void api.environment().then(setEnvironment).catch(() => {});
  }, []);

  const handleBackFromSettings = useCallback(() => {
    playSound("back");
    if (stateRef.current.settingsGame) {
      settingsReturnFocus.current = true;
      setSettingsGame(null);
      setRoute("game");
      window.setTimeout(() => {
        focusFirst(".game-page [data-game-configure]");
      }, 90);
      return;
    }
    setRoute("home");
  }, []);

  const closePanel = useCallback(() => {
    playSound("back");
    setPanelGame(null);
    window.setTimeout(() => {
      if (stateRef.current.route === "library") {
        gridRef.current?.focusCurrent();
      } else if (!focusFirst(".hero [data-focusable]")) {
        focusFirst(".state [data-focusable]") || focusFirst();
      }
    }, 40);
  }, []);

  const handleOpenLutris = useCallback(() => {
    api.openInLutris().catch((error) => {
      pushToast({
        tone: "danger",
        title: t("Não foi possível abrir o Lutris"),
        detail: errorText(error),
      });
    });
  }, [pushToast]);

  const handleOpenPath = useCallback(
    (path: string) => {
      api.openPath(path).catch((error) => {
        pushToast({
          tone: "danger",
          title: t("Não foi possível abrir o caminho"),
          detail: errorText(error),
        });
      });
    },
    [pushToast],
  );

  const closeSearch = useCallback(() => {
    playSound("back");
    setSearchOpen(false);
    window.setTimeout(() => {
      if (stateRef.current.route === "library") {
        gridRef.current?.focusCurrent();
      }
    }, 60);
  }, []);

  const handleOpenGame = useCallback((game: Game) => {
    const currentRoute = stateRef.current.route;
    setReturnRoute(
      currentRoute === "game"
        ? stateRef.current.returnRoute
        : currentRoute === "system"
          ? "library"
          : currentRoute,
    );
    setGamePage(game);
    setFocusedGame(game);
    setPanelGame(null);
    setGameStats(null);
    setRoute("game");
    api
      .sessionStats(game.id)
      .then(setGameStats)
      .catch(() => setGameStats(null));
  }, []);

  const handleBackFromGame = useCallback(() => {
    playSound("back");
    const target = stateRef.current.returnRoute;
    setGamePage(null);
    setRoute(target === "game" ? "library" : target);
  }, []);

  const handleChangeCover = useCallback(
    async (game: Game) => {
      try {
        const source = await api.pickImage();
        if (!source) return;
        const updated = await api.setCover(game.id, source);
        setGamePage(updated);
        setFocusedGame(updated);
        const [homeData, list] = await Promise.all([api.home(), api.games()]);
        setHome(homeData);
        setGames(list);
        pushToast({
          tone: "success",
          title: t("Capa atualizada"),
          detail: t("A capa anterior foi salva em backup."),
        });
      } catch (error) {
        pushToast({
          tone: "danger",
          title: t("Não foi possível trocar a capa"),
          detail: errorText(error),
        });
      }
    },
    [pushToast],
  );

  const handleIgdbCover = useCallback(
    async (game: Game) => {
      try {
        const updated = await api.fetchIgdbCover(game.id);
        setGamePage(updated);
        setFocusedGame(updated);
        const [homeData, list] = await Promise.all([api.home(), api.games()]);
        setHome(homeData);
        setGames(list);
        pushToast({
          tone: "success",
          title: t("Capa do IGDB aplicada"),
          detail: t("A capa anterior foi salva em backup."),
        });
      } catch (error) {
        pushToast({
          tone: "danger",
          title: t("Não foi possível buscar a capa no IGDB"),
          detail: errorText(error),
        });
      }
    },
    [pushToast],
  );

  const handleConfigure = useCallback(() => {
    const page = stateRef.current.gamePage;
    if (!page) return;
    setSettingsGame(page);
    setPanelGame(null);
    setSearchOpen(false);
    setZone("nav");
    setRoute("settings");
    void api.environment().then(setEnvironment).catch(() => {});
  }, []);

  const refreshLibrary = useCallback(async () => {
    try {
      const [homeData, list] = await Promise.all([api.home(), api.games()]);
      setHome(homeData);
      setGames(list);
    } catch (error) {
      pushToast({
        tone: "danger",
        title: t("Não foi possível atualizar a biblioteca"),
        detail: errorText(error),
      });
    }
  }, [pushToast]);

  const handleAddGame = useCallback(() => {
    setPanelGame(null);
    setSearchOpen(false);
    setZone("nav");
    setRoute("add");
  }, []);

  const handleBackFromAdd = useCallback(() => {
    playSound("back");
    setRoute("library");
    void refreshLibrary();
    window.setTimeout(() => {
      focusFirst(".library-toolbar [data-add-game]") || gridRef.current?.focusFirst();
    }, 90);
  }, [refreshLibrary]);

  const handleOpenRunners = useCallback(() => {
    setPanelGame(null);
    setSearchOpen(false);
    setZone("nav");
    setRoute("runners");
  }, []);

  const handleConfigureRunner = useCallback((slug: string) => {
    setPanelGame(null);
    setSearchOpen(false);
    setZone("nav");
    setSettingsGame(null);
    setRoute("settings");
    window.setTimeout(() => settingsRef.current?.openRunner(slug), 60);
  }, []);

  const handleBackFromRunners = useCallback(() => {
    playSound("back");
    setRoute("system");
    window.setTimeout(() => {
      if (!focusFirst(".system [data-open-runners]")) {
        focusFirst(".system [data-focusable]");
      }
    }, 90);
  }, []);

  const runUninstall = useCallback(() => {
    pushToast({
      tone: "info",
      title: t("Desinstalação pelo Lutris"),
      detail: t("O Deck não apaga arquivos de jogo. Abra o Lutris para desinstalar."),
    });
    handleOpenLutris();
  }, [handleOpenLutris, pushToast]);

  const confirmUninstall = useCallback(() => {
    setPendingUninstall(false);
    runUninstall();
  }, [runUninstall]);

  const handleUninstall = useCallback(() => {
    if (deckSettings?.behavior.confirmDestructive === false) {
      runUninstall();
      return;
    }
    setPendingUninstall(true);
  }, [deckSettings, runUninstall]);

  const handlePlay = useCallback(
    async (game: Game) => {
      if (!game.installed) {
        setPanelGame(game);
        pushToast({
          tone: "info",
          title: t("{name} não está instalado", { name: game.name }),
          detail: t("Abra o Lutris para instalar. O Deck não simula instalação."),
        });
        return;
      }

      let liveEnvironment: EnvironmentInfo | null = null;
      try {
        liveEnvironment = await api.environment();
        setEnvironment(liveEnvironment);
      } catch {
        /* o backend ainda faz a checagem final */
      }

      if (liveEnvironment?.lutrisRunning) {
        pushToast({
          tone: "info",
          title: t("O Lutris está aberto"),
          detail: t("Feche o Lutris para o Deck lançar e voltar sozinho. Ou abra o jogo por lá."),
          action: { label: t("Abrir no Lutris"), onClick: handleOpenLutris },
        });
        return;
      }

      setPanelGame(null);
      setLaunching(game);
      try {
        await api.launch(game.id);
        if (isDemo) {
          window.setTimeout(() => {
            setLaunching(null);
            pushToast({
              tone: "success",
              title: t("{name} encerrado", { name: game.name }),
              detail: t("Sessão de demonstração · 1 min 42 s"),
            });
          }, 2_400);
        }
      } catch (error) {
        setLaunching(null);
        const code = (error as { code?: string })?.code;
        if (code === "lutris_running") {
          pushToast({
            tone: "info",
            title: t("O Lutris está aberto"),
            detail: t("Feche o Lutris para o Deck lançar e voltar sozinho. Ou abra o jogo por lá."),
            action: { label: t("Abrir no Lutris"), onClick: handleOpenLutris },
          });
        } else {
          pushToast({
            tone: "danger",
            title: t("Não foi possível abrir o jogo"),
            detail: errorText(error),
            action: { label: t("Abrir Lutris"), onClick: handleOpenLutris },
          });
        }
      }
    },
    [handleOpenLutris, pushToast],
  );

  const refreshQuiet = useCallback(async () => {
    try {
      const [env, homeData, gameList] = await Promise.all([
        api.environment(),
        api.home(),
        api.games(),
      ]);
      setEnvironment(env);
      setHome(homeData);
      setGames(gameList);
      const page = stateRef.current.gamePage;
      if (page) {
        api
          .game(page.id)
          .then((game) => {
            setGamePage(game);
            setFocusedGame(game);
          })
          .catch(() => {});
      }
    } catch {
      /* silencioso: o jogador já viu o resultado da sessão */
    }
  }, []);

  useEffect(() => {
    if (boot !== "ready") return;
    const onFocus = () => {
      void refreshQuiet();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [boot, refreshQuiet]);

  const handleRefresh = useCallback(async () => {
    try {
      const [env, homeData, gameList] = await Promise.all([
        api.reloadEnvironment(),
        api.home(),
        api.games(),
      ]);
      setEnvironment(env);
      setHome(homeData);
      setGames(gameList);
      pushToast({
        tone: "success",
        title: t("Dados recarregados"),
        detail: `${gameList.length} jogos no banco do Lutris.`,
      });
    } catch (error) {
      pushToast({
        tone: "danger",
        title: t("Falha ao recarregar"),
        detail: errorText(error),
      });
    }
  }, [pushToast]);

  const handleCheckVersion = useCallback(async () => {
    try {
      const value = await api.version();
      setVersion(value);
      if (!value) {
        pushToast({
          tone: "info",
          title: t("Versão não encontrada"),
          detail: t("O binário do Lutris não respondeu a --version."),
        });
      }
    } catch (error) {
      pushToast({
        tone: "danger",
        title: t("Falha ao verificar a versão"),
        detail: errorText(error),
      });
    }
  }, [pushToast]);

  const handleRunning = useCallback(
    (event: GameRunningEvent) => {
      setLaunching(null);
      setRunningGame({ gameId: event.gameId, name: event.name, pid: event.pid });
      window.setTimeout(refreshQuiet, 1_200);
    },
    [refreshQuiet],
  );

  const handleExited = useCallback(
    (event: GameExitedEvent) => {
      setLaunching(null);
      setRunningGame(null);
      setLastSession({
        gameId: event.gameId,
        gameName: event.name,
        startedAt: Math.floor((Date.now() - event.durationMs) / 1000),
        endedAt: Math.floor(Date.now() / 1000),
        durationMs: event.durationMs,
        exitCode: event.exitCode,
        logPath: event.logPath,
      });
      const tone = event.stopped ? "success" : event.crashed ? "danger" : "success";
      const title = event.stopped
        ? t("{name} encerrado", { name: event.name })
        : event.crashed
          ? t("{name} terminou com erro", { name: event.name })
          : t("{name} encerrado", { name: event.name });
      pushToast({
        tone,
        title,
        detail: `${formatDuration(event.durationMs)}${
          event.exitCode == null ? "" : t("· código {code}", { code: event.exitCode })
        }`,
        action: event.logPath
          ? { label: t("Abrir log"), onClick: () => handleOpenPath(event.logPath) }
          : undefined,
      });
      if (stateRef.current.gamePage?.id === event.gameId) {
        api
          .game(event.gameId)
          .then((game) => {
            setGamePage(game);
            setFocusedGame(game);
          })
          .catch(() => {});
        api
          .sessionStats(event.gameId)
          .then(setGameStats)
          .catch(() => {});
      }
      window.setTimeout(refreshQuiet, 800);
    },
    [handleOpenPath, pushToast, refreshQuiet],
  );

  useGameEvents(handleRunning, handleExited);

  const handleGamepad = useCallback(
    (message: GamepadMessage) => {
      const current = stateRef.current;

      if (message.kind === "connected") {
        setFamily(normalizeFamily(message.family));
        return;
      }
      if (message.kind === "disconnected" || message.kind === "unavailable") {
        setFamily("keyboard");
        return;
      }

      if (message.kind === "button" && message.physical) {
        setPhysicalPress({ button: message.physical, seq: ++physicalSeq.current });
      }

      if (message.kind === "return") {
        api
          .runningGame()
          .then((info) => {
            if (info) setRunningGame(info);
            window.setTimeout(() => {
              focusFirst(".running-banner [data-focusable]");
            }, 140);
          })
          .catch(() => {
            window.setTimeout(() => {
              focusFirst(".running-banner [data-focusable]");
            }, 140);
          });
        return;
      }

      if (current.searchOpen) {
        if (message.kind === "nav" && message.direction) {
          const active = document.activeElement as HTMLElement | null;
          if (!active?.closest(".search-panel")) {
            focusFirst("[data-search-first]");
            return;
          }
          moveFocus(message.direction);
          return;
        }
        if (message.kind === "button") {
          if (message.button === "confirm") {
            const active = document.activeElement as HTMLElement | null;
            if (!active?.closest(".search-panel")) {
              focusFirst("[data-search-first]");
              return;
            }
            activateActive();
            return;
          }
          if (message.button === "back" || message.button === "menu") {
            closeSearch();
            return;
          }
          if (message.button === "context") {
            document
              .querySelector<HTMLElement>('[data-search-action="backspace"]')
              ?.click();
            return;
          }
          if (message.button === "secondary") {
            document
              .querySelector<HTMLElement>('[data-search-action="space"]')
              ?.click();
            return;
          }
        }
        return;
      }

      if (current.launching) return;

      if (current.pendingUninstall) {
        if (message.kind === "nav" && message.direction) {
          moveFocus(message.direction);
          return;
        }
        if (message.kind === "button" && message.button === "back") {
          cancelUninstall();
          return;
        }
        if (message.kind === "button" && message.button === "confirm") {
          activateActive();
          return;
        }
        return;
      }

      if (current.route === "library") {
        const dialog = document.querySelector<HTMLElement>(
          '[role="dialog"]:not([hidden])',
        );
        if (dialog) {
          if (message.kind === "nav" && message.direction) {
            moveFocus(message.direction, dialog);
            return;
          }
          if (message.kind === "button" && message.button === "back") {
            dialog.querySelector<HTMLElement>("[data-modal-close]")?.click();
            return;
          }
          if (message.kind === "button" && message.button === "confirm") {
            activateActive();
            return;
          }
          return;
        }
      }

      if (current.route === "add") {
        const dialogs = document.querySelectorAll<HTMLElement>(
          '[role="dialog"]:not([hidden])',
        );
        const dialog = dialogs.length > 0 ? dialogs[dialogs.length - 1] : null;
        if (dialog) {
          if (message.kind === "nav" && message.direction) {
            moveFocus(message.direction, dialog);
            return;
          }
          if (message.kind === "button" && message.button === "back") {
            dialog.querySelector<HTMLElement>("[data-modal-close]")?.click();
            return;
          }
          if (message.kind === "button" && message.button === "confirm") {
            activateActive();
            return;
          }
          return;
        }
        if (message.kind === "nav" && message.direction) {
          moveFocus(message.direction);
          return;
        }
        if (message.kind === "button" && message.button === "back") {
          handleBackFromAdd();
          return;
        }
        if (message.kind === "button" && message.button === "confirm") {
          activateActive();
        }
        return;
      }

      if (current.route === "runners") {
        const dialog = document.querySelector<HTMLElement>(
          '[role="dialog"]:not([hidden])',
        );
        if (dialog) {
          if (message.kind === "nav" && message.direction) {
            moveFocus(message.direction, dialog);
            return;
          }
          if (message.kind === "button" && message.button === "back") {
            dialog.querySelector<HTMLElement>("[data-modal-close]")?.click();
            return;
          }
          if (message.kind === "button" && message.button === "confirm") {
            activateActive();
            return;
          }
          return;
        }
        if (message.kind === "nav" && message.direction) {
          moveFocus(message.direction);
          return;
        }
        if (message.kind !== "button") return;
        if (message.button === "back") {
          const cancel = document.querySelector<HTMLElement>(
            "[data-runner-cancel]:not([disabled])",
          );
          if (cancel) {
            cancel.click();
            return;
          }
          handleBackFromRunners();
          return;
        }
        if (message.button === "confirm") {
          activateActive();
        }
        return;
      }

      if (current.route === "settings") {
        const capture = document.querySelector<HTMLElement>(
          "[data-capture-modal]",
        );
        if (capture) {
          if (message.kind === "nav" && message.direction) {
            moveFocus(message.direction, capture);
            return;
          }
          if (message.kind === "button") {
            return;
          }
        }

        const dialogs = document.querySelectorAll<HTMLElement>(
          '[role="dialog"]:not([hidden])',
        );
        const dialog = dialogs[dialogs.length - 1];
        if (dialog) {
          if (message.kind === "nav" && message.direction) {
            moveFocus(message.direction, dialog);
            return;
          }
          if (message.kind === "button" && message.button === "back") {
            dialog.querySelector<HTMLElement>("[data-modal-close]")?.click();
            return;
          }
          if (message.kind === "button" && message.button === "confirm") {
            activateActive();
            return;
          }
          if (message.kind === "button") return;
        }

        if (message.kind === "nav" && message.direction) {
          moveFocus(message.direction);
          return;
        }
        if (message.kind !== "button") return;
        switch (message.button) {
          case "confirm":
            activateActive();
            return;
          case "back":
            settingsRef.current?.requestClose();
            return;
          case "context":
            settingsRef.current?.removeFocused();
            return;
          case "secondary":
            settingsRef.current?.openHistory();
            return;
          case "lb":
            settingsRef.current?.switchTab(-1);
            return;
          case "rb":
            settingsRef.current?.switchTab(1);
            return;
          case "lt":
            scrollPage("up");
            return;
          case "rt":
            scrollPage("down");
            return;
          default:
            return;
        }
      }

      if (message.kind === "nav" && message.direction) {
        if (current.panelGame) {
          moveFocus(message.direction);
          return;
        }
        if (current.route === "library" && current.zone === "grid") {
          if (gridRef.current?.move(message.direction)) return;
          const active = document.activeElement as HTMLElement | null;
          const inShelf = Boolean(active?.closest(".library-shelf"));
          // Nas bordas da prateleira, esquerda/direita não devem jogar o foco
          // para a toolbar; subir/descer continua saindo para a tela.
          if (!inShelf || message.direction === "up" || message.direction === "down") {
            moveFocus(message.direction);
          }
          return;
        }
        moveFocus(message.direction);
        return;
      }

      if (message.kind !== "button") return;

      switch (message.button) {
        case "confirm":
          if (current.panelGame) {
            activateActive();
            return;
          }
          if (current.route === "library" && current.zone === "grid") {
            gridRef.current?.confirm();
            return;
          }
          activateActive();
          return;
        case "back":
          if (current.panelGame) {
            closePanel();
            return;
          }
          if (current.route === "game") {
            handleBackFromGame();
            return;
          }
          if (current.route !== "home") {
            go("home");
          }
          return;
        case "context": {
          if (current.panelGame) {
            closePanel();
            return;
          }
          if (current.route === "library" && current.zone === "grid") {
            gridRef.current?.context();
            return;
          }
          const active = document.activeElement as HTMLElement | null;
          if (active?.closest(".hero, .game-card") && current.focusedGame) {
            setPanelGame(current.focusedGame);
          }
          return;
        }
        case "secondary":
          if (current.route === "library" && !current.panelGame) {
            setSearchOpen(true);
          }
          return;
        case "menu":
          go("system");
          return;
        case "lb": {
          const index = routeOrder.indexOf(stateRef.current.route);
          go(routeOrder[(index - 1 + routeOrder.length) % routeOrder.length]);
          return;
        }
        case "rb": {
          const index = routeOrder.indexOf(stateRef.current.route);
          go(routeOrder[(index + 1) % routeOrder.length]);
          return;
        }
        case "lt":
          if (current.zone === "grid") gridRef.current?.page("up");
          else scrollPage("up");
          return;
        case "rt":
          if (current.zone === "grid") gridRef.current?.page("down");
          else scrollPage("down");
          return;
        default:
          return;
      }
    },
    [closePanel, closeSearch, go, handleAddGame, handleBackFromAdd, handleBackFromGame, handleBackFromRunners, cancelUninstall],
  );

  const handleStop = useCallback(() => {
    api.stop().catch((error) => {
      pushToast({
        tone: "danger",
        title: t("Não foi possível encerrar o jogo"),
        detail: errorText(error),
      });
    });
  }, [pushToast]);

  const handleKey = useCallback(
    (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (stateRef.current.searchOpen) return;
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }

      const navMap: Record<string, Dir> = {
        ArrowLeft: "left",
        ArrowRight: "right",
        ArrowUp: "up",
        ArrowDown: "down",
      };
      if (navMap[event.key]) {
        event.preventDefault();
        handleGamepad({ kind: "nav", direction: navMap[event.key] });
        return;
      }
      if (event.key === "Enter") {
        event.preventDefault();
        handleGamepad({ kind: "button", button: "confirm" });
        return;
      }
      if (event.key === "Escape" || event.key === "Backspace") {
        event.preventDefault();
        handleGamepad({ kind: "button", button: "back" });
        return;
      }
      if (event.key === "Tab") return;
      if (event.key === "/" && stateRef.current.route === "library") {
        event.preventDefault();
        setSearchOpen(true);
        return;
      }
      if (event.key.toLowerCase() === "x") {
        handleGamepad({ kind: "button", button: "context" });
        return;
      }
      if (event.key.toLowerCase() === "y") {
        handleGamepad({ kind: "button", button: "secondary" });
        return;
      }
      if (event.key === "F10") {
        event.preventDefault();
        handleGamepad({ kind: "button", button: "menu" });
        return;
      }
      if (event.key.toLowerCase() === "q") {
        handleGamepad({ kind: "button", button: "lb" });
        return;
      }
      if (event.key.toLowerCase() === "e") {
        handleGamepad({ kind: "button", button: "rb" });
        return;
      }
      if (event.key === "PageDown") {
        handleGamepad({ kind: "button", button: "rt" });
        return;
      }
      if (event.key === "PageUp") {
        handleGamepad({ kind: "button", button: "lt" });
      }
    },
    [handleGamepad],
  );

  useGamepad(handleGamepad);
  useKeyboard(handleKey);

  useEffect(() => {
    const onFocusIn = (event: FocusEvent) => {
      const target = event.target as HTMLElement | null;
      if (!target) return;
      if (target.closest(".cover-grid, .library-shelf")) setZone("grid");
      else if (
        target.closest(
          ".quick-panel, .search-panel, .game-page, .topbar, .hero, .row, .library-toolbar, .library-stage, .library-filters, .library__head, .system, .settings, .addgames, .runners, .state, .error-screen",
        )
      ) {
        setZone("nav");
      }
    };
    document.addEventListener("focusin", onFocusIn);
    return () => document.removeEventListener("focusin", onFocusIn);
  }, []);

  useEffect(() => {
    if (route !== "game") settingsReturnFocus.current = false;
    if (boot !== "ready") return;
    const timer = window.setTimeout(() => {
      if (route === "game") {
        if (settingsReturnFocus.current) {
          settingsReturnFocus.current = false;
          if (!focusFirst(".game-page [data-game-configure]")) {
            focusFirst(".game-page [data-focusable]");
          }
        } else if (!focusFirst(".game-page__play")) {
          focusFirst(".game-page [data-focusable]");
        }
      } else if (route === "library") {
        setZone("grid");
        gridRef.current?.focusFirst();
      } else if (route === "home") {
        if (!focusFirst(".hero [data-focusable]")) {
          focusFirst(".state [data-focusable]") || focusFirst();
        }
      } else if (route === "settings") {
        if (!focusFirst(".settings-tab[aria-selected='true']")) {
          focusFirst(".settings [data-focusable]") || focusFirst();
        }
      } else if (route === "add") {
        if (!focusFirst(".addgames [data-focusable]")) {
          focusFirst();
        }
      } else if (route === "runners") {
        if (!focusFirst(".runners [data-focusable]")) {
          focusFirst();
        }
      } else if (!focusFirst(".system [data-focusable]")) {
        focusFirst();
      }
    }, 90);
    return () => window.clearTimeout(timer);
  }, [route, boot]);

  useEffect(() => {
    if (!panelGame) return;
    const timer = window.setTimeout(() => {
      focusFirst(".quick-panel [data-focusable]");
    }, 50);
    return () => window.clearTimeout(timer);
  }, [panelGame]);

  const heroGame = home?.continuePlaying[0] ?? home?.installed[0] ?? games[0] ?? null;
  const background = focusedGame ?? heroGame;
  const backgroundPath = background?.bannerPath ?? background?.coverPath ?? null;
  const backgroundVersion =
    background?.bannerVersion ?? background?.coverVersion ?? 0;

  if (boot === "loading") {
    return <Splash />;
  }

  if (boot === "error") {
    return (
      <ErrorScreen
        title={t("Não foi possível ler o Lutris")}
        message={t("O Deck precisa do banco do Lutris para montar a biblioteca.")}
        details={bootError}
        onRetry={load}
        onOpenLutris={handleOpenLutris}
        onSystem={() => {
          setBoot("ready");
          setRoute("system");
        }}
      />
    );
  }

  return (
    <div
      className={`app ${deckSettings?.behavior.reduceMotion ? "app--reduce-motion" : ""}`}
      data-family={family}
    >
      <a
        className="skip-link"
        href="#main"
        tabIndex={searchOpen || panelGame ? -1 : undefined}
      >
        {t("Pular para o conteúdo")}
      </a>
      {route !== "library" && (
        <Backdrop path={backgroundPath} version={backgroundVersion} />
      )}
      <TopBar
        route={route === "game" ? returnRoute : route === "runners" ? "system" : route}
        onRoute={(next) => {
          if (next === "settings") {
            if (stateRef.current.route === "settings") return;
            openSettings();
            return;
          }
          go(next);
        }}
        environment={environment}
        family={family}
        demo={isDemo}
        inert={searchOpen || Boolean(panelGame)}
      />

      <main
        className="app__main"
        id="main"
        inert={searchOpen || Boolean(panelGame) ? true : undefined}
      >
        {route === "home" &&
          (home ? (
            <Home
              data={home}
              family={family}
              onPlay={handlePlay}
              onDetails={(game) => setPanelGame(game)}
              onFocusGame={setFocusedGame}
              onOpenLutris={handleOpenLutris}
              onOpenGame={handleOpenGame}
              onOpenLibrary={handleOpenLibrary}
            />
          ) : (
            <div className="screen">
              <Splash message={t("Sem dados da biblioteca")} />
            </div>
          ))}

        {route === "library" && (
          <Library
            games={games}
            shelfRef={gridRef}
            query={searchQuery}
            onOpenSearch={() => setSearchOpen(true)}
            onClearSearch={() => setSearchQuery("")}
            onOpenGame={handleOpenGame}
            onPlay={handlePlay}
            onSelect={(game) => setLibrarySelection(game.id)}
            selectedId={librarySelection}
            onFocusGame={setFocusedGame}
            onOpenLutris={handleOpenLutris}
            onResultCount={setSearchResultCount}
            onAddGame={handleAddGame}
            onRefreshLibrary={refreshLibrary}
            onToast={pushToast}
            loading={gamesLoading}
            intent={libraryIntent ?? undefined}
            onIntentConsumed={consumeLibraryIntent}
          />
        )}

        {route === "game" && gamePage && (
          <GamePage
            game={gamePage}
            stats={gameStats}
            onBack={handleBackFromGame}
            onPlay={handlePlay}
            onChangeCover={handleChangeCover}
            onFetchIgdb={handleIgdbCover}
            onOpenLutris={handleOpenLutris}
            onOpenPath={handleOpenPath}
            onConfigure={handleConfigure}
            onUninstall={handleUninstall}
          />
        )}

        {route === "add" && (
          <AddGamesScreen
            onBack={handleBackFromAdd}
            onToast={pushToast}
            onLibraryChanged={() => void refreshLibrary()}
          />
        )}

        {route === "settings" && (
          <SettingsScreen
            ref={settingsRef}
            game={settingsGame}
            onBack={handleBackFromSettings}
            onOpenLutris={handleOpenLutris}
            onToast={pushToast}
            onDeckSettingsChange={setDeckSettings}
            onPlaytimeSynced={() => void refreshQuiet()}
            physicalPress={physicalPress}
            lutrisRunning={environment?.lutrisRunning ?? false}
            gameRunning={Boolean(runningGame)}
          />
        )}

        {route === "runners" && (
          <RunnersScreen
            onBack={handleBackFromRunners}
            onToast={pushToast}
            onConfigureRunner={handleConfigureRunner}
            lutrisRunning={environment?.lutrisRunning ?? false}
            gameRunning={Boolean(runningGame)}
          />
        )}

        {route === "system" && (
          <System
            environment={environment}
            version={version}
            lastSession={lastSession}
            family={family}
            onRefresh={handleRefresh}
            onCheckVersion={handleCheckVersion}
            onOpenLutris={handleOpenLutris}
            onOpenPath={handleOpenPath}
            onOpenRunners={handleOpenRunners}
          />
        )}
      </main>

      {runningGame && !launching && (
        <RunningBanner
          game={runningGame}
          onReturn={() => {
            api.hideDeck().catch((error) => {
              pushToast({
                tone: "danger",
                title: t("Não foi possível voltar ao jogo"),
                detail: errorText(error),
              });
            });
          }}
          onStop={handleStop}
          inert={Boolean(panelGame) || searchOpen}
        />
      )}

      {!searchOpen && (
        <HintBar
          family={family}
          route={route}
          zone={zone}
          panelOpen={Boolean(panelGame)}
          launching={Boolean(launching)}
          controller={deckSettings?.controller ?? null}
          libraryInstalled={focusedGame?.installed ?? true}
        />
      )}

      {panelGame && (
        <QuickPanel
          game={panelGame}
          onClose={closePanel}
          onPlay={handlePlay}
          onOpenLutris={handleOpenLutris}
          onOpenPath={handleOpenPath}
        />
      )}

      {launching && <LaunchOverlay game={launching} />}

      <ToastStack toasts={toasts} onDismiss={dismissToast} />

      {searchOpen && (
        <SearchOverlay
          query={searchQuery}
          resultCount={searchResultCount}
          onChange={setSearchQuery}
          onClose={closeSearch}
        />
      )}

      {pendingUninstall && (
        <ConfirmModal
          title={t("Desinstalar pelo Lutris?")}
          message={t("O Deck não apaga arquivos. O Lutris será aberto para você decidir.")}
          confirmLabel={t("Abrir Lutris")}
          tone="danger"
          onConfirm={confirmUninstall}
          onCancel={cancelUninstall}
        />
      )}
    </div>
  );
}
