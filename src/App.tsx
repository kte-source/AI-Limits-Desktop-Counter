import { useEffect } from "react";
import { Settings } from "./components/Settings";
import { Widget } from "./components/Widget";
import { en } from "./locale/en";
import { useModel } from "./useModel";

const HEARTBEAT_MS = 10_000;

export function App() {
  const model = useModel();
  const view = new URLSearchParams(window.location.search).get("view") === "settings" ? "settings" : "widget";
  const settings = model.snapshot?.settings;
  const themes = model.snapshot?.themes ?? [];

  useEffect(() => {
    document.documentElement.dataset.browser = model.desktop ? "0" : "1";
  }, [model.desktop]);

  useEffect(() => {
    document.documentElement.dataset.view = view;
  }, [view]);

  // The widget tells the app it is alive, so a page WebView2 lost after display sleep is
  // reloaded (see the watchdog in the Rust shell).
  useEffect(() => {
    if (!model.desktop || view !== "widget") return;
    let stop = false;
    const beat = async () => {
      if (stop) return;
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("heartbeat");
      } catch (err) {
        console.error("[widget] heartbeat failed:", err);
      }
    };
    void beat();
    const timer = window.setInterval(() => void beat(), HEARTBEAT_MS);
    const onVisible = () => {
      if (document.visibilityState === "visible") void beat();
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      stop = true;
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [model.desktop, view]);

  useEffect(() => {
    if (!settings) return;
    document.documentElement.dataset.theme = settings.theme;
    document.documentElement.dataset.motion = settings.motion;
  }, [settings]);

  useEffect(() => {
    const css = themes
      .filter((theme) => theme.tokens.length > 0)
      .map((theme) => {
        const body = theme.tokens
          .filter(([, value]) => /^[#a-zA-Z0-9(),.%\s()-]{1,40}$/.test(value))
          .map(([key, value]) => `--${key}: ${value};`)
          .join("");
        return `[data-theme="${theme.id}"] { ${body} }`;
      })
      .join("\n");
    const node = document.createElement("style");
    node.dataset.themes = "extra";
    node.textContent = css;
    document.head.appendChild(node);
    return () => node.remove();
  }, [themes]);

  if (view === "settings") return <Settings model={model} strings={en} />;
  return <Widget model={model} strings={en} />;
}
