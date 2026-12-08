import { useEffect } from "react";
import { Settings } from "./components/Settings";
import { Widget } from "./components/Widget";
import { en } from "./locale/en";
import { useModel } from "./useModel";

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
