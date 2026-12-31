import { useEffect, useRef, useState } from "react";
import { BranchBadge } from "./BranchBadge";
import { UpdateButton } from "./UpdateButton";
import type { Strings } from "../locale/en";
import { formatClock } from "../format";
import type { Model, ResizeEdge } from "../types";
import { Bar } from "./Bar";
import { ProviderCard } from "./ProviderCard";

/** Edges and corners with a resize handle; the ones that only move the far edge stay when the position is locked. */
const EDGES: { edge: ResizeEdge; className: string; keepsPosition: boolean }[] = [
  { edge: "North", className: "n", keepsPosition: false },
  { edge: "South", className: "s", keepsPosition: true },
  { edge: "West", className: "w", keepsPosition: false },
  { edge: "East", className: "e", keepsPosition: true },
  { edge: "NorthWest", className: "nw", keepsPosition: false },
  { edge: "NorthEast", className: "ne", keepsPosition: false },
  { edge: "SouthWest", className: "sw", keepsPosition: false },
  { edge: "SouthEast", className: "se", keepsPosition: true },
];

interface Props {
  model: Model;
  strings: Strings;
  preview?: boolean;
}

export function Widget({ model, strings, preview }: Props) {
  const snapshot = model.snapshot;
  const panel = useRef<HTMLElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const sent = useRef(0);
  const [width, setWidth] = useState(300);
  const autoHeight = Boolean(snapshot?.settings.window.autoHeight) && !snapshot?.settings.window.taskbarDock && !preview;
  const zoom = snapshot?.settings.window.scale ?? 1;

  useEffect(() => {
    const node = panel.current;
    if (!node) return;
    const measure = () => setWidth(node.clientWidth);
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, [snapshot]);

  // Fit height: the window is as tall as the panel's content, measured whenever it changes
  // (new rows, wrapping after a width change). The backend clamps it to the screen.
  const fitHeight = useRef(model.fitHeight);
  fitHeight.current = model.fitHeight;
  useEffect(() => {
    if (!autoHeight) {
      sent.current = 0;
      return;
    }
    const box = panel.current;
    const inner = content.current;
    if (!box || !inner) return;
    let frame = 0;
    const measure = () => {
      frame = 0;
      const style = getComputedStyle(box);
      const chrome =
        parseFloat(style.paddingTop) +
        parseFloat(style.paddingBottom) +
        parseFloat(style.borderTopWidth) +
        parseFloat(style.borderBottomWidth);
      // Rects are in window px (zoom included); computed padding is not.
      const outside = window.innerHeight - box.getBoundingClientRect().height;
      const wanted = Math.ceil(outside + chrome * zoom + inner.getBoundingClientRect().height);
      if (Math.abs(wanted - sent.current) <= 1) return;
      sent.current = wanted;
      fitHeight.current(wanted);
    };
    const schedule = () => {
      if (!frame) frame = window.requestAnimationFrame(measure);
    };
    const observer = new ResizeObserver(schedule);
    observer.observe(inner);
    observer.observe(box);
    schedule();
    return () => {
      observer.disconnect();
      if (frame) window.cancelAnimationFrame(frame);
    };
  }, [autoHeight, zoom, snapshot !== null]);

  if (model.error) {
    return (
      <div className="error-screen">
        <p className="issue">⚠ {strings.loadFailed}</p>
        <p>{model.error}</p>
      </div>
    );
  }
  if (!snapshot) return <p className="shell muted">{strings.loading}</p>;

  if (snapshot.settings.window.taskbarDock && !preview) {
    return <Bar model={model} snapshot={snapshot} strings={strings} />;
  }

  const narrow = width < 220;
  const layout = narrow ? "minimal" : snapshot.settings.layout === "minimal" ? "minimal" : "compact";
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

  const locked = snapshot.settings.window.lockPosition;
  // With Fit height on, only the side edges resize: the height is the content's.
  const handles = preview
    ? []
    : EDGES.filter((item) => (!locked || item.keepsPosition) && (!autoHeight || item.edge === "East" || item.edge === "West"));

  return (
    <div
      className="shell scale"
      style={{ ["--scale" as string]: String(snapshot.settings.window.scale), ["--glass" as string]: String(snapshot.settings.window.opacity) }}
      onContextMenu={
        preview
          ? undefined
          : (event) => {
              event.preventDefault();
              model.showMenu();
            }
      }
    >
      {handles.map((item) => (
        <div
          key={item.edge}
          className={`resize-handle ${item.className}`}
          aria-hidden="true"
          title={strings.resizeHandle}
          onMouseDown={(event) => {
            if (event.button !== 0) return;
            event.preventDefault();
            model.startResize(item.edge);
          }}
        />
      ))}
      <section
        ref={panel}
        className={`panel ${drag ? "drag" : ""}`}
        data-tauri-drag-region={drag ? "" : undefined}
        data-layout={layout}
        data-refreshing={model.refreshing ? "true" : "false"}
        data-narrow={narrow ? "true" : "false"}
        aria-label={strings.regionLabel}
      >
        <div ref={content} className="panel-content">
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
                <UpdateButton snapshot={snapshot} model={model} />
                <button className="icon-button" type="button" aria-label={strings.refresh} title={strings.refresh} onClick={model.refresh}>
                  <span className="spin">↻</span>
                </button>
                {preview ? null : (
                  <button
                    className="icon-button"
                    type="button"
                    aria-label={strings.dockBar}
                    title={strings.dockBar}
                    onClick={() =>
                      model.updateSettings({ ...snapshot.settings, window: { ...snapshot.settings.window, taskbarDock: true } })
                    }
                  >
                    <span aria-hidden="true">⇲</span>
                  </button>
                )}
                {preview ? null : (
                  <button className="icon-button" type="button" aria-label={strings.hideWidget} title={strings.hideWidget} onClick={model.hideWidget}>
                    <span aria-hidden="true">−</span>
                  </button>
                )}
              </div>
            </header>
          ) : null}
          {snapshot.notices.length > 0 || model.actionError ? (
            <div className="notice-list">
              {snapshot.notices.map((notice) => (
                <p key={notice} className="notice">⚠ {notice}</p>
              ))}
              {model.actionError && !preview ? <p className="notice">⚠ {model.actionError}</p> : null}
            </div>
          ) : null}
          {visible.length === 0 ? <p className="empty muted">{strings.noneVisible}</p> : null}
          <div className="stack">
            {visible.map((provider) => (
              <ProviderCard
                key={provider.id}
                provider={provider}
                layout={layout}
                threshold={snapshot.settings.lowThreshold}
                asOf={snapshot.asOf}
                strings={strings}
                onOpen={preview ? undefined : model.openProviderSetup}
              />
            ))}
          </div>
          {snapshot.build?.testLabel ? (
            <div className="widget-branch">
              <BranchBadge snapshot={snapshot} strings={strings} />
            </div>
          ) : null}
        </div>
      </section>
    </div>
  );
}
