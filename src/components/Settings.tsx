import { useEffect, useState, type CSSProperties } from "react";
import type { Strings } from "../locale/en";
import type { CatalogEntry, Model, SetupStep, Settings as SettingsData, Snapshot } from "../types";
import { BranchBadge } from "./BranchBadge";
import { Widget } from "./Widget";
import { formatClock, issueText } from "../format";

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
  const [openProvider, setOpenProvider] = useState<string | null>(
    () => new URLSearchParams(window.location.search).get("provider"),
  );

  useEffect(() => {
    setPortsText(portsKey);
  }, [portsKey]);

  // The widget asks for a provider's setup while this window is already open.
  useEffect(() => {
    if (!model.desktop) return;
    let off = () => {};
    let stop = false;
    void import("@tauri-apps/api/event").then(({ listen }) =>
      listen<string>("focus-provider", (event) => setOpenProvider(event.payload)).then(
        (unlisten) => {
          if (stop) unlisten();
          else off = unlisten;
        },
        (err) => console.error("[settings] could not listen for focus-provider:", err),
      ),
    );
    return () => {
      stop = true;
      off();
    };
  }, [model.desktop]);

  const ready = Boolean(snapshot);

  // Tray → Check for updates: show the answer. The window may be opening or already open.
  useEffect(() => {
    if (!ready) return;
    const show = () => document.getElementById("updates")?.scrollIntoView({ block: "center" });
    if (new URLSearchParams(window.location.search).get("section") === "updates") show();
    if (!model.desktop) return;
    let off = () => {};
    let stop = false;
    void import("@tauri-apps/api/event").then(({ listen }) =>
      listen("focus-updates", show).then(
        (unlisten) => {
          if (stop) unlisten();
          else off = unlisten;
        },
        (err) => console.error("[settings] could not listen for focus-updates:", err),
      ),
    );
    return () => {
      stop = true;
      off();
    };
  }, [model.desktop, ready]);

  useEffect(() => {
    if (!openProvider || !ready) return;
    const node = document.getElementById(`provider-${openProvider}`);
    node?.scrollIntoView({ block: "start" });
    node?.querySelector<HTMLElement>("button.provider-toggle")?.focus({ preventScroll: true });
  }, [openProvider, ready]);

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
  const startCounter = settings.startCounter ?? { enabled: false, providers: [] };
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
      <div className="settings-head">
        <h1 className="name">{strings.settingsTitle}</h1>
        <SettingsBuildTag snapshot={snapshot} strings={strings} />
      </div>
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
      {model.actionError ? <p className="notice">⚠ {model.actionError}</p> : null}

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
            {(["compact", "minimal"] as const).map((layout) => (
              <button
                key={layout}
                type="button"
                className="choice"
                aria-pressed={settings.layout === layout}
                onClick={() => update({ ...settings, layout })}
              >
                {layout === "compact" ? strings.layoutCompact : strings.layoutMinimal}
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
          <span>
            {strings.margin} <span className="muted">({strings.marginUnit})</span>
          </span>
          <input
            className="field"
            type="number"
            min={0}
            max={200}
            disabled={settings.window.dock === "free"}
            value={settings.window.margin}
            aria-label={strings.margin}
            onChange={(event) => {
              const margin = Math.round(Number(event.target.value));
              if (!Number.isFinite(margin) || margin < 0 || margin > 200) return;
              update({ ...settings, window: { ...settings.window, margin } });
            }}
          />
        </label>
        <p className="help muted foot">{settings.window.dock === "free" ? strings.marginFree : strings.marginHelp}</p>
        <Toggle label={strings.alwaysOnTop} checked={settings.window.alwaysOnTop} onChange={(alwaysOnTop) => update({ ...settings, window: { ...settings.window, alwaysOnTop } })} />
        <Toggle label={strings.lockPosition} checked={settings.window.lockPosition} onChange={(lockPosition) => update({ ...settings, window: { ...settings.window, lockPosition } })} />
        <Toggle label={strings.clickThrough} checked={settings.window.clickThrough} onChange={(clickThrough) => update({ ...settings, window: { ...settings.window, clickThrough } })} />
        <p className="help muted foot">{strings.clickThroughNote}</p>
        <Toggle label={strings.showHeader} checked={settings.window.showHeader} onChange={(showHeader) => update({ ...settings, window: { ...settings.window, showHeader } })} />
        <Toggle label={strings.autoHeight} checked={settings.window.autoHeight} onChange={(autoHeight) => update({ ...settings, window: { ...settings.window, autoHeight } })} />
        <p className="help muted foot">{strings.autoHeightHelp}</p>
        <Toggle label={strings.dockBar} checked={settings.window.taskbarDock} onChange={(taskbarDock) => update({ ...settings, window: { ...settings.window, taskbarDock } })} />
        <label className="row">
          <span>{strings.taskbarPlace}</span>
          <select
            className="field"
            aria-label={strings.taskbarPlace}
            value={settings.window.taskbarPlace}
            onChange={(event) =>
              update({
                ...settings,
                window: { ...settings.window, taskbarPlace: event.target.value as SettingsData["window"]["taskbarPlace"] },
              })
            }
          >
            <option value="on-taskbar">{strings.taskbarPlaceOn}</option>
            <option value="above-taskbar">{strings.taskbarPlaceAbove}</option>
          </select>
        </label>
        <p className="help muted foot">{strings.taskbarPlaceHelp}</p>
        <Toggle label={strings.startWithWindows} checked={settings.startWithWindows} onChange={(startWithWindows) => update({ ...settings, startWithWindows })} />
        <p className="help muted foot">{strings.startWithWindowsNote}</p>
        <Toggle label={strings.checkUpdates} checked={settings.checkUpdates !== false} onChange={(checkUpdates) => update({ ...settings, checkUpdates })} />
        <p className="help muted foot">{strings.checkUpdatesHint}</p>
        <UpdateCheck snapshot={snapshot} model={model} strings={strings} />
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
        <div className="start-counter" id="start-counter">
          <Toggle
            label={strings.startCounterEnabled}
            checked={startCounter.enabled}
            onChange={(enabled) =>
              update({ ...settings, startCounter: { ...startCounter, enabled } })
            }
          />
          <p className="help muted foot">{strings.startCounterHelp}</p>
          <div className="start-counter-list" data-disabled={startCounter.enabled ? "false" : "true"}>
            <p className="kicker">{strings.startCounterProviders}</p>
            <div className="start-counter-grid">
              {snapshot.catalog.map((provider) => {
                const supported = provider.supportsStartCounter !== false;
                const checked = supported && startCounter.providers.includes(provider.id);
                return (
                  <label
                    key={provider.id}
                    className="check start-counter-item"
                    data-unsupported={supported ? "false" : "true"}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      disabled={!startCounter.enabled || !supported}
                      aria-label={strings.startCounterProviderToggle(provider.name)}
                      onChange={(event) => {
                        const nextProviders = event.target.checked
                          ? [...startCounter.providers.filter((id) => id !== provider.id), provider.id]
                          : startCounter.providers.filter((id) => id !== provider.id);
                        update({
                          ...settings,
                          startCounter: { ...startCounter, providers: nextProviders },
                        });
                      }}
                    />
                    <span>
                      {provider.name}
                      {!supported ? (
                        <span className="muted foot"> · {strings.startCounterUnsupported}</span>
                      ) : null}
                    </span>
                  </label>
                );
              })}
            </div>
          </div>
        </div>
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

      <section className="group" id="providers">
        <h2 className="section-label">{strings.providersSection}</h2>
        {snapshot.catalog.map((provider) => {
          const visible = settings.providers.includes(provider.id);
          const open = openProvider === provider.id;
          return (
            <div className="provider-block" id={`provider-${provider.id}`} key={provider.id} data-open={open ? "true" : "false"}>
              <div className="provider-edit">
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
                <button
                  type="button"
                  className="provider-toggle link"
                  aria-expanded={open}
                  aria-controls={`provider-setup-${provider.id}`}
                  title={strings.setupToggle(provider.name)}
                  onClick={() => setOpenProvider(open ? null : provider.id)}
                >
                  <span className="chevron" aria-hidden="true">{open ? "▾" : "▸"}</span>
                  {provider.name}
                  {!provider.installed ? <span className="muted foot"> · {strings.notInstalled}</span> : null}
                </button>
                <span className="choices">
                  <button type="button" className="choice" aria-label={strings.moveUp(provider.name)} onClick={() => move(settings, provider.id, -1, update)}>
                    ↑
                  </button>
                  <button type="button" className="choice" aria-label={strings.moveDown(provider.name)} onClick={() => move(settings, provider.id, 1, update)}>
                    ↓
                  </button>
                </span>
              </div>
              {open ? (
                <ProviderSetupPanel provider={provider} snapshot={snapshot} model={model} strings={strings} update={update} />
              ) : null}
            </div>
          );
        })}
      </section>

      <section className="group" id="help">
        <h2 className="section-label">{strings.helpSection}</h2>
        <p className="kicker">{strings.helpKnownIssues}</p>
        <div className="help-item">
          <p className="help-title">{strings.helpConsoleFlashTitle}</p>
          <p className="muted foot">{strings.helpConsoleFlash}</p>
        </div>
        <div className="help-item">
          <p className="help-title">{strings.helpLostWidgetTitle}</p>
          <p className="muted foot">{strings.helpLostWidget}</p>
        </div>
      </section>

      <section className="group" id="about">
        <h2 className="section-label">{strings.about}</h2>
        <div className="about-build">
          <p className="mono">
            {strings.version} {snapshot.versionLabel}
          </p>
          <AboutBuildChannel snapshot={snapshot} strings={strings} />
        </div>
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

function ProviderSetupPanel({
  provider,
  snapshot,
  model,
  strings,
  update,
}: {
  provider: CatalogEntry;
  snapshot: Snapshot;
  model: Model;
  strings: Strings;
  update: (next: SettingsData) => void;
}) {
  const settings = snapshot.settings;
  const color = snapshot.providers.find((item) => item.id === provider.id)?.color;
  const now = snapshot.demo
    ? strings.setupSourceDemo
    : snapshot.bridge.connected
      ? strings.setupSourceBridge(snapshot.bridge.label ?? "AgenticOS")
      : snapshot.source === "cli"
        ? strings.setupSourceCli(provider.program ?? provider.id)
        : strings.setupSourceNone;
  const program = provider.program ?? provider.id;
  const usage = provider.links?.usage;
  const installPage = provider.links?.install;
  const install = provider.setup?.installCommand;
  const loginArgs = provider.setup?.loginArgs;
  const [status, setStatus] = useState<{ step: SetupStep; error: string | null } | null>(null);
  const [busy, setBusy] = useState(false);
  const [checking, setChecking] = useState(false);
  const [checked, setChecked] = useState(false);
  const row = snapshot.providers.find((item) => item.id === provider.id);
  const check = () => {
    setChecking(true);
    setChecked(false);
    void model
      .refreshProvider(provider.id)
      .catch((err) => console.error(`[settings] check ${provider.id} failed:`, err))
      .finally(() => {
        setChecking(false);
        setChecked(true);
      });
  };
  const result = !checked || !row
    ? null
    : row.issue
      ? { error: true, text: strings.setupCheckIssue(issueText(row.issue, strings)) }
      : row.windows.length > 0 || row.money.length > 0
        ? { error: false, text: strings.setupCheckOk(row.updatedAt ? formatClock(row.updatedAt) : "") }
        : { error: true, text: strings.setupCheckEmpty };
  const run = (step: SetupStep) => {
    setBusy(true);
    void model
      .runProviderSetup(provider.id, step)
      .then((error) => setStatus({ step, error }))
      .finally(() => setBusy(false));
  };
  return (
    <div
      className="provider-setup"
      id={`provider-setup-${provider.id}`}
      style={color ? ({ "--flow-rgb": color } as CSSProperties) : undefined}
    >
      <p className="kicker">{strings.setupTitle}</p>
      <p>
        <span className="setup-label">{strings.setupNow}</span> {now}
      </p>
      <p className="kicker">{strings.setupWaysTitle}</p>
      <ol className="setup-steps">
        <li>{strings.setupWayBridge}</li>
        <li>{provider.reader === "command" ? strings.setupWayCommand(program) : strings.setupWayCli(program)}</li>
      </ol>
      {provider.setup?.install ? (
        <p>
          <span className="setup-label">{strings.setupInstall}</span> {provider.setup.install}
        </p>
      ) : null}
      {install ? <p className="setup-command mono">{strings.setupRuns([install.program, ...(install.args ?? [])].join(" "))}</p> : null}
      {provider.setup?.login ? (
        <p>
          <span className="setup-label">{strings.setupLogin}</span> {provider.setup.login}
        </p>
      ) : null}
      {loginArgs ? <p className="setup-command mono">{strings.setupRuns([program, ...loginArgs].join(" "))}</p> : null}
      <LoginFolder provider={provider} settings={settings} strings={strings} update={update} />
      {install || loginArgs ? (
        <div className="actions setup-run">
          {install ? (
            <button type="button" className={`choice${provider.installed ? "" : " primary"}`} disabled={busy} onClick={() => run("install")}>
              {strings.setupInstallButton}
            </button>
          ) : null}
          {loginArgs ? (
            <button type="button" className={`choice${provider.installed ? " primary" : ""}`} disabled={busy} onClick={() => run("login")}>
              {strings.setupLoginButton}
            </button>
          ) : null}
          <button type="button" className="choice" disabled={checking} onClick={check}>
            {checking ? strings.setupChecking : strings.setupCheckNow}
          </button>
        </div>
      ) : (
        <div className="actions setup-run">
          <button type="button" className="choice" disabled={checking} onClick={check}>
            {checking ? strings.setupChecking : strings.setupCheckNow}
          </button>
        </div>
      )}
      {result ? (
        <p className={result.error ? "setup-status error" : "setup-status"} role="status" data-check={result.error ? "issue" : "ok"}>
          {result.text}
        </p>
      ) : null}
      {status ? (
        <p className={status.error ? "setup-status error" : "setup-status"} role="status">
          {status.error ? strings.setupFailed(status.error) : strings.setupOpened(status.step)}
        </p>
      ) : null}
      <p className="muted foot">{strings.setupFile(provider.id)}</p>
      <div className="actions">
        {snapshot.demo ? (
          <button type="button" className="choice" onClick={() => update({ ...settings, demo: false })}>
            {strings.setupDemoOff}
          </button>
        ) : null}
        {installPage ? (
          <button type="button" className="choice" onClick={() => model.openProviderLink(provider.id, "install")}>
            {strings.openInstallPage}
          </button>
        ) : null}
        {usage ? (
          <button type="button" className="choice" onClick={() => model.openProviderLink(provider.id, "usage")}>
            {strings.openUsagePage}
          </button>
        ) : null}
        <button type="button" className="choice" onClick={model.openConfig}>
          {strings.openConfig}
        </button>
      </div>
    </div>
  );
}

/** Check now and its answer; a found update can be installed from here too. */
function UpdateCheck({ snapshot, model, strings }: { snapshot: Snapshot; model: Model; strings: Strings }) {
  const info = snapshot.update;
  const label = info.label ?? "";
  const failed = info.error
    ? strings.updateFailed(info.error)
    : info.checkError
      ? strings.updateCheckFailed(info.checkError)
      : null;
  const good = info.available
    ? strings.updateFound(label)
    : info.checkedAt && !info.checkError
      ? strings.upToDate(snapshot.versionLabel, formatClock(info.checkedAt))
      : null;
  return (
    <div className="update-check" id="updates">
      <div className="actions">
        <button type="button" className="choice" disabled={info.checking || info.busy} onClick={model.checkUpdates}>
          {info.checking ? strings.checkingUpdates : strings.checkUpdatesNow}
        </button>
        {info.available || info.busy ? (
          <button
            type="button"
            className="choice primary"
            title={info.kind === "source" ? strings.updateSource(label) : undefined}
            disabled={info.busy || info.checking}
            onClick={model.applyUpdate}
          >
            {info.busy ? strings.updateBusy : strings.update(label)}
          </button>
        ) : null}
      </div>
      {!info.checking && good ? (
        <p className="setup-status" role="status">
          {good}
        </p>
      ) : null}
      {!info.checking && failed ? (
        <p className="setup-status error" role="status">
          {failed}
        </p>
      ) : null}
    </div>
  );
}

/** A login folder is a full path (a drive, a share or a %VARIABLE% first) with no quotes. */
export function validLoginFolder(text: string): boolean {
  const value = text.trim();
  if (!value) return true;
  if (value.includes('"')) return false;
  return /^([A-Za-z]:[\\/]|\\\\|%[A-Za-z_][A-Za-z0-9_]*%)/.test(value);
}

function LoginFolder({
  provider,
  settings,
  strings,
  update,
}: {
  provider: CatalogEntry;
  settings: SettingsData;
  strings: Strings;
  update: (next: SettingsData) => void;
}) {
  const folder = provider.setup?.loginFolder;
  const saved = settings.loginFolders?.[provider.id] ?? "";
  const [text, setText] = useState(saved);
  useEffect(() => setText(saved), [saved]);
  const program = provider.program ?? provider.id;
  if (!folder) {
    return (
      <p>
        <span className="setup-label">{strings.loginFolder}</span> {strings.loginFolderNone(program)}
      </p>
    );
  }
  const valid = validLoginFolder(text);
  const commit = (value: string) => {
    const next = value.trim();
    if (!validLoginFolder(next) || next === saved) return;
    const loginFolders = { ...(settings.loginFolders ?? {}) };
    if (next) loginFolders[provider.id] = next;
    else delete loginFolders[provider.id];
    update({ ...settings, loginFolders });
  };
  return (
    <div className="login-folder">
      <label className="row">
        <span className="setup-label">{strings.loginFolder}</span>
        <input
          className="field mono"
          value={text}
          placeholder={folder.default}
          aria-label={strings.loginFolder}
          aria-invalid={!valid}
          spellCheck={false}
          onChange={(event) => setText(event.target.value)}
          onBlur={() => commit(text)}
          onKeyDown={(event) => {
            if (event.key === "Enter") commit(text);
          }}
        />
      </label>
      {!valid ? <p className="notice">⚠ {strings.loginFolderInvalid}</p> : null}
      <p className="muted foot">
        {strings.loginFolderHelp(folder.env, folder.default)}
        {saved ? (
          <>
            {" "}
            <button
              type="button"
              className="link"
              onClick={() => {
                setText("");
                commit("");
              }}
            >
              {strings.loginFolderDefault}
            </button>
          </>
        ) : null}
      </p>
    </div>
  );
}

function SettingsBuildTag({ snapshot, strings }: { snapshot: Snapshot; strings: Strings }) {
  const build = snapshot.build;
  if (!build) return null;
  if (build.testLabel) {
    return <BranchBadge snapshot={snapshot} strings={strings} />;
  }
  if (build.branch) {
    const kind = build.channel === "release" ? strings.buildRelease : strings.buildSource;
    const summary = strings.mainBuildSummary(build.branch, kind, build.commit ?? undefined);
    return (
      <span className="mono muted foot settings-build-main" title={summary}>
        {build.branch} · {snapshot.versionLabel}
      </span>
    );
  }
  return null;
}

function AboutBuildChannel({ snapshot, strings }: { snapshot: Snapshot; strings: Strings }) {
  const build = snapshot.build;
  if (!build) return null;
  if (build.testLabel) {
    return (
      <p className="about-channel">
        <span className="muted foot">{strings.buildChannel}</span>
        <BranchBadge snapshot={snapshot} strings={strings} />
        {build.commit ? <span className="mono muted foot">· {build.commit}</span> : null}
      </p>
    );
  }
  if (build.branch) {
    const kind = build.channel === "release" ? strings.buildRelease : strings.buildSource;
    return (
      <p className="about-channel mono muted foot">
        {strings.buildChannel}: {strings.mainBuildSummary(build.branch, kind, build.commit ?? undefined)}
      </p>
    );
  }
  return null;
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
