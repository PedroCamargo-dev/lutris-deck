import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { demoEnvironment, demoGames, demoHome } from "./demo";
import type {
  EnvironmentInfo,
  Game,
  HomeData,
  IgdbStatus,
  LaunchResponse,
  RunningInfo,
  SessionRecord,
  SessionStats,
} from "./types";

export const isDemo = !isTauri();

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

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

  async pickImage(): Promise<string | null> {
    if (isDemo) return null;
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "Imagens", extensions: ["jpg", "jpeg", "png", "webp"] }],
    });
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
