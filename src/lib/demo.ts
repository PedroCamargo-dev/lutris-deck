import type { EnvironmentInfo, Game, HomeData } from "./types";

/**
 * Dados sintéticos para rodar a UI no navegador (`pnpm dev` sem Tauri).
 * Nunca são usados no app real: `isDemo` só é true quando não há Tauri.
 * Os títulos são inventados de propósito e a UI mostra o selo "Demonstração".
 */
const now = Math.floor(Date.now() / 1000);
const day = 86_400;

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
    ...options,
  };
}

export const demoGames: Game[] = [
  game(1, "Ashen Vale", "wine", {
    playtimeSeconds: 30 * 3600 + 12 * 60,
    lastPlayed: now - 2 * day,
    favorite: true,
    year: 2022,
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

export const demoHome: HomeData = (() => {
  const installed = demoGames.filter((item) => item.installed);
  const continuePlaying = installed
    .filter((item) => (item.lastPlayed ?? 0) > 0)
    .sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0))
    .slice(0, 12);
  const recent = [...installed]
    .sort(
      (a, b) =>
        (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0) ||
        b.playtimeSeconds - a.playtimeSeconds,
    )
    .slice(0, 12);
  return {
    continuePlaying,
    recent,
    installed,
    favorites: installed.filter((item) => item.favorite),
    total: demoGames.length,
    installedCount: installed.length,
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
