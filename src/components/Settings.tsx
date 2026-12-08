import { useEffect, useState } from "react";
import type { Strings } from "../locale/en";
import type { Model, Settings as SettingsData } from "../types";
import { Widget } from "./Widget";

const INTERVALS = [5, 10, 15, 30, 60, 120];

interface Props {
  model: Model;
  strings: Strings;
}

export function Settings({ model, strings }: Props) {
  const snapshot = model.snapshot;
  const [portsText, setPortsText] = useState("");
  const [portsError, setPortsError] = useState<string | null>(null);
  const portsKey = snapshot?.settings.bridge.ports.join(",") ?? "";

  useEffect(() => {
    setPortsText(portsKey);
  }, [portsKey]);

  if (model.error && !snapshot) {
    return (
      <div className="error-screen">
        <p className="issue">⚠ {strings.loadFailed}</p>
        <p>{model.error}</p>
      </div>
    );
  }
  if (!snapshot) return <p className="settings-page muted">{strings.loading}</p>;

  const settings = snapshot.settings;
  const update = (next: SettingsData) => model.updateSettings(next);
  const themes = snapshot.themes;

  function commitPorts(text: string) {
    const ports = text
      .split(",")
      .map((part) => part.trim())
      .filter((part) => part.length > 0)
      .map((part) => Number(part));
    const ok =
      ports.length >= 1 &&
      ports.length <= 8 &&
      ports.every((port) => Number.isInteger(port) && port >= 1 && port <= 65535);
    if (!ok) {
      setPortsError(strings.portsInvalid);
      return;
    }
    setPortsError(null);
    update({ ...settings, bridge: { ...settings.bridge, ports } });
  }

  return (
    <div className="settings-page">
      <h1 className="name">{strings.settingsTitle}</h1>
      <section className="group">
        <h2 className="section-label">{strings.preview}</h2>
        <div className="preview-wrap">
          <div className="preview">
            <Widget model={model} strings={strings} preview />
          </div>
        </div>
      </section>

      {snapshot.notices.length > 0 ? (
        <section className="group">
          <h2 className="section-label">{strings.notices}</h2>
          {snapshot.notices.map((notice) => (
            <p key={notice} className="notice">⚠ {notice}</p>
          ))}
        </section>
      ) : null}
      {model.error ? <p className="notice">⚠ {model.error}</p> : null}

      <section className="group">
        <h2 className="section-label">{strings.appearance}</h2>
        <label className="check">
          <input type="checkbox" checked={settings.demo} onChange={(event) => update({ ...settings, demo: event.target.checked })} />
          <span>
            {strings.demoToggle}
            <span className="help muted foot"> {strings.demoNote}</span>
          </span>
        </label>
        <div className="row">
          <span>{strings.layout}</span>
          <div className="choices">
            {(["compact", "cards", "minimal"] as const).map((layout) => (
              <button
                key={layout}
                type="button"
                className="choice"
                aria-pressed={settings.layout === layout}
                onClick={() => update({ ...settings, layout })}
              >
                {layout === "compact" ? strings.layoutCompact : layout === "cards" ? strings.layoutCards : strings.layoutMinimal}
              </button>
            ))}
          </div>
        </div>
        <div className="row">
          <span>{strings.theme}</span>
          <div className="choices">
            {themes.map((theme) => (
              <button
                key={theme.id}
                type="button"
                className="choice"
                aria-pressed={settings.theme === theme.id}
                onClick={() => update({ ...settings, theme: theme.id })}
              >
                {theme.name}
              </button>
            ))}
          </div>
        </div>
        <div className="row">
          <span>{strings.motion}</span>
          <div className="choices">
            {(["full", "calm", "off"] as const).map((motion) => (
              <button
                key={motion}
                type="button"
                className="choice"
                aria-pressed={settings.motion === motion}
                onClick={() => update({ ...settings, motion })}
              >
                {motion === "full" ? strings.motionFull : motion === "calm" ? strings.motionCalm : strings.motionOff}
              </button>
            ))}
          </div>
        </div>
        <label className="row">
          <span>{strings.opacity}</span>
          <input
            className="field"
            type="range"
            min={0.4}
            max={1}
            step={0.05}
            value={settings.window.opacity}
            aria-label={strings.opacity}
            onChange={(event) =>
              update({ ...settings, window: { ...settings.window, opacity: Number(event.target.value) } })
            }
          />
        </label>
        <label className="row">
          <span>{strings.scale}</span>
          <input
            className="field"
            type="range"
            min={0.75}
            max={2}
            step={0.05}
            value={settings.window.scale}
            aria-label={strings.scale}
            onChange={(event) =>
              update({ ...settings, window: { ...settings.window, scale: Number(event.target.value) } })
            }
          />
        </label>
        <label className="row">
          <span>{strings.lowThreshold}</span>
          <input
            className="field"
            type="number"
            min={0}
            max={100}
            value={Math.round(settings.lowThreshold * 100)}
            aria-label={strings.lowThreshold}
            onChange={(event) => update({ ...settings, lowThreshold: Number(event.target.value) / 100 })}
          />
        </label>
      </section>

      <section className="group">
        <h2 className="section-label">{strings.windowSection}</h2>
        <div className="row">
          <span>{strings.dock}</span>
          <select
            className="field"
            aria-label={strings.dock}
            value={settings.window.dock}
            onChange={(event) =>
              update({
                ...settings,
                window: { ...settings.window, dock: event.target.value as SettingsData["window"]["dock"] },
              })
            }
          >
            <option value="top-left">{strings.dockTopLeft}</option>
            <option value="top-right">{strings.dockTopRight}</option>
            <option value="bottom-left">{strings.dockBottomLeft}</option>
            <option value="bottom-right">{strings.dockBottomRight}</option>
            <option value="free">{strings.dockFree}</option>
          </select>
        </div>
        <label className="row">
          <span>{strings.margin}</span>
          <input
            className="field"
            type="number"
            min={0}
            max={200}
            value={settings.window.margin}
            aria-label={strings.margin}
            onChange={(event) =>
              update({ ...settings, window: { ...settings.window, margin: Number(event.target.value) } })
            }
          />
        </label>
        <Toggle label={strings.alwaysOnTop} checked={settings.window.alwaysOnTop} onChange={(alwaysOnTop) => update({ ...settings, window: { ...settings.window, alwaysOnTop } })} />
        <Toggle label={strings.lockPosition} checked={settings.window.lockPosition} onChange={(lockPosition) => update({ ...settings, window: { ...settings.window, lockPosition } })} />
        <Toggle label={strings.clickThrough} checked={settings.window.clickThrough} onChange={(clickThrough) => update({ ...settings, window: { ...settings.window, clickThrough } })} />
        <p className="help muted foot">{strings.clickThroughNote}</p>
        <Toggle label={strings.showHeader} checked={settings.window.showHeader} onChange={(showHeader) => update({ ...settings, window: { ...settings.window, showHeader } })} />
        <Toggle label={strings.startWithWindows} checked={settings.startWithWindows} onChange={(startWithWindows) => update({ ...settings, startWithWindows })} />
        <p className="help muted foot">{strings.startWithWindowsNote}</p>
      </section>

      <section className="group">
        <h2 className="section-label">{strings.refreshSection}</h2>
        <Toggle label={strings.refreshEnabled} checked={settings.refresh.enabled} onChange={(enabled) => update({ ...settings, refresh: { ...settings.refresh, enabled } })} />
        <Toggle label={strings.refreshOnStart} checked={settings.refresh.onStart} onChange={(onStart) => update({ ...settings, refresh: { ...settings.refresh, onStart } })} />
        <label className="row">
          <span>{strings.interval}</span>
          <select
            className="field"
            aria-label={strings.interval}
            value={INTERVALS.includes(settings.refresh.intervalMinutes) ? String(settings.refresh.intervalMinutes) : "custom"}
            onChange={(event) => {
              if (event.target.value === "custom") {
                update({ ...settings, refresh: { ...settings.refresh, intervalMinutes: 45 } });
                return;
              }
              update({ ...settings, refresh: { ...settings.refresh, intervalMinutes: Number(event.target.value) } });
            }}
          >
            {INTERVALS.map((minutes) => (
              <option key={minutes} value={minutes}>
                {minutes} {strings.minutes}
              </option>
            ))}
            <option value="custom">{strings.custom}</option>
          </select>
        </label>
        {!INTERVALS.includes(settings.refresh.intervalMinutes) ? (
          <label className="row">
            <span>{strings.custom}</span>
            <input
              className="field"
              type="number"
              min={1}
              max={1440}
              value={settings.refresh.intervalMinutes}
              aria-label={strings.custom}
              onChange={(event) =>
                update({ ...settings, refresh: { ...settings.refresh, intervalMinutes: Number(event.target.value) } })
              }
            />
          </label>
        ) : null}
      </section>

      <section className="group">
        <h2 className="section-label">{strings.bridgeSection}</h2>
        <p className="help muted foot">{strings.bridgeHelp}</p>
        <Toggle
          label={strings.bridgeEnabled}
          checked={settings.bridge.enabled}
          onChange={(enabled) => update({ ...settings, bridge: { ...settings.bridge, enabled } })}
        />
        <label className="row">
          <span>{strings.prefer}</span>
          <select
            className="field"
            aria-label={strings.prefer}
            value={settings.bridge.prefer}
            onChange={(event) =>
              update({
                ...settings,
                bridge: { ...settings.bridge, prefer: event.target.value as SettingsData["bridge"]["prefer"] },
              })
            }
          >
            <option value="stable">{strings.preferStable}</option>
            <option value="testing">{strings.preferTesting}</option>
            <option value="any">{strings.preferAny}</option>
          </select>
        </label>
        <label className="row">
          <span>{strings.ports}</span>
          <input
            className="field"
            value={portsText}
            aria-label={strings.ports}
            onChange={(event) => setPortsText(event.target.value)}
            onBlur={() => commitPorts(portsText)}
          />
        </label>
        {portsError ? <p className="notice">⚠ {portsError}</p> : null}
        {snapshot.bridge.connected ? (
          <p className="muted foot">
            {snapshot.bridge.label} · {snapshot.bridge.port}
            {snapshot.bridge.others.length > 0 ? ` · ${snapshot.bridge.others.join(", ")}` : ""}
          </p>
        ) : (
          <p className="muted foot">{strings.bridgeOff}</p>
        )}
      </section>

      <section className="group">
        <h2 className="section-label">{strings.providersSection}</h2>
        {snapshot.catalog.map((provider) => {
          const visible = settings.providers.includes(provider.id);
          return (
            <div className="provider-edit" key={provider.id}>
              <input
                type="checkbox"
                checked={visible}
                aria-label={strings.showProvider(provider.name)}
                onChange={(event) => {
                  const providers = event.target.checked
                    ? [...settings.providers, provider.id]
                    : settings.providers.filter((id) => id !== provider.id);
                  update({ ...settings, providers });
                }}
              />
              <span>
                {provider.name}
                {!provider.installed ? <span className="muted foot"> · {strings.notInstalled}</span> : null}
              </span>
              <span className="choices">
                <button type="button" className="choice" aria-label={strings.moveUp(provider.name)} onClick={() => move(settings, provider.id, -1, update)}>
                  ↑
                </button>
                <button type="button" className="choice" aria-label={strings.moveDown(provider.name)} onClick={() => move(settings, provider.id, 1, update)}>
                  ↓
                </button>
              </span>
            </div>
          );
        })}
      </section>

      <section className="group">
        <h2 className="section-label">{strings.about}</h2>
        <p className="mono">
          {strings.version} {snapshot.versionLabel}
        </p>
        <div className="actions">
          <button type="button" className="choice" onClick={model.openConfig}>{strings.openConfig}</button>
          <button type="button" className="choice" onClick={model.reloadConfig}>{strings.reloadConfig}</button>
          <button type="button" className="choice" onClick={model.openLog}>{strings.openLog}</button>
        </div>
        {model.desktopNote ? <p className="muted foot">{strings.desktopOnly}</p> : null}
      </section>
    </div>
  );
}

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (value: boolean) => void }) {
  return (
    <label className="check">
      <input type="checkbox" checked={checked} onChange={(event) => onChange(event.target.checked)} />
      <span>{label}</span>
    </label>
  );
}

function move(settings: SettingsData, id: string, direction: -1 | 1, update: (next: SettingsData) => void) {
  const order = settings.providers.slice();
  const from = order.indexOf(id);
  const to = from + direction;
  if (from < 0 || to < 0 || to >= order.length) return;
  const [item] = order.splice(from, 1);
  order.splice(to, 0, item);
  update({ ...settings, providers: order });
}
