export interface WindowReading {
  id: string;
  label: string;
  used: number;
  resetsAt?: string;
}

export interface MoneyReading {
  id: string;
  label: string;
  currency: string;
  spent?: number;
  limit?: number;
  balance?: number;
  resetsAt?: string;
}

export interface Issue {
  code: string;
  detail?: string;
}

export interface ProviderSnapshot {
  id: string;
  name: string;
  tile: string;
  color: string;
  plan?: string;
  updatedAt?: string;
  windows: WindowReading[];
  money: MoneyReading[];
  issue?: Issue;
  stale: boolean;
  installed: boolean;
}

export interface WindowSettings {
  alwaysOnTop: boolean;
  dock: "top-left" | "top-right" | "bottom-left" | "bottom-right" | "free";
  margin: number;
  lockPosition: boolean;
  scale: number;
  opacity: number;
  clickThrough: boolean;
  showHeader: boolean;
  /** The dock button: a one-line bar at the bottom of the screen. */
  taskbarDock: boolean;
  taskbarPlace: "on-taskbar" | "above-taskbar";
  /** The window's height follows its content; only the width is the user's. */
  autoHeight: boolean;
}

export interface RefreshSettings {
  enabled: boolean;
  intervalMinutes: number;
  onStart: boolean;
  startRetriesMinutes: number[];
}

export interface BridgeSettings {
  enabled: boolean;
  ports: number[];
  prefer: "stable" | "testing" | "any";
}

export interface StartCounterSettings {
  enabled: boolean;
  providers: string[];
}

export interface Settings {
  window: WindowSettings;
  refresh: RefreshSettings;
  layout: "compact" | "minimal";
  theme: string;
  motion: "full" | "calm" | "off";
  lowThreshold: number;
  startWithWindows: boolean;
  providers: string[];
  bridge: BridgeSettings;
  demo: boolean;
  /** Ask GitHub for a newer build; the Update button needs it. */
  checkUpdates: boolean;
  /** Login folder per provider id; a missing or empty entry keeps the CLI's default. */
  loginFolders: Record<string, string>;
  /** Opt-in: send a tiny message once when a 5-hour window is idle to start its timer. */
  startCounter: StartCounterSettings;
}

export interface Theme {
  id: string;
  name: string;
  tokens: [string, string][];
}

export interface BridgeInfo {
  connected: boolean;
  instance?: string;
  label?: string;
  port?: number;
  others: string[];
  readOnly: boolean;
}

export interface ProviderSetup {
  install?: string;
  login?: string;
  /** Run in a new terminal by the Install button. */
  installCommand?: { program: string; args?: string[] };
  /** The Log in button runs the provider's program with these arguments in a new terminal. */
  loginArgs?: string[];
  /** The environment variable that moves the CLI's login folder, and the CLI's default folder. */
  loginFolder?: { env: string; default: string };
}

export type SetupStep = "install" | "login";

export interface CatalogEntry {
  id: string;
  name: string;
  tile: string;
  installed: boolean;
  /** `builtin:<id>` or `command`. */
  reader: string;
  program?: string;
  setup?: ProviderSetup;
  links: Record<string, string>;
  /** Whether this provider has a command to auto-start an idle 5-hour counter. */
  supportsStartCounter?: boolean;
}

export interface BuildInfo {
  /** `release`, `source`, or `unknown`. */
  channel: "release" | "source" | "unknown" | string;
  /** Branch name (`main`, `dev`, or a test branch name), when known. */
  branch?: string | null;
  /** Short commit hash (7 characters) for source builds. */
  commit?: string | null;
  /** Short badge label for test builds (`dev-YYMMDD.X` on `dev`, or the branch name elsewhere). Absent on `main`. */
  testLabel?: string | null;
}

export interface Snapshot {
  providers: ProviderSnapshot[];
  catalog: CatalogEntry[];
  notices: string[];
  settings: Settings;
  themes: Theme[];
  bridge: BridgeInfo;
  versionLabel: string;
  demo: boolean;
  asOf: string;
  source: "demo" | "bridge" | "none" | string;
  update: UpdateInfo;
  build?: BuildInfo;
}

export interface UpdateInfo {
  /** A newer build is there: the Update button shows. */
  available: boolean;
  /** e.g. `build-261210.6` or `dev-261210.1 · 1a2b3c4`. */
  label?: string | null;
  /** `release` (download) or `source` (fetch and build). */
  kind?: "release" | "source" | null;
  busy: boolean;
  /** Why the last update failed. */
  error?: string | null;
  /** GitHub is being asked right now. */
  checking: boolean;
  /** When GitHub last answered. */
  checkedAt?: string | null;
  /** Why the last check failed. */
  checkError?: string | null;
}

export type ResizeEdge = "North" | "South" | "East" | "West" | "NorthEast" | "NorthWest" | "SouthEast" | "SouthWest";

export interface Model {
  snapshot: Snapshot | null;
  error: string | null;
  /** Last failed action (menu, link, resize); shown as a notice, full error in the console. */
  actionError: string | null;
  refreshing: boolean;
  desktop: boolean;
  updateSettings: (settings: Settings) => void;
  refresh: () => void;
  /** The Update button: installs the newer build the backend found. */
  applyUpdate: () => void;
  /** Check now: asks GitHub for a newer build at once. */
  checkUpdates: () => void;
  /** Resolves once the read is done (also when it failed). */
  refreshProvider: (id: string) => Promise<void>;
  openConfig: () => void;
  openLog: () => void;
  reloadConfig: () => void;
  /** Right-click on the widget: the tray menu at the cursor. */
  showMenu: () => void;
  /** Opens settings at a provider's setup steps. */
  openProviderSetup: (id: string) => void;
  /** Opens a link from the provider file (`links`), by its key. */
  openProviderLink: (id: string, key: string) => void;
  /** Install or Log in from a provider's setup panel: opens a terminal. Resolves to an error message, or null. */
  runProviderSetup: (id: string, step: SetupStep) => Promise<string | null>;
  /** Starts resizing the window from an edge or corner. */
  startResize: (direction: ResizeEdge) => void;
  /** Moves the docked bar sideways: `dx` is physical pixels since the drag started. */
  dragBar: (phase: "start" | "move" | "end", dx: number) => void;
  /** Sets the window's height to fit the content (CSS px of the page), when Fit height is on. */
  fitHeight: (height: number) => void;
  /** The minimize button: hides the widget; the tray icon brings it back. */
  hideWidget: () => void;
  desktopNote: string | null;
}
