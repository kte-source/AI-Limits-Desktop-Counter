import { useEffect, useRef, useState } from "react";
import type { Strings } from "../locale/en";
import { formatClock } from "../format";
import type { Model } from "../types";
import { ProviderCard } from "./ProviderCard";

interface Props {
  model: Model;
  strings: Strings;
  preview?: boolean;
}

export function Widget({ model, strings, preview }: Props) {
  const snapshot = model.snapshot;
  const panel = useRef<HTMLElement>(null);
  const [width, setWidth] = useState(300);

  useEffect(() => {
    const node = panel.current;
    if (!node) return;
    const measure = () => setWidth(node.clientWidth);
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, [snapshot]);

  if (model.error) {
    return (
      <div className="error-screen">
        <p className="issue">⚠ {strings.loadFailed}</p>
        <p>{model.error}</p>
      </div>
    );
  }
  if (!snapshot) return <p className="shell muted">{strings.loading}</p>;

  const narrow = width < 220;
  const layout = narrow ? "minimal" : snapshot.settings.layout;
  const wide = layout === "cards" && width >= 720;
  const visible = snapshot.providers.filter((provider) => provider.installed);
  const drag = !preview && snapshot.settings.window.showHeader && !snapshot.settings.window.lockPosition;
  const showHeader = snapshot.settings.window.showHeader || preview;
  const clock = formatClock(snapshot.asOf);
  const bridgeLabel = snapshot.bridge.label;
  const status = snapshot.demo
    ? `${strings.demo} · ${clock}`
    : snapshot.bridge.connected
      ? `${bridgeLabel ?? strings.synced("AgenticOS")}${snapshot.bridge.readOnly ? ` · ${strings.readOnly}` : ""} · ${clock}`
      : clock;

  return (
    <div className="shell scale" style={{ ["--scale" as string]: String(snapshot.settings.window.scale), ["--glass" as string]: String(snapshot.settings.window.opacity) }}>
      <section
        ref={panel}
        className={`panel ${drag ? "drag" : ""}`}
        data-tauri-drag-region={drag ? "" : undefined}
        data-layout={layout}
        data-refreshing={model.refreshing ? "true" : "false"}
        data-narrow={narrow ? "true" : "false"}
        aria-label={strings.regionLabel}
      >
        {showHeader ? (
          <header className="header" data-tauri-drag-region={drag ? "" : undefined}>
            <div className="header-text">
              <span className="kicker">{status}</span>
              {snapshot.demo && snapshot.bridge.connected ? <span className="muted foot">{strings.bridgePaused}</span> : null}
              {!snapshot.demo && snapshot.settings.bridge.enabled && !snapshot.bridge.connected ? (
                <span className="muted foot">{strings.bridgeOff}</span>
              ) : null}
            </div>
            <div className="header-actions">
              <button className="icon-button" type="button" aria-label={strings.refresh} onClick={model.refresh}>
                <span className="spin">↻</span>
              </button>
            </div>
          </header>
        ) : null}
        {snapshot.notices.length > 0 ? (
          <div className="notice-list">
            {snapshot.notices.map((notice) => (
              <p key={notice} className="notice">⚠ {notice}</p>
            ))}
          </div>
        ) : null}
        {visible.length === 0 ? <p className="empty muted">{strings.noneVisible}</p> : null}
        <div className={wide ? "layout-cards wide" : "stack"}>
          {visible.map((provider) => (
            <ProviderCard
              key={provider.id}
              provider={provider}
              layout={layout}
              threshold={snapshot.settings.lowThreshold}
              asOf={snapshot.asOf}
              strings={strings}
              onRefresh={layout === "cards" ? model.refreshProvider : undefined}
            />
          ))}
        </div>
      </section>
    </div>
  );
}
