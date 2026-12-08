import type { CSSProperties } from "react";
import type { Strings } from "../locale/en";
import { formatClock, formatMoney, isLow, issueText, leftPercent, moneyLeft, resetsIn } from "../format";
import type { MoneyReading, ProviderSnapshot, WindowReading } from "../types";

type Layout = "compact" | "cards" | "minimal";

interface Props {
  provider: ProviderSnapshot;
  layout: Layout;
  threshold: number;
  asOf: string;
  strings: Strings;
  onRefresh?: (id: string) => void;
}

export function ProviderCard({ provider, layout, threshold, asOf, strings, onRefresh }: Props) {
  const style = { "--flow-rgb": provider.color } as CSSProperties;
  const issue = provider.issue ? issueText(provider.issue, strings) : null;
  return (
    <article className={`provider layout-${layout}`} data-provider={provider.id} style={style} aria-label={provider.name}>
      {layout === "cards" ? (
        <Cards provider={provider} threshold={threshold} asOf={asOf} strings={strings} issue={issue} onRefresh={onRefresh} />
      ) : null}
      {layout === "compact" ? (
        <Compact provider={provider} threshold={threshold} asOf={asOf} strings={strings} issue={issue} />
      ) : null}
      {layout === "minimal" ? (
        <Minimal provider={provider} threshold={threshold} strings={strings} issue={issue} />
      ) : null}
    </article>
  );
}

function Cards({
  provider,
  threshold,
  asOf,
  strings,
  issue,
  onRefresh,
}: {
  provider: ProviderSnapshot;
  threshold: number;
  asOf: string;
  strings: Strings;
  issue: string | null;
  onRefresh?: (id: string) => void;
}) {
  return (
    <>
      <header className="provider-head">
        <span className="tile">{provider.tile}</span>
        <div>
          <div className="name">{provider.name}</div>
          {provider.plan ? <div className="plan muted">{strings.plan(provider.plan)}</div> : null}
        </div>
        {onRefresh ? (
          <button className="icon-button" type="button" aria-label={strings.refreshProvider(provider.name)} onClick={() => onRefresh(provider.id)}>
            ↻
          </button>
        ) : null}
      </header>
      {issue ? <IssueLine issue={issue} provider={provider} strings={strings} /> : null}
      {provider.windows.length === 0 && provider.money.length === 0 && !issue ? <p className="nodata muted">{strings.noData}</p> : null}
      <div className="windows">
        {provider.windows.map((window) => (
          <WindowRow key={window.id} window={window} threshold={threshold} asOf={asOf} strings={strings} />
        ))}
        {provider.money.map((row) => (
          <MoneyRow key={row.id} row={row} asOf={asOf} strings={strings} />
        ))}
      </div>
    </>
  );
}

function WindowRow({
  window,
  threshold,
  asOf,
  strings,
}: {
  window: WindowReading;
  threshold: number;
  asOf: string;
  strings: Strings;
  }) {
  const left = leftPercent(window.used);
  const low = isLow(window.used, threshold);
  const reset = resetsIn(window.resetsAt, asOf, strings);
  return (
    <div data-window={window.id}>
      <div className="window-top">
        <span className="window-label">{window.label}</span>
        <span className="figure" aria-label={strings.percentLeft(left, window.label)}>
          {left}% <small>{strings.left}</small>
        </span>
      </div>
      <div className="plasma tip" data-tip={reset}>
        <span style={{ width: `${left}%` }} />
      </div>
      <div className="foot-row foot">
        <span>{strings.used(Math.round(window.used * 100))}</span>
        <span>
          {low ? <span className="running">⚠ {strings.runningOut} </span> : null}
          {reset}
        </span>
      </div>
    </div>
  );
}

function MoneyRow({ row, asOf, strings }: { row: MoneyReading; asOf: string; strings: Strings }) {
  const left = moneyLeft(row);
  const hasLimit = row.limit != null && row.limit > 0 && row.spent != null;
  const width = hasLimit && left != null ? Math.max(0, Math.min(100, (left / (row.limit as number)) * 100)) : 0;
  const reset = resetsIn(row.resetsAt, asOf, strings);
  return (
    <div data-money={row.id} data-meter={hasLimit ? "yes" : "no"}>
      <div className="window-top">
        <span className="window-label">{row.label}</span>
        {left != null ? (
          <span className="figure">
            {formatMoney(left, row.currency)} <small>{strings.left}</small>
          </span>
        ) : null}
      </div>
      {hasLimit ? (
        <div className="plasma">
          <span style={{ width: `${width}%` }} />
        </div>
      ) : null}
      <div className="foot-row foot">
        <span>
          {row.spent != null && row.limit != null
            ? strings.spentOf(formatMoney(row.spent, row.currency), formatMoney(row.limit, row.currency))
            : ""}
        </span>
        <span>{reset}</span>
      </div>
    </div>
  );
}

function Compact({
  provider,
  threshold,
  asOf,
  strings,
  issue,
}: {
  provider: ProviderSnapshot;
  threshold: number;
  asOf: string;
  strings: Strings;
  issue: string | null;
}) {
  return (
    <div className="compact">
      <span className="tile" title={provider.name}>{provider.tile}</span>
      <div className="compact-main">
        <div className="compact-top">
          <span className="name">{provider.name}</span>
          {provider.plan ? <span className="muted foot">{strings.plan(provider.plan)}</span> : null}
        </div>
        {issue ? <IssueLine issue={issue} provider={provider} strings={strings} /> : null}
        {provider.windows.length === 0 && provider.money.length === 0 && !issue ? <p className="nodata muted">{strings.noData}</p> : null}
        {provider.windows.some((window) => isLow(window.used, threshold)) ? (
          <span className="running foot">⚠ {strings.runningOut}</span>
        ) : null}
        <div className="compact-meters">
          {provider.windows.map((window) => {
            const left = leftPercent(window.used);
            const low = isLow(window.used, threshold);
            const reset = resetsIn(window.resetsAt, asOf, strings);
            return (
              <div className="compact-window" key={window.id} data-window={window.id}>
                <div className="plasma tip" data-tip={reset}>
                  <span style={{ width: `${left}%` }} />
                </div>
                <span className={low ? "figure running" : "figure"}>{left}%</span>
              </div>
            );
          })}
          {provider.money.map((row) => {
            const left = moneyLeft(row);
            return left == null ? null : (
              <div className="compact-window" key={row.id} data-money={row.id} data-meter={row.limit != null ? "yes" : "no"}>
                <span className="foot">{row.label}</span>
                <span className="figure">{formatMoney(left, row.currency)}</span>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

function Minimal({
  provider,
  threshold,
  strings,
  issue,
}: {
  provider: ProviderSnapshot;
  threshold: number;
  strings: Strings;
  issue: string | null;
}) {
  return (
    <div className="minimal">
      <span className="tile" title={provider.name}>{provider.tile}</span>
      <span className="name">{provider.name}</span>
      {issue ? <span className="issue">⚠ {issue}</span> : null}
      {provider.windows.length === 0 && provider.money.length === 0 && !issue ? <span className="muted foot">{strings.noData}</span> : null}
      <span className="minimal-numbers">
        {provider.windows.map((window) => {
          const left = leftPercent(window.used);
          const low = isLow(window.used, threshold);
          return (
            <span key={window.id} className={low ? "figure running" : "figure"} data-window={window.id}>
              {left}%
            </span>
          );
        })}
        {provider.money.map((row) => {
          const left = moneyLeft(row);
          return left == null ? null : (
            <span key={row.id} className="figure" data-money={row.id}>
              {formatMoney(left, row.currency)}
            </span>
          );
        })}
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
