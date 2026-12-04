export type GlyphFamily = "xbox" | "playstation" | "switch" | "generic" | "keyboard";
export type Route = "home" | "library" | "system" | "game";
export type Dir = "left" | "right" | "up" | "down";
export type GlyphButton =
  | "confirm"
  | "back"
  | "context"
  | "secondary"
  | "menu"
  | "view"
  | "lb"
  | "rb"
  | "lt"
  | "rt";

export interface Game {
  id: number;
  name: string;
  slug: string;
  runner: string | null;
  platform: string | null;
  year: number | null;
  directory: string | null;
  playtimeSeconds: number;
  lastPlayed: number | null;
  installed: boolean;
  installedAt: number | null;
  service: string | null;
  favorite: boolean;
  coverPath: string | null;
  bannerPath: string | null;
  configPath: string | null;
  coverVersion: number;
  bannerVersion: number;
}

export interface HomeData {
  continuePlaying: Game[];
  recent: Game[];
  installed: Game[];
  favorites: Game[];
  total: number;
  installedCount: number;
}

export interface GamepadStatus {
  connected: boolean;
  name: string | null;
  family: string | null;
}

export interface EnvironmentInfo {
  lutrisVersion: string | null;
  lutrisBinary: string | null;
  dataDir: string;
  configDir: string | null;
  dbPath: string;
  dbExists: boolean;
  gamesDir: string | null;
  runnersDir: string | null;
  coverartDir: string | null;
  bannersDir: string | null;
  flatpak: boolean;
  lutrisRunning: boolean;
  gameCount: number;
  gamepad: GamepadStatus;
}

export interface LaunchResponse {
  gameId: number;
  pid: number;
  logPath: string;
  scriptPath: string;
}

export interface SessionRecord {
  gameId: number;
  gameName: string;
  startedAt: number;
  endedAt: number;
  durationMs: number;
  exitCode: number | null;
  logPath: string | null;
}

export interface GamepadMessage {
  kind: "nav" | "button" | "connected" | "disconnected" | "unavailable" | "return";
  direction?: Dir;
  button?: string;
  name?: string;
  family?: GlyphFamily;
  vendor?: number;
  product?: number;
  reason?: string;
}

export interface GameRunningEvent {
  gameId: number;
  name: string;
  pid: number;
  logPath: string;
}

export interface GameExitedEvent {
  gameId: number;
  name: string;
  exitCode: number | null;
  durationMs: number;
  logPath: string;
  crashed: boolean;
  stopped: boolean;
}

export interface RunningInfo {
  gameId: number;
  name: string;
  pid: number;
}

export interface SessionStats {
  totalMs: number;
  count: number;
  last: SessionRecord | null;
}

export interface IgdbStatus {
  configured: boolean;
  source: string | null;
}

export interface ToastMessage {
  id: number;
  tone: "info" | "success" | "danger";
  title: string;
  detail?: string;
  action?: { label: string; onClick: () => void };
}
