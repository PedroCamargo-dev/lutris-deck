import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  DEFAULT_DECK_SETTINGS,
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
  GameUsage,
  GenreProgress,
  IgdbDetails,
  HomeData,
  IgdbStatus,
  JournalEntry,
  LaunchResponse,
  LutrisSearchResult,
  NewGameInput,
  Pcsx2Change,
  Pcsx2Section,
  Pcsx2Settings,
  PlaytimePreview,
  PlaytimeSyncResult,
  Preflight,
  RawConfig,
  RomImportResult,
  RomInspection,
  RomManualInput,
  RomPlatform,
  RunnerDone,
  RunnerList,
  RunnerProgress,
  RunningInfo,
  SchemaResponse,
  SessionRecord,
  SessionStats,
  WineVersionInfo,
  WindowsInstallerInput,
} from "./types";

export const isDemo = !isTauri();

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const DEMO_SETTINGS_KEY = "lutris-deck-demo-settings";
let demoDeckMemo: DeckSettings | null = null;

function normalizeDeckSettings(value: unknown): DeckSettings | null {
  if (!value || typeof value !== "object") return null;
  const candidate = value as {
    version?: unknown;
    controller?: unknown;
    behavior?: unknown;
    theme?: unknown;
    sounds?: { enabled?: unknown };
    language?: unknown;
  };
  if (candidate.version !== 1 && candidate.version !== 2 && candidate.version !== 3) {
    return null;
  }
  if (!candidate.controller || typeof candidate.controller !== "object") return null;
  if (!candidate.behavior || typeof candidate.behavior !== "object") return null;

  const base = structuredClone(DEFAULT_DECK_SETTINGS);
  return {
    ...base,
    controller: candidate.controller as DeckSettings["controller"],
    behavior: candidate.behavior as DeckSettings["behavior"],
    theme: candidate.theme === "light" ? "light" : base.theme,
    sounds: { enabled: Boolean(candidate.sounds?.enabled) },
    language: candidate.language === "en-US" ? "en-US" : "pt-BR",
  };
}

function demoStoredSettings(): DeckSettings {
  try {
    const stored = localStorage.getItem(DEMO_SETTINGS_KEY);
    if (stored) {
      const parsed: unknown = JSON.parse(stored);
      const normalized = normalizeDeckSettings(parsed);
      if (normalized) return normalized;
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

function demoUsage(ids: number[]): GameUsage[] {
  return ids.flatMap((id) => {
    const game = demoGames.find((item) => item.id === id);
    return game ? [{ id: game.id, name: game.name }] : [];
  });
}

/** Lista sintética coerente com os jogos de demonstração. */
function demoRunnerList(): RunnerList {
  const wineDir = "/home/pedrocamargo/.local/share/lutris/runners/wine";
  const versions: WineVersionInfo[] = [
    {
      folder: "wine-ge-8-26-x86_64",
      version: "wine-ge-8-26",
      architecture: "x86_64",
      url: "https://lutris.net/files/runners/wine-ge-8-26-x86_64.tar.xz",
      recommended: true,
      installed: true,
      health: "complete",
      path: `${wineDir}/wine-ge-8-26-x86_64`,
      sizeBytes: 641_728_512,
      usedBy: demoUsage([1, 3, 5]),
      // O backend real carrega os não-especificados num único cartão.
      unspecifiedUsers: demoUsage([12, 14, 16, 17, 19, 21]),
    },
    {
      folder: "GE-Proton9-20",
      version: "GE-Proton9-20",
      architecture: "x86_64",
      url: "https://lutris.net/files/runners/GE-Proton9-20.tar.xz",
      recommended: false,
      installed: true,
      health: "complete",
      path: `${wineDir}/GE-Proton9-20`,
      sizeBytes: 482_344_960,
      usedBy: demoUsage([7, 8, 11]),
      unspecifiedUsers: [],
    },
    {
      folder: "wine-staging-9.22-x86_64",
      version: "wine-staging-9.22",
      architecture: "x86_64",
      url: "https://lutris.net/files/runners/wine-staging-9.22-x86_64.tar.xz",
      recommended: false,
      installed: false,
      health: "incomplete",
      path: `${wineDir}/wine-staging-9.22-x86_64`,
      sizeBytes: 12_582_912,
      usedBy: [],
      unspecifiedUsers: [],
    },
    {
      folder: "wine-9.0-x86_64",
      version: "wine-9.0",
      architecture: "x86_64",
      url: "https://lutris.net/files/runners/wine-9.0-x86_64.tar.xz",
      recommended: false,
      installed: false,
      health: null,
      path: null,
      sizeBytes: 0,
      usedBy: [],
      unspecifiedUsers: [],
    },
  ];

  return {
    versions,
    others: [
      { slug: "pcsx2", name: "PCSX2", installed: true },
      { slug: "ppsspp", name: "PPSSPP", installed: true },
      { slug: "rpcs3", name: "RPCS3", installed: true },
      { slug: "shadps4", name: "ShadPS4", installed: false },
      { slug: "dolphin", name: "Dolphin", installed: true },
    ],
    apiError: null,
  };
}

const DEMO_ROM_PLATFORMS: RomPlatform[] = [
  { id: "nes", label: "Nintendo Entertainment System (NES)", runner: "libretro" },
  { id: "snes", label: "Super Nintendo (SNES)", runner: "libretro" },
  { id: "n64", label: "Nintendo 64", runner: "libretro" },
  { id: "gamecube", label: "Nintendo GameCube", runner: "dolphin" },
  { id: "wii", label: "Nintendo Wii", runner: "dolphin" },
  { id: "switch", label: "Nintendo Switch", runner: "yuzu" },
  { id: "gb", label: "Game Boy / Game Boy Color", runner: "libretro" },
  { id: "gba", label: "Game Boy Advance", runner: "libretro" },
  { id: "ds", label: "Nintendo DS", runner: "libretro" },
  { id: "ps1", label: "PlayStation", runner: "libretro" },
  { id: "ps2", label: "PlayStation 2", runner: "pcsx2" },
  { id: "ps3", label: "PlayStation 3", runner: "rpcs3" },
  { id: "psp", label: "PlayStation Portable", runner: "libretro" },
  { id: "md", label: "Mega Drive / Genesis", runner: "libretro" },
  { id: "sms", label: "Master System", runner: "libretro" },
  { id: "gg", label: "Game Gear", runner: "libretro" },
  { id: "segacd", label: "Sega CD", runner: "libretro" },
  { id: "saturn", label: "Sega Saturn", runner: "libretro" },
  { id: "dc", label: "Dreamcast", runner: "libretro" },
  { id: "pico", label: "Sega Pico", runner: "libretro" },
  { id: "atari2600", label: "Atari 2600", runner: "stella" },
  { id: "atari800", label: "Atari 8-bit", runner: "atari800" },
  { id: "lynx", label: "Atari Lynx", runner: "libretro" },
  { id: "jaguar", label: "Atari Jaguar", runner: "libretro" },
  { id: "atari-st", label: "Atari ST", runner: "hatari" },
  { id: "amiga", label: "Commodore Amiga", runner: "fsuae" },
  { id: "amiga-1200", label: "Amiga 1200", runner: "fsuae" },
  { id: "amiga-cd32", label: "Amiga CD32", runner: "fsuae" },
  { id: "3do", label: "3DO", runner: "libretro" },
  { id: "colecovision", label: "ColecoVision", runner: "mame" },
  { id: "cdi", label: "Philips CD-i", runner: "mame" },
  { id: "msx", label: "MSX", runner: "libretro" },
  { id: "archimedes", label: "Acorn Archimedes", runner: "mame" },
  { id: "bbc", label: "Acorn BBC Micro", runner: "mame" },
  { id: "electron", label: "Acorn Electron", runner: "mame" },
  { id: "astrocade", label: "Bally Astrocade", runner: "mame" },
  { id: "wonderswan", label: "WonderSwan", runner: "mame" },
  { id: "wonderswancolor", label: "WonderSwan Color", runner: "mame" },
  { id: "cpc6128disk", label: "Amstrad CPC (disquete)", runner: "mame" },
  { id: "gx4000", label: "Amstrad GX4000", runner: "mame" },
  { id: "apple2", label: "Apple II", runner: "mame" },
  { id: "spectrumcass", label: "ZX Spectrum (fita)", runner: "mame" },
  { id: "c64prg", label: "Commodore 64 (PRG)", runner: "libretro" },
  { id: "c64g64", label: "Commodore 64 (G64)", runner: "libretro" },
];

const DEMO_ROM_EXTENSIONS: Record<string, string> = {
  nes: "nes",
  fds: "nes",
  sfc: "snes",
  smc: "snes",
  gba: "gba",
  n64: "n64",
  z64: "n64",
  gb: "gb",
  gbc: "gb",
  nds: "ds",
};

function demoRomInspection(path: string): RomInspection {
  const file = path.split("/").pop() ?? path;
  const stem = file.replace(/\.[^.]+$/, "");
  const name = stem
    .replace(/[_.]+/g, " ")
    .replace(/\s*\([^)]*\)\s*$/, "")
    .replace(/\s*\[[^\]]*\]\s*$/, "")
    .replace(/\s+/g, " ")
    .trim();
  const extension = file.includes(".") ? file.split(".").pop()!.toLowerCase() : "";
  return { name, platform: DEMO_ROM_EXTENSIONS[extension] ?? null };
}

function demoAddRomGame(input: RomManualInput): Game {
  const platform = DEMO_ROM_PLATFORMS.find((item) => item.id === input.platform);
  if (!platform) throw new Error("Plataforma não suportada no modo demonstração.");
  const id = Math.max(0, ...demoGames.map((game) => game.id)) + 1;
  const slug = input.name
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/(^-|-$)/g, "");
  const directory = input.file.includes("/")
    ? input.file.slice(0, input.file.lastIndexOf("/"))
    : null;
  const created: Game = {
    id,
    name: input.name,
    slug,
    runner: platform.runner,
    platform: platform.label,
    year: null,
    directory,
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
    genres: [],
    genreState: "missing",
  };
  demoGames.push(created);
  return created;
}

const demoSyncedPlaytime = new Map<number, number>();

const demoPendingPlaytime = new Map<number, { ms: number; lastEndedAt: number }>([
  [demoGames[0]?.id ?? 1, { ms: 2 * 3_600_000 + 15 * 60_000, lastEndedAt: Math.floor(Date.now() / 1000) - 86_400 }],
  [demoGames[2]?.id ?? 3, { ms: 45 * 60_000, lastEndedAt: Math.floor(Date.now() / 1000) - 3 * 86_400 }],
]);

const demoPcsx2Sections: Pcsx2Section[] = [
  {
    name: "EmuCore/GS",
    entries: [
      { key: "Renderer", value: "-1" },
      { key: "upscale_multiplier", value: "1" },
      { key: "deinterlace_mode", value: "0" },
      { key: "CASMode", value: "0" },
      { key: "ShadeBoost", value: "false" },
    ],
  },
  {
    name: "EmuCore",
    entries: [
      { key: "EnableSpeedhacks", value: "true" },
      { key: "EnableGameFixes", value: "false" },
    ],
  },
  {
    name: "Pad1",
    entries: [
      { key: "Cross", value: "1" },
      { key: "Circle", value: "2" },
    ],
  },
];

function demoPcsx2Settings(): Pcsx2Settings {
  return {
    path: "~/.config/PCSX2/inis/PCSX2.ini",
    running: false,
    sections: structuredClone(demoPcsx2Sections),
  };
}

function demoSavePcsx2Settings(changes: Pcsx2Change[]): void {
  for (const change of changes) {
    const section = demoPcsx2Sections.find((item) => item.name === change.section);
    const entry = section?.entries.find((item) => item.key === change.key);
    if (entry) entry.value = change.value;
  }
}

function demoPlaytimePreview(): PlaytimePreview[] {
  const rows: PlaytimePreview[] = [];
  for (const [gameId, pending] of demoPendingPlaytime) {
    const game = demoGames.find((item) => item.id === gameId);
    if (!game) continue;
    rows.push({
      gameId,
      name: game.name,
      dbSeconds: game.playtimeSeconds,
      pendingMs: pending.ms,
      newSeconds: game.playtimeSeconds + pending.ms / 1000,
      lastEndedAt: pending.lastEndedAt,
    });
  }
  return rows.sort((a, b) => a.name.localeCompare(b.name, "pt-BR"));
}

function demoSyncPlaytime(): PlaytimeSyncResult {
  let games = 0;
  let sessions = 0;
  let addedMs = 0;
  for (const [gameId, pending] of demoPendingPlaytime) {
    const game = demoGames.find((item) => item.id === gameId);
    if (!game) continue;
    game.playtimeSeconds += pending.ms / 1000;
    demoSyncedPlaytime.set(gameId, (demoSyncedPlaytime.get(gameId) ?? 0) + pending.ms);
    games += 1;
    sessions += 1;
    addedMs += pending.ms;
  }
  demoPendingPlaytime.clear();
  return { games, sessions, addedMs, skippedSessions: 0 };
}

function demoRefreshGenres(onlyInstalled: boolean): void {  const genres = ["Action", "Role-Playing Game (RPG)", "Platformer", "Strategy"];
  demoGames.forEach((game, index) => {
    if (onlyInstalled && !game.installed) return;
    if (game.genreState !== "missing") return;
    game.genres = [genres[index % genres.length]];
    game.genreState = "known";
  });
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
        genres: [],
        genreState: "missing",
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
          file: `${directory}/demo-rom.sfc`,
          name: "Demo ROM",
          platform: "snes",
          id: 1,
          error: null,
        },
        {
          file: `${directory}/homebrew-rom.bin`,
          name: null,
          platform: null,
          id: null,
          error: "hash não reconhecido pelo Lutris",
          suggestedName: "Homebrew Rom",
          suggestedPlatform: null,
        },
      ];
    }
    return invoke<RomImportResult[]>("import_roms", { directory });
  },

  async listRomPlatforms(): Promise<RomPlatform[]> {
    if (isDemo) {
      await wait(40);
      return DEMO_ROM_PLATFORMS;
    }
    return invoke<RomPlatform[]>("list_rom_platforms");
  },

  async inspectRom(path: string): Promise<RomInspection> {
    if (isDemo) {
      await wait(40);
      return demoRomInspection(path);
    }
    return invoke<RomInspection>("inspect_rom", { path });
  },

  async addRomGame(input: RomManualInput): Promise<Game> {
    if (isDemo) {
      await wait(350);
      return demoAddRomGame(input);
    }
    return invoke<Game>("add_rom_game", { input });
  },

  async refreshGenres(onlyInstalled = false, force = false): Promise<void> {
    if (isDemo) {
      await wait(250);
      demoRefreshGenres(onlyInstalled);
      return;
    }
    return invoke<void>("refresh_genres", { onlyInstalled, force });
  },

  async cancelGenreRefresh(): Promise<void> {
    if (isDemo) return;
    return invoke<void>("cancel_genre_refresh");
  },

  async getGenreTask(): Promise<GenreProgress | null> {
    if (isDemo) return null;
    return invoke<GenreProgress | null>("get_genre_task");
  },

  async openPath(path: string): Promise<void> {
    if (isDemo) return;
    return invoke<void>("open_path", { path });
  },

  async listWineVersions(): Promise<RunnerList> {
    if (isDemo) {
      await wait(120);
      return demoRunnerList();
    }
    return invoke<RunnerList>("list_wine_versions");
  },

  async preflightWineInstall(url: string): Promise<Preflight> {
    if (isDemo) {
      await wait(180);
      return {
        downloadBytes: 183_500_800,
        freeBytes: 120_000_000_000,
        requiredBytes: 2_684_354_560,
        ok: true,
      };
    }
    return invoke<Preflight>("preflight_wine_install", { url });
  },

  async installWineVersion(folder: string, url: string): Promise<void> {
    if (isDemo) {
      await wait(400);
      return;
    }
    return invoke<void>("install_wine_version", { folder, url });
  },

  async cancelRunnerInstall(): Promise<void> {
    if (isDemo) return;
    return invoke<void>("cancel_runner_install");
  },

  async getRunnerTask(): Promise<RunnerProgress | null> {
    if (isDemo) return null;
    return invoke<RunnerProgress | null>("get_runner_task");
  },

  async takeRunnerDone(): Promise<RunnerDone | null> {
    if (isDemo) return null;
    return invoke<RunnerDone | null>("take_runner_done");
  },

  async removeWineVersion(folder: string): Promise<void> {
    if (isDemo) {
      await wait(250);
      return;
    }
    return invoke<void>("remove_wine_version", { folder });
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
      const pending = demoPendingPlaytime.get(gameId)?.ms ?? 0;
      const synced = demoSyncedPlaytime.get(gameId) ?? 0;
      return {
        totalMs: synced + pending,
        count: synced + pending > 0 ? 1 : 0,
        last: null,
        syncedMs: synced,
        pendingMs: pending,
      };
    }
    return invoke<SessionStats>("get_session_stats", { gameId });
  },

  async playtimePreview(): Promise<PlaytimePreview[]> {
    if (isDemo) {
      await wait(200);
      return demoPlaytimePreview();
    }
    return invoke<PlaytimePreview[]>("playtime_preview");
  },

  async syncPlaytime(): Promise<PlaytimeSyncResult> {
    if (isDemo) {
      await wait(450);
      return demoSyncPlaytime();
    }
    return invoke<PlaytimeSyncResult>("sync_playtime");
  },

  async pcsx2Settings(): Promise<Pcsx2Settings> {
    if (isDemo) {
      await wait(120);
      return demoPcsx2Settings();
    }
    return invoke<Pcsx2Settings>("get_pcsx2_settings");
  },

  async savePcsx2Settings(changes: Pcsx2Change[]): Promise<Pcsx2Settings> {
    if (isDemo) {
      await wait(200);
      demoSavePcsx2Settings(changes);
      return demoPcsx2Settings();
    }
    return invoke<Pcsx2Settings>("save_pcsx2_settings", { changes });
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
    if (isDemo) {
      // Caminhos sintéticos apenas dentro de "Adicionar jogos" para a
      // demonstração conseguir exercitar importação, ROM manual e formulários.
      const inAddGames =
        typeof document !== "undefined" && Boolean(document.querySelector(".addgames"));
      if (!inAddGames) return null;
      return directory
        ? "/tmp/lutris-deck-demo/roms"
        : "/tmp/lutris-deck-demo/roms/Homebrew (Demo).sfc";
    }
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

  async igdbDetails(id: number): Promise<IgdbDetails> {
    if (isDemo) {
      await wait(220);
      const game = demoGames.find((item) => item.id === id);
      if (id % 4 === 0) {
        return {
          state: "not_found",
          igdbId: null,
          summary: null,
          rating: null,
          aggregatedRating: null,
          releaseYear: null,
          artwork: null,
          screenshots: [],
        };
      }
      return {
        state: "found",
        igdbId: 1000 + id,
        summary:
          "Uma aventura de ação com combate corpo a corpo, exploração e uma campanha focada em narrativa.",
        rating: 82,
        aggregatedRating: 88,
        releaseYear: game?.year ?? null,
        artwork: null,
        screenshots: [],
      };
    }
    return invoke<IgdbDetails>("get_igdb_details", { id });
  },

  async fetchIgdbBanner(id: number, url?: string): Promise<Game> {
    if (isDemo) {
      throw new Error(
        "Modo demonstração: o IGDB só funciona na janela nativa “Lutris Deck”.",
      );
    }
    return invoke<Game>("fetch_igdb_banner", { id, url: url ?? null });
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
