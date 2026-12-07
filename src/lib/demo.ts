import type {
  ConfigApplyResult,
  ConfigChange,
  ConfigEntry,
  ConfigScope,
  ConfigView,
  DeckSettings,
  EnvironmentInfo,
  Game,
  HomeData,
  JournalChange,
  JournalEntry,
  OptionDef,
  Origin,
  RawConfig,
  RunnerSchema,
  SchemaResponse,
} from "./types";

/**
 * Dados sintéticos para rodar a UI no navegador (`pnpm dev` sem Tauri).
 * Nunca são usados no app real: `isDemo` só é true quando não há Tauri.
 * Os títulos são inventados de propósito e a UI mostra o selo "Demonstração".
 */
const now = Math.floor(Date.now() / 1000);
const day = 86_400;

/**
 * `?bench=1000|5000` expande a demonstração para medir layout no preview.
 * Não cria capas de propósito: o benchmark de imagem é o nativo com a fixture.
 */
const demoBenchCount = (() => {
  if (typeof window === "undefined") return 0;
  const raw = new URLSearchParams(window.location.search).get("bench");
  return raw === "1000" || raw === "5000" ? Number(raw) : 0;
})();

function game(
  id: number,
  name: string,
  runner: string | null,
  options: Partial<Game> = {},
): Game {
  return {
    id,
    name,
    slug: name
      .toLowerCase()
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/(^-|-$)/g, ""),
    runner,
    platform: runner === "linux" ? "Linux" : "Windows",
    year: 2018 + (id % 7),
    directory: null,
    playtimeSeconds: 0,
    lastPlayed: null,
    installed: true,
    installedAt: now - id * day,
    service: null,
    favorite: false,
    coverPath: null,
    bannerPath: null,
    configPath: null,
    coverVersion: 0,
    bannerVersion: 0,
    genres: [],
    genreState: "missing",
    ...options,
  };
}

export const demoGames: Game[] = (() => {
  const base: Game[] = [
    game(1, "Ashen Vale", "wine", {
      playtimeSeconds: 30 * 3600 + 12 * 60,
      lastPlayed: now - 2 * day,
      favorite: true,
      year: 2022,
      configPath: "/home/pedrocamargo/.local/share/lutris/games/ashen-vale-1.yml",
    }),
    game(2, "Orbitfall", "linux", {
      playtimeSeconds: 12 * 3600,
      lastPlayed: now - 5 * day,
      favorite: true,
      year: 2023,
    }),
    game(3, "Neon Drift", "wine", {
      playtimeSeconds: 4 * 3600 + 40 * 60,
      lastPlayed: now - 9 * day,
      year: 2021,
    }),
    game(4, "The Last Cartographer", "linux", {
      playtimeSeconds: 51 * 3600,
      lastPlayed: now - 12 * day,
      favorite: true,
      year: 2019,
    }),
    game(5, "Ironwood", "wine", {
      playtimeSeconds: 2 * 3600,
      lastPlayed: now - 18 * day,
      year: 2020,
    }),
    game(6, "Solstice Run", "linux", {
      playtimeSeconds: 42 * 60,
      lastPlayed: now - 1 * day,
      year: 2024,
    }),
    game(7, "Hollow Signal", "wine", {
      playtimeSeconds: 9 * 3600,
      lastPlayed: now - 30 * day,
      year: 2018,
    }),
    game(8, "Cinder Bay", "wine", {
      playtimeSeconds: 18 * 3600,
      lastPlayed: now - 44 * day,
      year: 2020,
    }),
    game(9, "Paper Kingdoms", "linux", {
      playtimeSeconds: 6 * 3600,
      favorite: true,
      year: 2022,
    }),
    game(10, "Static Bloom", "linux", {
      playtimeSeconds: 1 * 3600,
      year: 2023,
    }),
    game(11, "Nightshift 84", "wine", {
      playtimeSeconds: 22 * 3600,
      lastPlayed: now - 3 * day,
      year: 2021,
    }),
    game(12, "Glass Horizon", "wine", {
      playtimeSeconds: 3 * 3600,
      year: 2019,
    }),
    game(13, "Moss & Machine", "linux", {
      playtimeSeconds: 7 * 3600,
      favorite: true,
      year: 2024,
    }),
    game(14, "Redline Requiem", "wine", {
      playtimeSeconds: 15 * 3600,
      year: 2017,
    }),
    game(15, "Low Orbit", "linux", {
      playtimeSeconds: 5 * 3600,
      year: 2022,
    }),
    game(16, "The Quiet Forge", "wine", {
      playtimeSeconds: 11 * 3600,
      year: 2020,
    }),
    game(17, "Saltwater Ghosts", "wine", {
      playtimeSeconds: 2 * 3600,
      year: 2018,
    }),
    game(18, "Aster House", "linux", {
      playtimeSeconds: 8 * 3600,
      year: 2023,
    }),
    game(19, "Dust & Neon", "wine", {
      playtimeSeconds: 26 * 3600,
      year: 2021,
    }),
    game(20, "Waveform", "linux", {
      playtimeSeconds: 3 * 3600,
      year: 2024,
    }),
    game(21, "Blackglass", "wine", {
      playtimeSeconds: 14 * 3600,
      year: 2019,
    }),
    game(22, "Winterlight", "linux", {
      playtimeSeconds: 4 * 3600,
      favorite: true,
      year: 2022,
    }),
    game(23, "Copper Sky", "pcsx2", {
      playtimeSeconds: 32 * 3600,
      lastPlayed: now - 7 * day,
      platform: "PlayStation 2",
      year: 2006,
    }),
    game(24, "Tidebreaker", "rpcs3", {
      playtimeSeconds: 19 * 3600,
      platform: "PlayStation 3",
      year: 2013,
    }),
    game(25, "Pocket Rally", "ppsspp", {
      playtimeSeconds: 9 * 3600,
      platform: "PlayStation Portable",
      year: 2010,
    }),
    game(26, "Epic Games Store", null, {
      installed: false,
      service: "epic-games-store",
      platform: null,
      year: null,
    }),
    game(27, "GOG Galaxy", null, {
      installed: false,
      service: "gog",
      platform: null,
      year: null,
    }),
  ];

  for (let index = 0; index < demoBenchCount; index += 1) {
    const id = 1000 + index;
    base.push(
      game(id, `Bench ${String(index + 1).padStart(4, "0")}`, index % 2 ? "wine" : "linux", {
        playtimeSeconds: (index % 40) * 900,
        lastPlayed: index % 3 === 0 ? now - index * 60 : null,
        installedAt: now - index * 3600,
        favorite: index % 5 === 0,
        coverPath: null,
        bannerPath: null,
        configPath: null,
      }),
    );
  }

  return base;
})();

const demoGenreSeeds: Array<[number, string[], "known" | "not_found"]> = [
  [0, ["Action", "Platformer"], "known"],
  [1, ["Role-Playing Game (RPG)"], "known"],
  [2, ["Action", "Shooter"], "known"],
  [3, ["Strategy"], "known"],
  [4, ["Racing"], "known"],
  [8, [], "not_found"],
];
for (const [index, genres, state] of demoGenreSeeds) {
  const item = demoGames[index];
  if (item) {
    item.genres = genres;
    item.genreState = state;
  }
}

export const demoHome: HomeData = (() => {
  const installedAll = demoGames.filter((item) => item.installed);
  // Mesma ordem do backend: recém-instalado primeiro (o hero cai no novo).
  installedAll.sort(
    (a, b) =>
      (b.installedAt ?? 0) - (a.installedAt ?? 0) ||
      a.name.localeCompare(b.name, "pt-BR"),
  );
  const installedCount = installedAll.length;

  const continuePlayingAll = installedAll
    .filter((item) => (item.lastPlayed ?? 0) > 0)
    .sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0));
  const continuePlaying = continuePlayingAll.slice(0, 12);
  const recentAll = [...installedAll].sort(
    (a, b) =>
      (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0) ||
      b.playtimeSeconds - a.playtimeSeconds,
  );
  const recent = recentAll.slice(0, 12);
  const favoritesAll = demoGames.filter((item) => item.favorite);

  return {
    continuePlaying,
    recent,
    installed: installedAll.slice(0, 24),
    favorites: favoritesAll.slice(0, 24),
    counts: {
      continuePlaying: continuePlayingAll.length,
      recent: recentAll.length,
      installed: installedCount,
      favorites: favoritesAll.length,
    },
    total: demoGames.length,
    installedCount,
  };
})();

export const demoEnvironment: EnvironmentInfo = {
  lutrisVersion: "0.5.22",
  lutrisBinary: "/usr/bin/lutris",
  dataDir: "/home/pedrocamargo/.local/share/lutris",
  configDir: "/home/pedrocamargo/.local/share/lutris",
  dbPath: "/home/pedrocamargo/.local/share/lutris/pga.db",
  dbExists: true,
  gamesDir: "/home/pedrocamargo/.local/share/lutris/games",
  runnersDir: "/home/pedrocamargo/.local/share/lutris/runners",
  coverartDir: "/home/pedrocamargo/.local/share/lutris/coverart",
  bannersDir: "/home/pedrocamargo/.local/share/lutris/banners",
  flatpak: false,
  lutrisRunning: false,
  gameCount: demoGames.length,
  gamepad: { connected: false, name: null, family: null },
};

/* ------------------------------------------------------------------ */
/* Configurações: catálogo, views e journal sintéticos.               */
/* ------------------------------------------------------------------ */

const demoConfigDir = "/home/pedrocamargo/.local/share/lutris";
const demoGamesDir = `${demoConfigDir}/games`;

function optionDef(
  section: string,
  option: string,
  kind: string,
  label: string,
  group: string,
  extra: Partial<OptionDef> = {},
): OptionDef {
  return {
    section,
    option,
    kind,
    label,
    help: "",
    group,
    default: null,
    choices: null,
    advanced: false,
    dynamicDefault: false,
    dynamicChoices: false,
    ...extra,
  };
}

function configEntry(
  def: OptionDef,
  values: Partial<ConfigEntry>,
): ConfigEntry {
  return {
    section: def.section,
    option: def.option,
    kind: def.kind,
    label: def.label,
    help: def.help,
    group: def.group,
    advanced: def.advanced,
    effective: def.default,
    origin: "default",
    local: null,
    overridden: false,
    effectiveOrigins: null,
    choices: def.choices,
    dynamicDefault: def.dynamicDefault,
    dynamicChoices: def.dynamicChoices,
    ...values,
  };
}

const gamemodeDef = optionDef(
  "system",
  "gamemode",
  "bool",
  "GameMode",
  "Desempenho",
  {
    default: false,
    help: "Pede ao GameMode do sistema para priorizar o jogo em execução.",
  },
);

const mangohudDef = optionDef(
  "system",
  "mangohud",
  "bool",
  "MangoHud",
  "Desempenho",
  {
    default: false,
    help: "Exibe o overlay do MangoHud durante o jogo.",
  },
);

const envDef = optionDef(
  "system",
  "env",
  "mapping",
  "Variáveis de ambiente",
  "Ambiente",
  {
    default: {},
    help: "Variáveis exportadas para o processo do jogo. Chaves são mescladas entre as camadas.",
  },
);

const dxvkDef = optionDef("wine", "dxvk", "bool", "DXVK", "Desempenho", {
  default: true,
  help: "Traduz Direct3D 9/10/11 para Vulkan usando o DXVK.",
});

const wineVersionDef = optionDef(
  "wine",
  "version",
  "choice",
  "Versão do Wine",
  "Wine",
  {
    default: "GE-Proton9-20",
    choices: [
      { value: "GE-Proton9-20", label: "GE-Proton9-20" },
      { value: "wine-ge-8-26", label: "Wine-GE 8.26" },
      { value: "system", label: "Wine do sistema" },
    ],
    dynamicChoices: true,
    help: "Build do Wine usado para este runner.",
  },
);

const overridesDef = optionDef(
  "wine",
  "overrides",
  "mapping",
  "Overrides de DLL",
  "Wine",
  {
    default: {},
    help: "Mapa de DLL → builtin/native aplicado ao prefixo do jogo.",
  },
);

const wineEnvDef = optionDef(
  "wine",
  "env",
  "mapping",
  "Variáveis do Wine",
  "Ambiente",
  {
    default: {},
    help: "Variáveis específicas do runner Wine.",
  },
);

const exeDef = optionDef("game", "exe", "text", "Executável", "Jogo", {
  help: "Caminho do executável dentro do prefixo do jogo.",
});

const argsDef = optionDef("game", "args", "text", "Argumentos", "Jogo", {
  help: "Argumentos de linha de comando passados ao executável.",
});

const workingDirDef = optionDef(
  "game",
  "working_dir",
  "path",
  "Diretório de trabalho",
  "Jogo",
  {
    advanced: true,
    help: "Diretório inicial do processo do jogo.",
  },
);

const linuxSchedDef = optionDef(
  "linux",
  "sched_policy",
  "choice",
  "Escalonador",
  "Desempenho",
  {
    default: "default",
    choices: [
      { value: "default", label: "Padrão do sistema" },
      { value: "performance", label: "Performance" },
    ],
  },
);

const linuxLatencyDef = optionDef(
  "linux",
  "low_latency",
  "bool",
  "Baixa latência",
  "Desempenho",
  { default: false },
);

const playableDefs: OptionDef[] = [exeDef, argsDef, workingDirDef];

const linuxRunner: RunnerSchema = {
  slug: "linux",
  label: "Linux",
  game: playableDefs,
  runner: [linuxSchedDef, linuxLatencyDef],
  error: null,
};

const pcsx2RendererDef = optionDef("pcsx2", "renderer", "choice", "Renderer", "Vídeo", {
  default: "vulkan",
  choices: [
    { label: "Vulkan", value: "vulkan" },
    { label: "OpenGL", value: "gl" },
  ],
  help: "Backend gráfico usado pelo PCSX2.",
});

const pcsx2BiosDef = optionDef("pcsx2", "bios", "file", "BIOS", "Sistema", {
  default: "",
  help: "Caminho da BIOS do PlayStation 2.",
});

const pcsx2Runner: RunnerSchema = {
  slug: "pcsx2",
  label: "PCSX2",
  game: [],
  runner: [pcsx2RendererDef, pcsx2BiosDef],
  error: null,
};

const wineRunner: RunnerSchema = {
  slug: "wine",
  label: "Wine",
  game: playableDefs,
  runner: [dxvkDef, wineVersionDef, overridesDef, wineEnvDef],
  error: null,
};

export const demoSchema: SchemaResponse = {
  schemaVersion: 1,
  lutrisVersion: "0.5.22",
  generatedAt: now,
  degraded: false,
  reason: null,
  system: [gamemodeDef, mangohudDef, envDef],
  systemDefaults: { gamemode: false, mangohud: false },
  systemDefaultsByRunner: { wine: { mangohud: true } },
  runners: [wineRunner, linuxRunner, pcsx2Runner],
};

export const demoConfigs: Record<string, ConfigView> = {
  "runner:pcsx2": {
    scope: { kind: "runner", runner: "pcsx2" },
    targetPath: `${demoConfigDir}/runners/pcsx2.yml`,
    runner: "pcsx2",
    exists: true,
    hash: "demo-pcsx2-1",
    degraded: false,
    note: null,
    groups: [
      {
        name: "Vídeo",
        entries: [
          configEntry(pcsx2RendererDef, {
            effective: "vulkan",
            origin: "runner",
          }),
        ],
      },
      {
        name: "Sistema",
        entries: [
          configEntry(pcsx2BiosDef, {
            effective: "",
            origin: "runner",
          }),
        ],
      },
    ],
  },
  system: {
    scope: { kind: "system" },
    targetPath: `${demoConfigDir}/system.yml`,
    runner: null,
    exists: true,
    hash: "demo-system-1",
    degraded: false,
    note: null,
    groups: [
      {
        name: "Desempenho",
        entries: [
          configEntry(gamemodeDef, {
            local: true,
            effective: true,
            origin: "system",
            overridden: true,
          }),
          configEntry(mangohudDef, {
            local: false,
            effective: false,
            origin: "system",
            overridden: true,
          }),
        ],
      },
      {
        name: "Ambiente",
        entries: [
          configEntry(envDef, {
            local: { WINEDEBUG: "-all" },
            effective: { WINEDEBUG: "-all" },
            origin: "system",
            overridden: true,
            effectiveOrigins: { WINEDEBUG: "system" },
          }),
        ],
      },
    ],
  },
  "runner:wine": {
    scope: { kind: "runner", runner: "wine" },
    targetPath: `${demoConfigDir}/runners/wine.yml`,
    runner: "wine",
    exists: true,
    hash: "demo-runner-wine-1",
    degraded: false,
    note: "Arquivo de demonstração: nenhum dado real do Lutris é lido.",
    groups: [
      {
        name: "Desempenho",
        entries: [
          configEntry(dxvkDef, {
            local: true,
            effective: true,
            origin: "runner",
            overridden: true,
          }),
          configEntry(gamemodeDef, {
            local: null,
            effective: false,
            origin: "default",
          }),
          configEntry(mangohudDef, {
            local: null,
            effective: true,
            origin: "default",
          }),
        ],
      },
      {
        name: "Wine",
        entries: [
          configEntry(wineVersionDef, {
            local: "GE-Proton9-20",
            effective: "GE-Proton9-20",
            origin: "runner",
            overridden: true,
          }),
          configEntry(overridesDef, {
            local: { d3d11: "native", dxgi: "native" },
            effective: { d3d11: "native", dxgi: "native" },
            origin: "runner",
            overridden: true,
          }),
        ],
      },
      {
        name: "Ambiente",
        entries: [
          configEntry(wineEnvDef, {
            local: { WINEDEBUG: "-all" },
            effective: { WINEDEBUG: "-all" },
            origin: "runner",
            overridden: true,
          }),
          configEntry(envDef, {
            local: { DXVK_HUD: "compiler" },
            effective: { WINEDEBUG: "-all", DXVK_HUD: "compiler" },
            origin: "runner",
            overridden: true,
            effectiveOrigins: { WINEDEBUG: "system", DXVK_HUD: "runner" },
          }),
        ],
      },
    ],
  },
  "game:1": {
    scope: { kind: "game", gameId: 1 },
    targetPath: `${demoGamesDir}/ashen-vale-1.yml`,
    runner: "wine",
    exists: true,
    hash: "demo-game-1-1",
    degraded: false,
    note: null,
    groups: [
      {
        name: "Jogo",
        entries: [
          configEntry(exeDef, {
            local: "drive_c/Ashen Vale/AshenVale.exe",
            effective: "drive_c/Ashen Vale/AshenVale.exe",
            origin: "game",
            overridden: true,
          }),
          configEntry(argsDef, {
            local: "-windowed -novid",
            effective: "-windowed -novid",
            origin: "game",
            overridden: true,
          }),
          configEntry(workingDirDef, {
            local: "drive_c/Ashen Vale",
            effective: "drive_c/Ashen Vale",
            origin: "game",
            overridden: true,
          }),
        ],
      },
      {
        name: "Desempenho",
        entries: [
          configEntry(dxvkDef, {
            local: null,
            effective: true,
            origin: "runner",
          }),
          configEntry(gamemodeDef, {
            local: true,
            effective: true,
            origin: "game",
            overridden: true,
          }),
          configEntry(mangohudDef, {
            local: null,
            effective: true,
            origin: "default",
          }),
        ],
      },
      {
        name: "Wine",
        entries: [
          configEntry(wineVersionDef, {
            local: null,
            effective: "GE-Proton9-20",
            origin: "runner",
          }),
          configEntry(overridesDef, {
            local: { d3d11: "builtin", dxgi: "builtin" },
            effective: { d3d11: "builtin", dxgi: "builtin" },
            origin: "game",
            overridden: true,
          }),
          configEntry(wineEnvDef, {
            local: null,
            effective: { WINEDEBUG: "-all" },
            origin: "runner",
          }),
        ],
      },
      {
        name: "Ambiente",
        entries: [
          configEntry(envDef, {
            local: { MANGOHUD: "1" },
            effective: {
              WINEDEBUG: "-all",
              DXVK_HUD: "compiler",
              MANGOHUD: "1",
            },
            origin: "game",
            overridden: true,
            effectiveOrigins: {
              WINEDEBUG: "system",
              DXVK_HUD: "runner",
              MANGOHUD: "game",
            },
          }),
        ],
      },
    ],
  },
};

const systemRawText = `system:
  gamemode: true
  mangohud: false
  env:
    WINEDEBUG: -all
`;

const runnerRawText = `wine:
  dxvk: true
  version: GE-Proton9-20
  overrides:
    d3d11: native
    dxgi: native
  env:
    WINEDEBUG: -all
system:
  env:
    DXVK_HUD: compiler
`;

const gameRawText = `game:
  exe: drive_c/Ashen Vale/AshenVale.exe
  args: -windowed -novid
  working_dir: drive_c/Ashen Vale
wine:
  overrides:
    d3d11: builtin
    dxgi: builtin
system:
  gamemode: true
  env:
    MANGOHUD: "1"
`;

export const demoRaw: Record<string, RawConfig> = {
  system: {
    path: `${demoConfigDir}/system.yml`,
    exists: true,
    hash: "demo-system-1",
    text: systemRawText,
  },
  "runner:wine": {
    path: `${demoConfigDir}/runners/wine.yml`,
    exists: true,
    hash: "demo-runner-wine-1",
    text: runnerRawText,
  },
  "game:1": {
    path: `${demoGamesDir}/ashen-vale-1.yml`,
    exists: true,
    hash: "demo-game-1-1",
    text: gameRawText,
  },
};

export const demoJournal: Record<string, JournalEntry[]> = {
  system: [],
  "runner:wine": [],
  "game:1": [],
};

export const DEFAULT_DECK_SETTINGS: DeckSettings = {
  version: 3,
  controller: {
    confirm: "south",
    back: "east",
    context: "north",
    secondary: "west",
    menu: "start",
    view: "select",
    lb: "lb",
    rb: "rb",
    lt: "lt",
    rt: "rt",
  },
  behavior: { confirmDestructive: true, reduceMotion: false },
  theme: "dark",
  sounds: { enabled: false },
  language: "pt-BR",
};

export const demoDeckSettings: DeckSettings = structuredClone(DEFAULT_DECK_SETTINGS);

let demoHashSequence = 1;
let demoJournalSequence = 1;

const demoRawUndo = new Map<
  string,
  { text: string; exists: boolean }
>();

function clone<T>(value: T): T {
  return structuredClone(value);
}

function scopeKey(scope: ConfigScope): string {
  switch (scope.kind) {
    case "system":
      return "system";
    case "runner":
      return `runner:${scope.runner}`;
    case "game":
      return `game:${scope.gameId}`;
  }
}

function localOrigin(scope: ConfigScope): Origin {
  switch (scope.kind) {
    case "system":
      return "system";
    case "runner":
      return "runner";
    case "game":
      return "game";
  }
}

function recordOf(value: unknown): Record<string, unknown> {
  if (value && typeof value === "object" && !Array.isArray(value)) {
    return { ...(value as Record<string, unknown>) };
  }
  return {};
}

function subkeyOf(value: unknown, subkey: string): unknown {
  return recordOf(value)[subkey];
}

function nextHash(key: string): string {
  demoHashSequence += 1;
  return `demo-${key}-${demoHashSequence}`;
}

function makeJournalEntry(
  key: string,
  view: ConfigView,
  kind: string,
  changes: JournalChange[],
  resultHash: string,
  undoes: string | null,
): JournalEntry {
  const id = `demo-journal-${Date.now()}-${demoJournalSequence}`;
  demoJournalSequence += 1;
  return {
    id,
    at: Math.floor(Date.now() / 1000),
    scope: key,
    targetPath: view.targetPath,
    kind,
    changes,
    backup: null,
    created: false,
    resultHash,
    undoes,
  };
}

function ensureDemoView(scope: ConfigScope): ConfigView {
  const key = scopeKey(scope);
  const existing = demoConfigs[key];
  if (existing) return existing;

  const template =
    scope.kind === "game"
      ? demoConfigs["game:1"]
      : demoConfigs["runner:wine"];
  const view = clone(template);
  view.scope = scope;
  view.hash = `demo-${key}-1`;
  if (scope.kind === "game") {
    const game = demoGames.find((item) => item.id === scope.gameId);
    view.targetPath = `${demoGamesDir}/${game?.slug ?? `game-${scope.gameId}`}.yml`;
  } else if (scope.kind === "runner") {
    view.runner = scope.runner;
    view.targetPath = `${demoConfigDir}/runners/${scope.runner}.yml`;
  }
  demoConfigs[key] = view;
  demoJournal[key] = [];
  return view;
}

function ensureDemoJournal(key: string): JournalEntry[] {
  const existing = demoJournal[key];
  if (existing) return existing;
  demoJournal[key] = [];
  return demoJournal[key];
}

function ensureDemoRaw(scope: ConfigScope, view: ConfigView): RawConfig {
  const key = scopeKey(scope);
  const existing = demoRaw[key];
  if (existing) return existing;

  const template =
    scope.kind === "game" ? demoRaw["game:1"] : demoRaw["runner:wine"];
  const raw: RawConfig = {
    ...clone(template),
    path: view.targetPath,
    hash: view.hash,
  };
  demoRaw[key] = raw;
  return raw;
}

function findEntry(
  view: ConfigView,
  section: string,
  key: string,
): ConfigEntry | null {
  for (const group of view.groups) {
    for (const entry of group.entries) {
      if (entry.section === section && entry.option === key) {
        return entry;
      }
    }
  }
  return null;
}

function applyDemoChange(
  entry: ConfigEntry,
  change: ConfigChange,
  origin: Origin,
): JournalChange {
  let before: unknown = null;

  if (change.subkey) {
    const local = recordOf(entry.local);
    const effective = recordOf(entry.effective);
    before = subkeyOf(entry.local, change.subkey) ?? null;

    if (change.remove) {
      delete local[change.subkey];
      delete effective[change.subkey];
    } else {
      local[change.subkey] = change.value;
      effective[change.subkey] = change.value;
    }

    entry.local = Object.keys(local).length ? local : null;
    entry.effective = Object.keys(effective).length ? effective : null;
    entry.overridden = entry.local !== null;

    if (entry.effectiveOrigins) {
      if (change.remove) delete entry.effectiveOrigins[change.subkey];
      else entry.effectiveOrigins[change.subkey] = origin;
      if (!Object.keys(entry.effectiveOrigins).length) {
        entry.effectiveOrigins = null;
      }
    }

    entry.origin = change.remove
      ? entry.effective
        ? entry.origin
        : "unset"
      : origin;
  } else {
    before = entry.local ?? null;
    if (change.remove) {
      entry.local = null;
      entry.effective = null;
      entry.overridden = false;
      entry.origin = "unset";
    } else {
      entry.local = change.value ?? null;
      entry.effective = change.value ?? null;
      entry.overridden = true;
      entry.origin = origin;
    }
  }

  return {
    section: change.section,
    key: change.key,
    subkey: change.subkey,
    before,
    after: change.remove ? null : change.value,
    remove: change.remove,
  };
}

function revertDemoChange(
  entry: ConfigEntry,
  change: JournalChange,
  origin: Origin,
): void {
  const restore = change.before !== null && change.before !== undefined;

  if (change.subkey) {
    const local = recordOf(entry.local);
    const effective = recordOf(entry.effective);

    if (restore) {
      local[change.subkey] = change.before;
      effective[change.subkey] = change.before;
    } else {
      delete local[change.subkey];
      delete effective[change.subkey];
    }

    entry.local = Object.keys(local).length ? local : null;
    entry.effective = Object.keys(effective).length ? effective : null;
    entry.overridden = entry.local !== null;

    if (entry.effectiveOrigins) {
      if (restore) entry.effectiveOrigins[change.subkey] = origin;
      else delete entry.effectiveOrigins[change.subkey];
      if (!Object.keys(entry.effectiveOrigins).length) {
        entry.effectiveOrigins = null;
      }
    }

    entry.origin = entry.effective || entry.local ? origin : "unset";
  } else if (restore) {
    entry.local = change.before;
    entry.effective = change.before;
    entry.overridden = true;
    entry.origin = origin;
  } else {
    entry.local = null;
    entry.effective = null;
    entry.overridden = false;
    entry.origin = "unset";
  }
}

export function demoConfigView(scope: ConfigScope): ConfigView {
  return clone(ensureDemoView(scope));
}

export function demoApplyChanges(
  scope: ConfigScope,
  changes: ConfigChange[],
  expectedHash: string,
): ConfigApplyResult {
  const key = scopeKey(scope);
  const view = ensureDemoView(scope);

  if (expectedHash !== view.hash) {
    throw new Error(
      "O arquivo mudou fora do Deck. Recarregue a configuração antes de salvar.",
    );
  }

  const origin = localOrigin(scope);
  const pairs = changes.map((change) => {
    const entry = findEntry(view, change.section, change.key);
    if (!entry) {
      throw new Error(
        `A opção ${change.section}.${change.key} não existe na demonstração.`,
      );
    }
    return { change, entry };
  });

  const journalChanges = pairs.map(({ change, entry }) =>
    applyDemoChange(entry, change, origin),
  );

  const hash = nextHash(key);
  view.hash = hash;
  const entry = makeJournalEntry(
    key,
    view,
    "apply",
    journalChanges,
    hash,
    null,
  );
  ensureDemoJournal(key).push(entry);

  return { entry: clone(entry), view: clone(view) };
}

export function demoRawView(scope: ConfigScope): RawConfig {
  const view = ensureDemoView(scope);
  return clone(ensureDemoRaw(scope, view));
}

export function demoSaveRaw(
  scope: ConfigScope,
  text: string,
  expectedHash: string,
): ConfigApplyResult {
  const key = scopeKey(scope);
  const view = ensureDemoView(scope);
  const raw = ensureDemoRaw(scope, view);

  if (expectedHash !== raw.hash) {
    throw new Error(
      "O arquivo mudou fora do Deck. Recarregue o YAML antes de salvar.",
    );
  }

  const previous = { text: raw.text, exists: raw.exists };
  const hash = nextHash(key);
  raw.text = text;
  raw.exists = true;
  raw.hash = hash;
  view.hash = hash;

  const entry = makeJournalEntry(key, view, "raw", [], hash, null);
  demoRawUndo.set(entry.id, previous);
  ensureDemoJournal(key).push(entry);

  return { entry: clone(entry), view: clone(view) };
}

export function demoConfigHistory(scope: ConfigScope): JournalEntry[] {
  ensureDemoView(scope);
  return clone(ensureDemoJournal(scopeKey(scope)));
}

export function demoUndoConfig(scope: ConfigScope): ConfigApplyResult {
  const key = scopeKey(scope);
  const view = ensureDemoView(scope);
  const journal = ensureDemoJournal(key);
  const undone = new Set(
    journal
      .map((entry) => entry.undoes)
      .filter((id): id is string => typeof id === "string"),
  );
  const target = [...journal]
    .reverse()
    .find((entry) => entry.kind !== "undo" && !undone.has(entry.id));

  if (!target) {
    throw new Error("Não há alteração para desfazer na demonstração.");
  }

  const hash = nextHash(key);

  if (target.kind === "raw") {
    const previous = demoRawUndo.get(target.id);
    if (!previous) {
      throw new Error("A demonstração não guardou o YAML anterior.");
    }
    const raw = ensureDemoRaw(scope, view);
    raw.text = previous.text;
    raw.exists = previous.exists;
    raw.hash = hash;
  } else {
    const origin = localOrigin(scope);
    for (const change of [...target.changes].reverse()) {
      const entry = findEntry(view, change.section, change.key);
      if (entry) revertDemoChange(entry, change, origin);
    }
  }

  view.hash = hash;
  const entry = makeJournalEntry(
    key,
    view,
    "undo",
    [],
    hash,
    target.id,
  );
  journal.push(entry);

  return { entry: clone(entry), view: clone(view) };
}
