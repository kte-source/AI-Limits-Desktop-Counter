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
}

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
  refreshProvider: (id: string) => void;
  openConfig: () => void;
  openLog: () => void;
  reloadConfig: () => void;
  /** Right-click on the widget: the tray menu at the cursor. */
  showMenu: () => void;
  /** Opens settings at a provider's setup steps. */
  openProviderSetup: (id: string) => void;
  /** Opens a link from the provider file (`links`), by its key. */
  openProviderLink: (id: string, key: string) => void;
  /** Starts resizing the window from an edge or corner. */
  startResize: (direction: ResizeEdge) => void;
  desktopNote: string | null;
}
