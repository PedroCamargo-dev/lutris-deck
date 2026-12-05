export type GlyphFamily = "xbox" | "playstation" | "switch" | "generic" | "keyboard";
export type Route = "home" | "library" | "system" | "game" | "settings" | "add";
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

/** Botões físicos remapeáveis. O Guide (Mode) é fixo e não entra no mapa. */
export type PhysicalButton =
  | "south"
  | "east"
  | "north"
  | "west"
  | "start"
  | "select"
  | "lb"
  | "rb"
  | "lt"
  | "rt";

/** Ação normalizada da UI → botão físico que a dispara. */
export interface ControllerMap {
  confirm: PhysicalButton;
  back: PhysicalButton;
  context: PhysicalButton;
  secondary: PhysicalButton;
  menu: PhysicalButton;
  view: PhysicalButton;
  lb: PhysicalButton;
  rb: PhysicalButton;
  lt: PhysicalButton;
  rt: PhysicalButton;
}

export interface BehaviorSettings {
  confirmDestructive: boolean;
  reduceMotion: boolean;
}

export interface DeckSettings {
  version: number;
  controller: ControllerMap;
  behavior: BehaviorSettings;
}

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
  physical?: PhysicalButton;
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

/** Escopo de configuração que a UI pode abrir. */
export type ConfigScope =
  | { kind: "system" }
  | { kind: "runner"; runner: string }
  | { kind: "game"; gameId: number };

/** Camada de onde veio o valor efetivo. */
export type Origin = "game" | "runner" | "system" | "default" | "unset";

/** Uma opção de escolha vinda do schema do runner. */
export interface Choice {
  value: unknown;
  label: string;
}

/** Definição de uma opção, extraída do schema (`gog.yml`, `wine.yml`...). */
export interface OptionDef {
  section: string;
  option: string;
  kind: string;
  label: string;
  help: string;
  group: string;
  default: unknown;
  choices: Choice[] | null;
  advanced: boolean;
  dynamicDefault: boolean;
  dynamicChoices: boolean;
}

/** Definição + valor efetivo + proveniência de uma opção. */
export interface ConfigEntry {
  section: string;
  option: string;
  kind: string;
  label: string;
  help: string;
  group: string;
  advanced: boolean;
  effective: unknown;
  origin: Origin;
  local: unknown;
  overridden: boolean;
  effectiveOrigins: Record<string, Origin> | null;
  choices: Choice[] | null;
  dynamicDefault: boolean;
  dynamicChoices: boolean;
}

/** Entradas agrupadas na ordem em que o schema as apresenta. */
export interface ConfigGroup {
  name: string;
  entries: ConfigEntry[];
}

/** Visão completa de um alvo de configuração. */
export interface ConfigView {
  scope: ConfigScope;
  targetPath: string;
  runner: string | null;
  exists: boolean;
  hash: string;
  degraded: boolean;
  note: string | null;
  groups: ConfigGroup[];
}

/** Mudança pedida pela UI (antes da aplicação no YAML). */
export interface ConfigChange {
  section: string;
  key: string;
  subkey: string | null;
  value: unknown;
  remove: boolean;
}

/** Mudança registrada no journal, com valor anterior e posterior. */
export interface JournalChange {
  section: string;
  key: string;
  subkey: string | null;
  before: unknown;
  after: unknown;
  remove: boolean;
}

/** Entrada do journal de escritas, usada para desfazer. */
export interface JournalEntry {
  id: string;
  at: number;
  scope: string;
  targetPath: string;
  kind: string;
  changes: JournalChange[];
  backup: string | null;
  created: boolean;
  resultHash: string;
  undoes: string | null;
}

/** Conteúdo cru de um YAML, para o editor avançado. */
export interface RawConfig {
  path: string;
  exists: boolean;
  hash: string;
  text: string;
}

/** Catálogo de opções do Lutris (system + runners). */
export interface SchemaResponse {
  schemaVersion: number;
  lutrisVersion: string | null;
  generatedAt: number;
  degraded: boolean;
  reason: string | null;
  system: OptionDef[];
  systemDefaults: Record<string, unknown>;
  systemDefaultsByRunner: Record<string, Record<string, unknown>>;
  runners: RunnerSchema[];
}

export interface RunnerSchema {
  slug: string;
  label: string;
  game: OptionDef[];
  runner: OptionDef[];
  error: string | null;
}

/** Resultado de uma escrita: entrada do journal e a view já recalculada. */
export interface ConfigApplyResult {
  entry: JournalEntry;
  view: ConfigView;
}

/** Resultado da busca de instaladores no site do Lutris. */
export interface LutrisSearchResult {
  name: string;
  slug: string;
  year: number | null;
  platforms: string[];
  coverUrl: string | null;
}

/** Entrada do formulário de instalador Windows. */
export interface WindowsInstallerInput {
  name: string;
  slug?: string | null;
  preset: string;
  locale: string;
}

/** Entrada do formulário “Adicionar jogo instalado localmente”. */
export interface NewGameInput {
  name: string;
  runner: "wine" | "linux";
  executable: string;
  directory: string;
  args?: string | null;
  prefix?: string | null;
  year?: number | null;
}

/** Resultado de importar uma pasta de ROMs. */
export interface RomImportResult {
  file: string;
  name: string | null;
  platform: string | null;
  id: number | null;
  error: string | null;
}
