import { useEffect, useMemo, useState } from "react";
import defaults from "../config/defaults/settings.json";
import forest from "../config/defaults/themes/forest.json";
import claude from "../config/defaults/providers/claude-code.json";
import codex from "../config/defaults/providers/codex.json";
import antigravity from "../config/defaults/providers/antigravity.json";
import grok from "../config/defaults/providers/grok.json";
import demoFile from "../config/fixtures/demo.json";
import moneyFile from "../config/fixtures/money.json";
import errorFile from "../config/fixtures/error.json";
import nodataFile from "../config/fixtures/nodata.json";
import type { Model, ProviderSnapshot, Settings, Snapshot, Theme } from "./types";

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
}));

function shippedSettings(): Settings {
  const copy = { ...defaults } as Settings & { $schema?: string };
  delete copy.$schema;
  return copy;
}

function themes(): Theme[] {
  const extra: Theme = {
    id: forest.id,
    name: forest.name,
    tokens: Object.entries(forest.tokens),
  };
  return [...BUILTIN_THEMES, extra];
}

function browserSnapshot(settings: Settings, fixtureName: string | null): Snapshot {
  const fixture = fixtureName ? FIXTURES[fixtureName] : settings.demo ? FIXTURES.demo : null;
  const providers = fixture
    ? settings.providers.flatMap((id) => fixture.providers.filter((provider) => provider.id === id))
    : settings.providers.flatMap((id) => {
        const known = CATALOG.find((provider) => provider.id === id);
        if (!known) return [];
        const empty: ProviderSnapshot = {
          ...known,
          windows: [],
          money: [],
          stale: false,
          installed: true,
        };
        return [empty];
      });
  return {
    providers,
    catalog: CATALOG.map((provider) => ({
      id: provider.id,
      name: provider.name,
      tile: provider.tile,
      installed: true,
    })),
    notices: [],
    settings,
    themes: themes(),
    bridge: { connected: false, others: [], readOnly: true },
    versionLabel: "261208.0",
    demo: Boolean(fixture),
    asOf: fixture?.asOf ?? new Date().toISOString(),
    source: fixture ? "demo" : "none",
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
    if (layout === "compact" || layout === "cards" || layout === "minimal") settings.layout = layout;
    if (theme) settings.theme = theme;
    if (motion === "full" || motion === "calm" || motion === "off") settings.motion = motion;
    return { settings, fixture: fixture ?? (settings.demo ? "demo" : null) };
  }, []);
  const [settings, setSettings] = useState<Settings>(initial.settings);
  const [refreshing, setRefreshing] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const fixtureName = initial.fixture && settings.demo ? initial.fixture : settings.demo ? "demo" : null;
  const snapshot = useMemo(
    () => (active ? browserSnapshot(settings, fixtureName) : null),
    [active, settings, fixtureName],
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
      if (!active) return;
      setRefreshing(true);
      window.setTimeout(() => setRefreshing(false), 400);
    },
    openConfig: () => setNote("desktop"),
    openLog: () => setNote("desktop"),
    reloadConfig: () => setNote(null),
  };
}

function useDesktopModel(active: boolean): Model {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    if (!active) return;
    let stop = false;
    let unlisten = () => {};
    void (async () => {
      const { invoke } = await import("@tauri-apps/api/core");
      const { listen } = await import("@tauri-apps/api/event");
      try {
        const first = await invoke<Snapshot>("snapshot");
        if (!stop) setSnapshot(first);
      } catch (err) {
        if (!stop) setError(err instanceof Error ? err.message : String(err));
      }
      unlisten = await listen<Snapshot>("snapshot", (event) => {
        setSnapshot(event.payload);
        setError(null);
      });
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
      setError(message);
    }
  }

  return {
    snapshot: active ? snapshot : null,
    error: active ? error : null,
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
      if (!active) return;
      setRefreshing(true);
      void command("refresh_provider", { id }).finally(() => setRefreshing(false));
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
  };
}
