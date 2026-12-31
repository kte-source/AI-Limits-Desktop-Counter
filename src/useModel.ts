import { useEffect, useMemo, useState } from "react";
import defaults from "../config/defaults/settings.json";
import forest from "../config/defaults/themes/forest.json";
import gold from "../config/defaults/themes/gold.json";
import claude from "../config/defaults/providers/claude-code.json";
import codex from "../config/defaults/providers/codex.json";
import antigravity from "../config/defaults/providers/antigravity.json";
import grok from "../config/defaults/providers/grok.json";
import { en as strings } from "./locale/en";
import demoFile from "../config/fixtures/demo.json";
import moneyFile from "../config/fixtures/money.json";
import errorFile from "../config/fixtures/error.json";
import nodataFile from "../config/fixtures/nodata.json";
import { en } from "./locale/en";
import type { BuildInfo, Model, ProviderSnapshot, Settings, Snapshot, Theme, UpdateInfo } from "./types";

const BUILTIN_THEMES: Theme[] = [
  { id: "reactor", name: "Reactor", tokens: [] },
  { id: "amber", name: "Amber", tokens: [] },
  { id: "aurora", name: "Aurora", tokens: [] },
  { id: "crimson", name: "Crimson", tokens: [] },
  { id: "graphite", name: "Graphite", tokens: [] },
];

const FIXTURES: Record<string, { asOf: string; providers: ProviderSnapshot[] }> = {
  demo: demoFile as { asOf: string; providers: ProviderSnapshot[] },
  money: moneyFile as { asOf: string; providers: ProviderSnapshot[] },
  error: errorFile as { asOf: string; providers: ProviderSnapshot[] },
  nodata: nodataFile as { asOf: string; providers: ProviderSnapshot[] },
};

const CATALOG = [claude, codex, antigravity, grok].map((provider) => ({
  id: provider.id,
  name: provider.name,
  tile: provider.tile,
  color: provider.color,
  reader: provider.reader,
  program: provider.command?.program,
  setup: provider.setup,
  links: ("links" in provider ? provider.links : {}) as Record<string, string>,
  supportsStartCounter: Boolean(
    "startCounterArgs" in provider &&
      Array.isArray(provider.startCounterArgs) &&
      provider.startCounterArgs.length > 0,
  ),
}));

function shippedSettings(): Settings {
  const copy = { ...defaults } as Settings & { $schema?: string };
  delete copy.$schema;
  return copy;
}

function themes(): Theme[] {
  const extras: Theme[] = [forest, gold].map((file) => ({
    id: file.id,
    name: file.name,
    tokens: Object.entries(file.tokens),
  }));
  return [...BUILTIN_THEMES, ...extras];
}

/**
 * `?update=1` previews the Update button, `?update=failed` its failed state. For Check now:
 * `none` (this is the newest build), `checking` and `check-failed`.
 */
function browserUpdate(param: string | null): UpdateInfo {
  const checkedAt = demoFile.asOf;
  if (!param) return { available: false, busy: false, checking: false };
  if (param === "none") return { available: false, busy: false, checking: false, checkedAt };
  if (param === "checking") return { available: false, busy: false, checking: true };
  if (param === "check-failed") {
    return { available: false, busy: false, checking: false, checkError: "GitHub answered 403 for /releases/latest" };
  }
  return {
    available: true,
    checking: false,
    checkedAt,
    label: "build-261211.0",
    kind: "release",
    busy: param === "busy",
    error: param === "failed" ? "download failed: connection reset" : null,
  };
}

/**
 * `?branch=dev` or `?branch=fix/example` previews the test-build badge; `?branch=main-source`
 * previews a local source build of `main`. Default is a `main` release build.
 */
function browserBuild(param: string | null, version: string): BuildInfo {
  if (!param || param === "main" || param === "release") {
    return { channel: "release", branch: "main" };
  }
  if (param === "main-source") {
    return { channel: "source", branch: "main", commit: "918173d" };
  }
  if (param === "unknown") {
    return { channel: "unknown" };
  }
  if (param === "dev") {
    return { channel: "source", branch: "dev", commit: "2feabf5", testLabel: `dev-${version}` };
  }
  return { channel: "source", branch: param, commit: "a1b2c3d", testLabel: param };
}

function browserSnapshot(
  settings: Settings,
  fixtureName: string | null,
  update: string | null,
  branch: string | null,
): Snapshot {
  const fixture = fixtureName ? FIXTURES[fixtureName] : settings.demo ? FIXTURES.demo : null;
  const providers = fixture
    ? settings.providers.flatMap((id) => fixture.providers.filter((provider) => provider.id === id))
    : settings.providers.flatMap((id) => {
        const known = CATALOG.find((provider) => provider.id === id);
        if (!known) return [];
        const empty: ProviderSnapshot = {
          id: known.id,
          name: known.name,
          tile: known.tile,
          color: known.color,
          windows: [],
          money: [],
          stale: false,
          installed: true,
        };
        return [empty];
      });
  const versionLabel = "261208.0";
  return {
    providers,
    catalog: CATALOG.map((provider) => ({
      id: provider.id,
      name: provider.name,
      tile: provider.tile,
      installed: true,
      reader: provider.reader,
      program: provider.program,
      setup: provider.setup,
      links: provider.links,
      supportsStartCounter: provider.supportsStartCounter,
    })),
    notices: [],
    settings,
    themes: themes(),
    bridge: { connected: false, others: [], readOnly: true },
    versionLabel,
    demo: Boolean(fixture),
    asOf: fixture?.asOf ?? new Date().toISOString(),
    source: fixture ? "demo" : "none",
    update: browserUpdate(update),
    build: browserBuild(branch, versionLabel),
  };
}

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function useModel(): Model {
  const desktop = isTauri();
  const browser = useBrowserModel(!desktop);
  const live = useDesktopModel(desktop);
  return desktop ? live : browser;
}

function useBrowserModel(active: boolean): Model {
  const initial = useMemo(() => {
    const params = new URLSearchParams(window.location.search);
    const settings = shippedSettings();
    const fixture = params.get("fixture");
    if (params.get("demo") === "1" || fixture) settings.demo = true;
    const layout = params.get("layout");
    const theme = params.get("theme");
    const motion = params.get("motion");
    if (layout === "compact" || layout === "minimal") settings.layout = layout;
    if (theme) settings.theme = theme;
    if (motion === "full" || motion === "calm" || motion === "off") settings.motion = motion;
    if (params.get("autoHeight") === "0") settings.window = { ...settings.window, autoHeight: false };
    if (params.get("header") === "0") settings.window = { ...settings.window, showHeader: false };
    // The shipped default is the strip above the taskbar; the preview shows the window
    // unless `bar` asks for the bar, so each look has its own URL.
    const bar = params.get("bar");
    settings.window =
      bar === "on-taskbar" || bar === "above-taskbar"
        ? { ...settings.window, taskbarDock: true, taskbarPlace: bar }
        : { ...settings.window, taskbarDock: false };
    const update = params.get("update");
    const branch = params.get("branch");
    return { settings, fixture: fixture ?? (settings.demo ? "demo" : null), update, branch };
  }, []);
  const [settings, setSettings] = useState<Settings>(initial.settings);
  const [refreshing, setRefreshing] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const fixtureName = initial.fixture && settings.demo ? initial.fixture : settings.demo ? "demo" : null;
  const snapshot = useMemo(
    () => (active ? browserSnapshot(settings, fixtureName, initial.update, initial.branch) : null),
    [active, settings, fixtureName, initial.update, initial.branch],
  );

  return {
    snapshot,
    error: null,
    refreshing,
    desktop: false,
    desktopNote: note,
    updateSettings: (next) => {
      if (!active) return;
      setSettings(next);
    },
    refresh: () => {
      if (!active) return;
      setRefreshing(true);
      window.setTimeout(() => setRefreshing(false), 400);
    },
    refreshProvider: () => {
      if (!active) return Promise.resolve();
      setRefreshing(true);
      return new Promise<void>((resolve) =>
        window.setTimeout(() => {
          setRefreshing(false);
          resolve();
        }, 400),
      );
    },
    applyUpdate: () => setNote("desktop"),
    checkUpdates: () => setNote("desktop"),
    openConfig: () => setNote("desktop"),
    openLog: () => setNote("desktop"),
    reloadConfig: () => setNote(null),
    showMenu: () => setNote("desktop"),
    openProviderSetup: (id) => {
      // The browser preview has no second window: open settings in this page.
      const params = new URLSearchParams(window.location.search);
      params.set("view", "settings");
      params.set("provider", id);
      if (settings.demo) params.set("demo", "1");
      window.location.search = params.toString();
    },
    openProviderLink: (id, key) => {
      const link = CATALOG.find((provider) => provider.id === id)?.links[key];
      if (link?.startsWith("https://")) window.open(link, "_blank", "noopener");
    },
    runProviderSetup: async () => strings.setupDesktopOnly,
    startResize: () => {},
    dragBar: () => {},
    // The browser cannot resize its window: the wanted height is left on the page for checks.
    fitHeight: (height) => {
      document.documentElement.dataset.fitHeight = String(height);
    },
    hideWidget: () => setNote("desktop"),
    actionError: null,
  };
}

/** How long the widget waits for the backend's first answer before it says so. */
const FIRST_SNAPSHOT_MS = 10_000;

function withTimeout<T>(promise: Promise<T>, ms: number): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = window.setTimeout(
      () => reject(new Error(en.noAnswer(Math.round(ms / 1000)))),
      ms,
    );
    promise.then(
      (value) => {
        window.clearTimeout(timer);
        resolve(value);
      },
      (err) => {
        window.clearTimeout(timer);
        reject(err);
      },
    );
  });
}

function useDesktopModel(active: boolean): Model {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    if (!active) return;
    let stop = false;
    let received = false;
    let unlisten = () => {};
    void (async () => {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const { listen } = await import("@tauri-apps/api/event");
        // Subscribe without waiting, so nothing here can hang without the timeout below.
        listen<Snapshot>("snapshot", (event) => {
          received = true;
          setSnapshot(event.payload);
          setError(null);
        }).then(
          (off) => {
            if (stop) off();
            else unlisten = off;
          },
          (err) => console.error("[widget] could not subscribe to snapshot events:", err),
        );
        const first = await withTimeout(invoke<Snapshot>("snapshot"), FIRST_SNAPSHOT_MS);
        if (!stop) setSnapshot(first);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        console.error("[widget] first snapshot failed:", err);
        // A snapshot event may already have arrived; then the widget has data and stays up.
        if (!stop && !received) setError(message);
      }
    })();
    return () => {
      stop = true;
      unlisten();
    };
  }, [active]);

  async function command(name: string, args?: Record<string, unknown>) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      const next = await invoke<Snapshot>(name, args);
      setSnapshot(next);
      setError(null);
      setNote(null);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      console.error(`[widget] ${name} failed:`, err);
      setError(message);
    }
  }

  /** Runs a command that returns nothing. A failure shows as a notice and goes to the console. */
  async function action(name: string, args?: Record<string, unknown>) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      await invoke(name, args);
      setActionError(null);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      console.error(`[widget] ${name} failed:`, err);
      setActionError(`${name}: ${message}`);
    }
  }

  return {
    snapshot: active ? snapshot : null,
    error: active ? error : null,
    actionError: active ? actionError : null,
    refreshing,
    desktop: true,
    desktopNote: note,
    updateSettings: (settings) => {
      if (!active) return;
      void command("save_settings", { settings });
    },
    refresh: () => {
      if (!active) return;
      setRefreshing(true);
      void command("refresh").finally(() => setRefreshing(false));
    },
    refreshProvider: (id) => {
      if (!active) return Promise.resolve();
      setRefreshing(true);
      return command("refresh_provider", { id }).finally(() => setRefreshing(false));
    },
    applyUpdate: () => {
      if (!active) return;
      void command("apply_update");
    },
    checkUpdates: () => {
      if (!active) return;
      void command("check_updates");
    },
    openConfig: () => {
      void command("open_config_folder");
    },
    openLog: () => {
      void command("open_log");
    },
    reloadConfig: () => {
      void command("reload_config");
    },
    showMenu: () => {
      void action("show_menu");
    },
    openProviderSetup: (id) => {
      void action("open_provider_setup", { id });
    },
    openProviderLink: (id, key) => {
      void action("open_provider_link", { id, key });
    },
    runProviderSetup: async (id, step) => {
      const { invoke } = await import("@tauri-apps/api/core");
      try {
        await invoke("run_provider_setup", { id, step });
        return null;
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        console.error(`[widget] run_provider_setup ${id} ${step} failed:`, err);
        return message;
      }
    },
    dragBar: (phase, dx) => {
      void action("drag_bar", { phase, dx });
    },
    fitHeight: (height) => {
      void action("fit_height", { height });
    },
    hideWidget: () => {
      void action("hide_widget");
    },
    startResize: (direction) => {
      void (async () => {
        try {
          const { getCurrentWindow } = await import("@tauri-apps/api/window");
          await getCurrentWindow().startResizeDragging(direction);
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          console.error("[widget] resize failed:", err);
          setActionError(`resize: ${message}`);
        }
      })();
    },
  };
}
