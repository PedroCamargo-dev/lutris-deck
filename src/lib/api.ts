import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  demoApplyChanges,
  demoConfigHistory,
  demoConfigView,
  demoDeckSettings,
  demoRawView,
  demoSaveRaw,
  demoSchema,
  demoUndoConfig,
  demoEnvironment,
  demoGames,
  demoHome,
} from "./demo";
import type {
  ConfigApplyResult,
  ConfigChange,
  ConfigScope,
  ConfigView,
  DeckSettings,
  EnvironmentInfo,
  Game,
  HomeData,
  IgdbStatus,
  JournalEntry,
  LaunchResponse,
  LutrisSearchResult,
  NewGameInput,
  RawConfig,
  RomImportResult,
  RunningInfo,
  SchemaResponse,
  SessionRecord,
  SessionStats,
  WindowsInstallerInput,
} from "./types";

export const isDemo = !isTauri();

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const DEMO_SETTINGS_KEY = "lutris-deck-demo-settings";
let demoDeckMemo: DeckSettings | null = null;

function isDeckSettings(value: unknown): value is DeckSettings {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<DeckSettings>;
  return (
    typeof candidate.version === "number" &&
    !!candidate.controller &&
    typeof candidate.controller === "object" &&
    !!candidate.behavior &&
    typeof candidate.behavior === "object"
  );
}

function demoStoredSettings(): DeckSettings {
  try {
    const stored = localStorage.getItem(DEMO_SETTINGS_KEY);
    if (stored) {
      const parsed: unknown = JSON.parse(stored);
      if (isDeckSettings(parsed)) return structuredClone(parsed);
    }
  } catch {
    // localStorage indisponível ou JSON corrompido: cai nos defaults.
  }
  return structuredClone(demoDeckMemo ?? demoDeckSettings);
}

function storeDemoSettings(settings: DeckSettings): DeckSettings {
  const copy = structuredClone(settings);
  demoDeckMemo = copy;
  try {
    localStorage.setItem(DEMO_SETTINGS_KEY, JSON.stringify(copy));
  } catch {
    // Sem localStorage a demonstração continua com o objeto em memória.
  }
  return structuredClone(copy);
}

export const api = {
  async environment(): Promise<EnvironmentInfo> {
    if (isDemo) {
      await wait(120);
      return demoEnvironment;
    }
    return invoke<EnvironmentInfo>("get_environment");
  },

  async reloadEnvironment(): Promise<EnvironmentInfo> {
    if (isDemo) {
      await wait(200);
      return demoEnvironment;
    }
    return invoke<EnvironmentInfo>("reload_environment");
  },

  async games(): Promise<Game[]> {
    if (isDemo) {
      await wait(80);
      return demoGames;
    }
    return invoke<Game[]>("list_games");
  },

  async home(): Promise<HomeData> {
    if (isDemo) {
      await wait(80);
      return demoHome;
    }
    return invoke<HomeData>("get_home");
  },

  async game(id: number): Promise<Game> {
    if (isDemo) {
      await wait(40);
      const found = demoGames.find((item) => item.id === id);
      if (!found) throw new Error("Jogo não encontrado");
      return found;
    }
    return invoke<Game>("get_game", { id });
  },

  async launch(id: number): Promise<LaunchResponse> {
    if (isDemo) {
      await wait(500);
      return { gameId: id, pid: 0, logPath: "", scriptPath: "" };
    }
    return invoke<LaunchResponse>("launch_game", { id });
  },

  async stop(): Promise<void> {
    if (isDemo) return;
    return invoke<void>("stop_game");
  },

  async runningGame(): Promise<RunningInfo | null> {
    if (isDemo) return null;
    return invoke<RunningInfo | null>("get_running_game");
  },

  async hideDeck(): Promise<void> {
    if (isDemo) return;
    return invoke<void>("hide_deck");
  },

  async openInLutris(): Promise<void> {
    if (isDemo) return;
    return invoke<void>("open_in_lutris");
  },

  async openInstaller(slug: string): Promise<void> {
    if (isDemo) return;
    return invoke<void>("open_installer", { slug });
  },

  async openLutrisLog(): Promise<void> {
    if (isDemo) return;
    return invoke<void>("open_lutris_log");
  },

  async searchLutrisGames(query: string): Promise<LutrisSearchResult[]> {
    if (isDemo) {
      await wait(120);
      const term = query.trim().toLowerCase();
      if (!term) return [];
      return [
        { name: "God of War", slug: "god-of-war", year: 2018, platforms: ["PC"], coverUrl: null },
        { name: "Hades", slug: "hades", year: 2020, platforms: ["PC"], coverUrl: null },
        { name: "Celeste", slug: "celeste", year: 2018, platforms: ["PC"], coverUrl: null },
      ].filter((item) => item.name.toLowerCase().includes(term));
    }
    return invoke<LutrisSearchResult[]>("search_lutris_games", { query });
  },

  async installScript(path: string): Promise<void> {
    if (isDemo) {
      await wait(300);
      return;
    }
    return invoke<void>("install_script", { path });
  },

  async installWindowsExe(input: WindowsInstallerInput): Promise<string> {
    if (isDemo) {
      await wait(300);
      return "/tmp/lutris-deck-demo-windows.yml";
    }
    return invoke<string>("install_windows_exe", { input });
  },

  async addLocalGame(input: NewGameInput): Promise<Game> {
    if (isDemo) {
      await wait(350);
      const id = Math.max(0, ...demoGames.map((game) => game.id)) + 1;
      const slug = input.name
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/(^-|-$)/g, "");
      const created: Game = {
        id,
        name: input.name,
        slug,
        runner: input.runner,
        platform: input.runner === "wine" ? "Windows" : "Linux",
        year: input.year ?? null,
        directory: input.directory,
        playtimeSeconds: 0,
        lastPlayed: null,
        installed: true,
        installedAt: Math.floor(Date.now() / 1000),
        service: null,
        favorite: false,
        coverPath: null,
        bannerPath: null,
        configPath: null,
        coverVersion: 0,
        bannerVersion: 0,
      };
      demoGames.push(created);
      return created;
    }
    return invoke<Game>("add_local_game", { input });
  },

  async importRoms(directory: string): Promise<RomImportResult[]> {
    if (isDemo) {
      await wait(500);
      return [
        {
          file: `${directory}/demo-rom.bin`,
          name: "Demo ROM",
          platform: "SNES",
          id: 1,
          error: null,
        },
      ];
    }
    return invoke<RomImportResult[]>("import_roms", { directory });
  },

  async openPath(path: string): Promise<void> {
    if (isDemo) return;
    return invoke<void>("open_path", { path });
  },

  async version(): Promise<string | null> {
    if (isDemo) {
      await wait(150);
      return "0.5.22";
    }
    return invoke<string | null>("get_lutris_version");
  },

  async lastSession(): Promise<SessionRecord | null> {
    if (isDemo) return null;
    return invoke<SessionRecord | null>("get_last_session");
  },

  async sessionStats(gameId: number): Promise<SessionStats> {
    if (isDemo) {
      return { totalMs: 0, count: 0, last: null };
    }
    return invoke<SessionStats>("get_session_stats", { gameId });
  },

  async configSchema(force = false): Promise<SchemaResponse> {
    if (isDemo) {
      await wait(120);
      return structuredClone(demoSchema);
    }
    return invoke<SchemaResponse>("get_config_schema", { force });
  },

  async config(scope: ConfigScope): Promise<ConfigView> {
    if (isDemo) {
      await wait(60);
      return demoConfigView(scope);
    }
    return invoke<ConfigView>("get_config", { scope });
  },

  async applyConfigChanges(
    scope: ConfigScope,
    changes: ConfigChange[],
    expectedHash: string,
  ): Promise<ConfigApplyResult> {
    if (isDemo) {
      await wait(160);
      return demoApplyChanges(scope, changes, expectedHash);
    }
    return invoke<ConfigApplyResult>("apply_config_changes", {
      scope,
      changes,
      expectedHash,
    });
  },

  async rawConfig(scope: ConfigScope): Promise<RawConfig> {
    if (isDemo) {
      await wait(40);
      return demoRawView(scope);
    }
    return invoke<RawConfig>("get_raw_config", { scope });
  },

  async saveRawConfig(
    scope: ConfigScope,
    text: string,
    expectedHash: string,
  ): Promise<ConfigApplyResult> {
    if (isDemo) {
      await wait(160);
      return demoSaveRaw(scope, text, expectedHash);
    }
    return invoke<ConfigApplyResult>("save_raw_config", {
      scope,
      text,
      expectedHash,
    });
  },

  async configHistory(scope: ConfigScope): Promise<JournalEntry[]> {
    if (isDemo) {
      await wait(40);
      return demoConfigHistory(scope);
    }
    return invoke<JournalEntry[]>("get_config_history", { scope });
  },

  async undoConfig(scope: ConfigScope): Promise<ConfigApplyResult> {
    if (isDemo) {
      await wait(160);
      return demoUndoConfig(scope);
    }
    return invoke<ConfigApplyResult>("undo_last_config", { scope });
  },

  async deckSettings(): Promise<DeckSettings> {
    if (isDemo) {
      await wait(40);
      return demoStoredSettings();
    }
    return invoke<DeckSettings>("get_deck_settings");
  },

  async saveDeckSettings(settings: DeckSettings): Promise<DeckSettings> {
    if (isDemo) {
      await wait(80);
      return storeDemoSettings(settings);
    }
    return invoke<DeckSettings>("save_deck_settings", { settings });
  },

  async pickImage(): Promise<string | null> {
    if (isDemo) return null;
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "Imagens", extensions: ["jpg", "jpeg", "png", "webp"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickPath(directory: boolean): Promise<string | null> {
    if (isDemo) return null;
    const selected = await open({ multiple: false, directory });
    return typeof selected === "string" ? selected : null;
  },

  async setCover(id: number, sourcePath: string): Promise<Game> {
    if (isDemo) {
      const game = demoGames.find((item) => item.id === id);
      if (!game) throw new Error("Jogo não encontrado");
      return game;
    }
    return invoke<Game>("set_cover", { id, sourcePath });
  },

  async readImage(path: string): Promise<string> {
    if (isDemo) throw new Error("Modo demonstração: imagem local só no app nativo.");
    return invoke<string>("read_image", { path });
  },

  async igdbStatus(): Promise<IgdbStatus> {
    if (isDemo) return { configured: false, source: null };
    return invoke<IgdbStatus>("igdb_status");
  },

  async saveIgdbCredentials(
    clientId: string,
    clientSecret: string,
  ): Promise<IgdbStatus> {
    if (isDemo) {
      throw new Error(
        "Modo demonstração: use a janela nativa “Lutris Deck” para configurar o IGDB.",
      );
    }
    return invoke<IgdbStatus>("save_igdb_credentials", {
      clientId,
      clientSecret,
    });
  },

  async fetchIgdbCover(id: number): Promise<Game> {
    if (isDemo) {
      throw new Error(
        "Modo demonstração: o IGDB só funciona na janela nativa “Lutris Deck”.",
      );
    }
    return invoke<Game>("fetch_igdb_cover", { id });
  },
};

/** Converte um caminho local do Lutris em URL segura para o webview. */
export function art(
  path: string | null | undefined,
  version = 0,
): string | null {
  if (!path || isDemo) return null;
  return `${convertFileSrc(path)}?v=${version}`;
}
