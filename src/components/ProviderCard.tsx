import type { CSSProperties } from "react";
import type { Strings } from "../locale/en";
import { formatClock, formatMoney, groupWindows, isLow, issueText, leftPercent, moneyLeft, resetMs, resetSoon, resetsIn, shortDuration } from "../format";
import type { ProviderSnapshot, WindowReading } from "../types";

type Layout = "compact" | "minimal";

interface Props {
  provider: ProviderSnapshot;
  layout: Layout;
  threshold: number;
  asOf: string;
  strings: Strings;
  /** Clicking the tile or the name opens the provider's setup steps. */
  onOpen?: (id: string) => void;
}

export function ProviderCard({ provider, layout, threshold, asOf, strings, onOpen }: Props) {
  const style = { "--flow-rgb": provider.color } as CSSProperties;
  const issue = provider.issue ? issueText(provider.issue, strings) : null;
  return (
    <article className={`provider layout-${layout}`} data-provider={provider.id} style={style} aria-label={provider.name}>
      {layout === "compact" ? (
        <Compact provider={provider} threshold={threshold} asOf={asOf} strings={strings} issue={issue} onOpen={onOpen} />
      ) : (
        <Minimal provider={provider} threshold={threshold} asOf={asOf} strings={strings} issue={issue} onOpen={onOpen} />
      )}
    </article>
  );
}

interface RowProps {
  provider: ProviderSnapshot;
  threshold: number;
  asOf: string;
  strings: Strings;
  issue: string | null;
  onOpen?: (id: string) => void;
}

/** Tile and name as one button that opens the provider's setup steps. */
function Identity({ provider, strings, onOpen, children }: { provider: ProviderSnapshot; strings: Strings; onOpen?: (id: string) => void; children?: React.ReactNode }) {
  if (!onOpen) {
    return (
      <span className="identity">
        <span className="tile">{provider.tile}</span>
        <span className="name">{provider.name}</span>
        {children}
      </span>
    );
  }
  return (
    <button
      type="button"
      className="identity link"
      title={strings.openSetup(provider.name)}
      aria-label={strings.openSetup(provider.name)}
      onClick={() => onOpen(provider.id)}
    >
      <span className="tile">{provider.tile}</span>
      <span className="name">{provider.name}</span>
      {children}
    </button>
  );
}

function Compact({ provider, threshold, asOf, strings, issue, onOpen }: RowProps) {
  const groups = groupWindows(provider.windows, strings);
  return (
    <div className="compact">
      <div className="compact-top">
        <Identity provider={provider} strings={strings} onOpen={onOpen} />
        {provider.plan ? <span className="muted foot plan">{strings.plan(provider.plan)}</span> : null}
      </div>
      {issue ? <IssueLine issue={issue} provider={provider} strings={strings} /> : null}
      {provider.windows.length === 0 && provider.money.length === 0 && !issue ? <p className="nodata muted foot">{strings.noData}</p> : null}
      {provider.windows.some((window) => isLow(window.used, threshold)) ? (
        <span className="running foot">⚠ {strings.runningOut}</span>
      ) : null}
      <div className="compact-meters">
        {groups.main.map(({ window, label }) => (
          <CompactWindow key={window.id} window={window} label={label} threshold={threshold} asOf={asOf} strings={strings} />
        ))}
        {groups.groups.map((group) => (
          <div className="window-group" key={group.name} data-group={group.name}>
            <span className="group-name foot" title={group.name}>
              {group.name}
            </span>
            {group.windows.map(({ window, label }) => (
              <CompactWindow
                key={window.id}
                window={window}
                label={label || "·"}
                threshold={threshold}
                asOf={asOf}
                strings={strings}
              />
            ))}
          </div>
        ))}
        {provider.money.map((row) => {
          const left = moneyLeft(row);
          return left == null ? null : (
            <div className="compact-window" key={row.id} data-money={row.id} data-meter={row.limit != null ? "yes" : "no"}>
              <span className="window-label" title={row.label}>
                {row.label}
              </span>
              <span />
              <span className="figure">{formatMoney(left, row.currency)}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

function Minimal({ provider, threshold, asOf, strings, issue, onOpen }: RowProps) {
  const groups = groupWindows(provider.windows, strings);
  return (
    <div className="minimal">
      <div className="minimal-top">
        <Identity provider={provider} strings={strings} onOpen={onOpen} />
        {issue ? <span className="issue">⚠ {issue}</span> : null}
        {provider.windows.length === 0 && provider.money.length === 0 && !issue ? <span className="muted foot">{strings.noData}</span> : null}
        <span className="minimal-numbers">
          {groups.main.map(({ window, label }) => (
            <MinimalWindow key={window.id} window={window} label={label} threshold={threshold} asOf={asOf} strings={strings} />
          ))}
          {provider.money.map((row) => {
            const left = moneyLeft(row);
            return left == null ? null : (
              <span key={row.id} className="minimal-window" data-money={row.id} title={row.label}>
                <span className="window-label">{row.label}</span>
                <span className="figure">{formatMoney(left, row.currency)}</span>
              </span>
            );
          })}
        </span>
      </div>
      {groups.groups.map((group) => (
        <div className="minimal-group" key={group.name} data-group={group.name}>
          <span className="group-name foot" title={group.name}>
            {group.name}
          </span>
          <span className="minimal-numbers">
            {group.windows.map(({ window, label }) => (
              <MinimalWindow key={window.id} window={window} label={label} threshold={threshold} asOf={asOf} strings={strings} />
            ))}
          </span>
        </div>
      ))}
    </div>
  );
}

interface WindowProps {
  window: WindowReading;
  label: string;
  threshold: number;
  asOf: string;
  strings: Strings;
}

function MinimalWindow({ window, label, threshold, asOf, strings }: WindowProps) {
  const left = leftPercent(window.used);
  const low = isLow(window.used, threshold);
  const reset = resetsIn(window.resetsAt, asOf, strings);
  return (
    <span
      className="minimal-window"
      data-window={window.id}
      title={reset ? `${window.label} · ${reset}` : window.label}
      aria-label={strings.percentLeft(left, window.label)}
    >
      {label ? <span className="window-label">{label}</span> : null}
      <span className={low ? "figure running" : "figure"}>{left}%</span>
    </span>
  );
}

function CompactWindow({ window, label, threshold, asOf, strings }: WindowProps) {
  const left = leftPercent(window.used);
  const low = isLow(window.used, threshold);
  const reset = resetsIn(window.resetsAt, asOf, strings);
  const ms = resetMs(window.resetsAt, asOf);
  return (
    <div className="compact-window" data-window={window.id}>
      <span className="window-label" title={window.label}>
        {label}
      </span>
      <div className="plasma tip" data-tip={reset}>
        <span style={{ width: `${left}%` }} />
        {ms == null ? null : (
          <em className="meter-reset" data-soon={resetSoon(window.label, ms, strings) ? "true" : "false"} aria-label={reset}>
            ↻ {shortDuration(ms)}
          </em>
        )}
      </div>
      <span className={low ? "figure running" : "figure"} aria-label={strings.percentLeft(left, window.label)}>
        {left}%
      </span>
    </div>
  );
}

function IssueLine({ issue, provider, strings }: { issue: string; provider: ProviderSnapshot; strings: Strings }) {
  const when = provider.stale && provider.updatedAt ? ` · ${strings.lastGood(formatClock(provider.updatedAt))}` : "";
  return (
    <p className="issue" data-issue={provider.issue?.code}>
      ⚠ {issue}
      {when}
    </p>
  );
}
