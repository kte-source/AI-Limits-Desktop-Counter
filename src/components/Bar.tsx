import { useEffect, useRef, useState, type CSSProperties, type PointerEvent } from "react";
import { BranchBadge } from "./BranchBadge";
import { UpdateButton } from "./UpdateButton";
import type { Strings } from "../locale/en";
import { formatMoney, groupInitials, groupWindows, isLow, issueText, leftPercent, moneyLeft, resetMs, resetSoon, resetsIn, shortDuration } from "../format";
import type { Model, ProviderSnapshot, Snapshot, WindowReading } from "../types";

interface Props {
  model: Model;
  snapshot: Snapshot;
  strings: Strings;
  preview?: boolean;
}

/**
 * The docked widget: every provider on one line, at the bottom of the screen (over the
 * taskbar's empty part or just above it). Dragging moves it sideways only; its ends resize.
 */
export function Bar({ model, snapshot, strings, preview }: Props) {
  const drag = useRef<{ x: number; frame: number; dx: number } | null>(null);
  const settings = snapshot.settings;
  const visible = snapshot.providers.filter((provider) => provider.installed);
  const locked = settings.window.lockPosition;
  const notices = [...snapshot.notices, ...(model.actionError && !preview ? [model.actionError] : [])];
  const place = settings.window.taskbarPlace;
  const line = useRef<HTMLDivElement>(null);
  const actions = useRef<HTMLDivElement>(null);
  const [overflow, setOverflow] = useState(false);
  const [side, setSide] = useState(0);

  // The strip above the taskbar centers its line on the screen, so the column left of it
  // is kept as wide as the buttons on the right.
  useEffect(() => {
    const node = actions.current;
    if (!node) return;
    const measure = () => setSide(Math.ceil(node.getBoundingClientRect().width));
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, [snapshot]);

  // A bar too short for every provider fades out at its end, so a cut-off row is visible;
  // the mouse wheel scrolls it.
  useEffect(() => {
    const node = line.current;
    if (!node) return;
    const measure = () => setOverflow(node.scrollWidth > node.clientWidth + 1);
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, [snapshot]);

  const onPointerDown = (event: PointerEvent<HTMLElement>) => {
    if (preview || locked || event.button !== 0) return;
    if ((event.target as HTMLElement).closest("button")) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { x: event.screenX, frame: 0, dx: 0 };
    model.dragBar("start", 0);
  };
  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    const state = drag.current;
    if (!state) return;
    state.dx = (event.screenX - state.x) * window.devicePixelRatio;
    if (state.frame) return;
    state.frame = window.requestAnimationFrame(() => {
      state.frame = 0;
      model.dragBar("move", state.dx);
    });
  };
  const onPointerUp = (event: PointerEvent<HTMLElement>) => {
    const state = drag.current;
    if (!state) return;
    drag.current = null;
    if (state.frame) window.cancelAnimationFrame(state.frame);
    state.dx = (event.screenX - state.x) * window.devicePixelRatio;
    model.dragBar("end", state.dx);
  };

  return (
    <div
      className="shell bar-shell"
      data-place={place}
      style={{ ["--glass" as string]: String(settings.window.opacity), ["--bar-side" as string]: `${side}px` }}
      onContextMenu={
        preview
          ? undefined
          : (event) => {
              event.preventDefault();
              model.showMenu();
            }
      }
    >
      {preview ? null : (
        <>
          {locked ? null : (
            <div className="resize-handle bar-w" aria-hidden="true" title={strings.resizeHandle} onMouseDown={(event) => resize(event, model, "West")} />
          )}
          <div className="resize-handle bar-e" aria-hidden="true" title={strings.resizeHandle} onMouseDown={(event) => resize(event, model, "East")} />
        </>
      )}
      <section
        className={`panel bar ${locked || preview ? "" : "drag"}`}
        data-refreshing={model.refreshing ? "true" : "false"}
        aria-label={strings.regionLabel}
        title={locked || preview ? undefined : strings.barDrag}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
      >
        <BranchBadge snapshot={snapshot} strings={strings} className="bar-branch" />
        <div
          ref={line}
          className="bar-line"
          data-overflow={overflow ? "true" : "false"}
          onWheel={(event) => {
            if (line.current) line.current.scrollLeft += event.deltaY + event.deltaX;
          }}
        >
          {snapshot.demo ? <span className="kicker bar-demo">{strings.demo}</span> : null}
          {visible.length === 0 ? <span className="muted foot">{strings.noneVisible}</span> : null}
          {visible.map((provider) => (
            <BarProvider
              key={provider.id}
              provider={provider}
              threshold={settings.lowThreshold}
              asOf={snapshot.asOf}
              strings={strings}
              onOpen={preview ? undefined : model.openProviderSetup}
            />
          ))}
        </div>
        <div ref={actions} className="bar-actions">
          {notices.length > 0 ? (
            <span className="issue bar-notice" title={notices.join("\n")} aria-label={notices.join(". ")}>
              ⚠ {strings.barNotices(notices.length)}
            </span>
          ) : null}
          <UpdateButton snapshot={snapshot} model={model} />
          <button className="icon-button" type="button" aria-label={strings.refresh} title={strings.refresh} onClick={model.refresh}>
            <span className="spin">↻</span>
          </button>
          <button
            className="icon-button"
            type="button"
            aria-label={strings.undockBar}
            title={strings.undockBar}
            onClick={() => model.updateSettings({ ...settings, window: { ...settings.window, taskbarDock: false } })}
          >
            <span aria-hidden="true">⇱</span>
          </button>
          <button className="icon-button" type="button" aria-label={strings.hideWidget} title={strings.hideWidget} onClick={model.hideWidget}>
            <span aria-hidden="true">−</span>
          </button>
        </div>
      </section>
    </div>
  );
}

function resize(event: React.MouseEvent, model: Model, edge: "East" | "West") {
  if (event.button !== 0) return;
  event.preventDefault();
  model.startResize(edge);
}

interface ProviderProps {
  provider: ProviderSnapshot;
  threshold: number;
  asOf: string;
  strings: Strings;
  onOpen?: (id: string) => void;
}

function BarProvider({ provider, threshold, asOf, strings, onOpen }: ProviderProps) {
  const style = { "--flow-rgb": provider.color } as CSSProperties;
  const issue = provider.issue ? issueText(provider.issue, strings) : null;
  const groups = groupWindows(provider.windows, strings);
  const tile = <span className="tile">{provider.tile}</span>;
  return (
    <span className="bar-provider" data-provider={provider.id} style={style} aria-label={provider.name}>
      {onOpen ? (
        <button
          type="button"
          className="identity link"
          title={`${provider.name} · ${strings.openSetup(provider.name)}`}
          aria-label={strings.openSetup(provider.name)}
          onClick={() => onOpen(provider.id)}
        >
          {tile}
        </button>
      ) : (
        <span className="identity" title={provider.name}>
          {tile}
        </span>
      )}
      {issue ? (
        <span className="issue" data-issue={provider.issue?.code} title={issue}>
          ⚠ {issue}
        </span>
      ) : null}
      {provider.windows.length === 0 && provider.money.length === 0 && !issue ? <span className="muted foot">{strings.noData}</span> : null}
      {groups.main.length > 0 || provider.money.length > 0 ? (
        <span className="bar-windows">
          {groups.main.map(({ window, label }) => (
            <BarWindow key={window.id} provider={provider} window={window} label={label} threshold={threshold} asOf={asOf} strings={strings} />
          ))}
          {provider.money.map((row) => {
            const left = moneyLeft(row);
            return left == null ? null : (
              <span key={row.id} className="bar-window" data-money={row.id} title={`${provider.name} · ${row.label}`}>
                <span className="window-label">{row.label}</span>
                <span className="figure">{formatMoney(left, row.currency)}</span>
                <span />
              </span>
            );
          })}
        </span>
      ) : null}
      {/* A model group is a block of its own, its windows named with the group's initials. */}
      {groups.groups.map((group) => (
        <span className="bar-windows" key={group.name} data-group={group.name} title={group.name}>
          {group.windows.map(({ window, label }) => (
            <BarWindow
              key={window.id}
              provider={provider}
              window={window}
              label={[groupInitials(group.name), label].filter(Boolean).join(" ")}
              threshold={threshold}
              asOf={asOf}
              strings={strings}
            />
          ))}
        </span>
      ))}
    </span>
  );
}

function BarWindow({
  provider,
  window,
  label,
  threshold,
  asOf,
  strings,
}: {
  provider: ProviderSnapshot;
  window: WindowReading;
  label: string;
  threshold: number;
  asOf: string;
  strings: Strings;
}) {
  const left = leftPercent(window.used);
  const low = isLow(window.used, threshold);
  const reset = resetsIn(window.resetsAt, asOf, strings);
  const ms = resetMs(window.resetsAt, asOf);
  const soon = resetSoon(window.label, ms, strings);
  return (
    <span
      className="bar-window"
      data-window={window.id}
      data-soon={soon ? "true" : "false"}
      title={reset ? `${provider.name} · ${window.label} · ${reset}` : `${provider.name} · ${window.label}`}
      aria-label={strings.percentLeft(left, window.label)}
    >
      <span className="window-label">{label}</span>
      <span className={low ? "figure running" : "figure"}>{left}%</span>
      <span className="bar-meter">
        {ms == null ? null : <em className="bar-reset">{shortDuration(ms)}</em>}
        <span className="plasma">
          <span style={{ width: `${left}%` }} />
        </span>
      </span>
    </span>
  );
}
