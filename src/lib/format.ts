import { getLanguage, t } from "./i18n";
import type { Game } from "./types";

const runners: Record<string, string> = {
  wine: "Wine",
  linux: "Linux",
  pcsx2: "PCSX2",
  ppsspp: "PPSSPP",
  rpcs3: "RPCS3",
  shadps4: "shadPS4",
  dosbox: "DOSBox",
  scummvm: "ScummVM",
  libretro: "RetroArch",
  flatpak: "Flatpak",
};

const services: Record<string, string> = {
  "epic-games-store": "Epic Games",
  "ubisoft-connect": "Ubisoft Connect",
  steam: "Steam",
  gog: "GOG",
  "ea-app": "EA App",
  humble: "Humble",
  "itch-io": "itch.io",
};

export function formatPlaytime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return t("Nunca jogado");
  if (seconds < 60) return t("menos de 1 min");
  const totalMinutes = Math.round(seconds / 60);
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  if (hours > 0 && minutes > 0) return `${hours} h ${minutes} min`;
  if (hours > 0) return `${hours} h`;
  return `${minutes} min`;
}

export function formatLastPlayed(epoch: number | null | undefined): string {
  if (!epoch) return t("Nunca jogado");
  const diff = Date.now() / 1000 - epoch;
  if (diff < 0) return t("Agora");
  if (diff < 60) return t("Agora");
  const locale = getLanguage() === "en-US" ? "en-US" : "pt-BR";
  const relative = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  if (diff < 3600) return capitalise(relative.format(-Math.round(diff / 60), "minute"));
  if (diff < 86_400) return capitalise(relative.format(-Math.round(diff / 3600), "hour"));
  if (diff < 86_400 * 30) return capitalise(relative.format(-Math.round(diff / 86_400), "day"));
  if (diff < 86_400 * 365)
    return capitalise(relative.format(-Math.round(diff / (86_400 * 30)), "month"));
  return capitalise(relative.format(-Math.round(diff / (86_400 * 365)), "year"));
}

export function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.round(ms / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) return `${hours} h ${String(minutes).padStart(2, "0")} min`;
  if (minutes > 0) return `${minutes} min ${String(seconds).padStart(2, "0")} s`;
  return `${seconds} s`;
}

export function runnerName(runner: string | null | undefined): string | null {
  if (!runner) return null;
  return runners[runner] ?? runner;
}

export function runnerLabel(game: Game): string {
  if (game.service) return services[game.service] ?? t("Serviço");
  if (game.runner) return runnerName(game.runner) ?? game.runner;
  return t("Sem runner");
}

export function serviceLabel(service: string | null | undefined): string | null {
  if (!service) return null;
  return services[service] ?? service;
}

export function serviceKey(game: Game): string | null {
  if (game.service) return game.service;
  const known = [
    "epic-games-store",
    "ubisoft-connect",
    "steam",
    "gog",
    "ea-app",
    "humble",
    "itch-io",
  ];
  return known.find((key) => game.slug.startsWith(key)) ?? null;
}

export function platformLabel(game: Game): string | null {
  if (game.platform) return game.platform;
  if (game.service) return services[game.service] ?? t("Serviço");
  return null;
}

export function gameMeta(game: Game): string[] {
  const parts: string[] = [];
  parts.push(runnerLabel(game));
  const platform = platformLabel(game);
  if (platform && platform !== runnerLabel(game)) parts.push(platform);
  if (game.year) parts.push(String(game.year));
  if (game.installed && game.playtimeSeconds > 0) parts.push(formatPlaytime(game.playtimeSeconds));
  return parts;
}

function capitalise(value: string): string {
  return value.charAt(0).toUpperCase() + value.slice(1);
}
