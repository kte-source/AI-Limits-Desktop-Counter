import type { Issue, MoneyReading } from "./types";
import type { Strings } from "./locale/en";

export function clamp01(value: number): number {
  if (Number.isNaN(value)) return 0;
  return Math.min(1, Math.max(0, value));
}

export function leftPercent(used: number): number {
  return Math.round((1 - clamp01(used)) * 100);
}

export function isLow(used: number, threshold: number): boolean {
  return 1 - clamp01(used) <= threshold;
}

export function formatDuration(ms: number): string {
  const minutes = Math.max(0, Math.ceil(ms / 60000));
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const mins = minutes % 60;
  if (days > 0) return `${days} d ${hours} h`;
  if (hours > 0) return `${hours} h ${String(mins).padStart(2, "0")} min`;
  return `${mins} min`;
}

/** Short countdown for a meter: "51m", "2h 14m", "3d 6h". */
export function shortDuration(ms: number): string {
  const minutes = Math.max(0, Math.ceil(ms / 60000));
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const mins = minutes % 60;
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${String(mins).padStart(2, "0")}m`;
  return `${mins}m`;
}

/** Milliseconds until a window resets, or null when the source gives no reset time. */
export function resetMs(resetsAt: string | undefined, asOf: string): number | null {
  if (!resetsAt) return null;
  const ms = Date.parse(resetsAt) - Date.parse(asOf);
  return Number.isNaN(ms) ? null : Math.max(0, ms);
}

/** A 5h window resets within an hour, a weekly one within a day. */
export function resetSoon(label: string, ms: number | null, strings: Strings): boolean {
  if (ms == null) return false;
  const cut = label.lastIndexOf(" · ");
  const short = shortWindowLabel(cut >= 0 ? label.slice(cut + 3) : label, strings);
  if (short === strings.window5h) return ms < 3_600_000;
  if (short === strings.windowWeek) return ms < 86_400_000;
  return false;
}

export function resetsIn(resetsAt: string | undefined, asOf: string, strings: Strings): string {
  if (!resetsAt) return "";
  const ms = Date.parse(resetsAt) - Date.parse(asOf);
  if (Number.isNaN(ms)) return "";
  return strings.resetsIn(formatDuration(Math.max(0, ms)));
}

/**
 * The short name of a window for the compact and minimal rows ("5h", "Week"). A label the
 * app does not know (e.g. an extra window named after a model group) is kept as it is.
 */
export function shortWindowLabel(label: string, strings: Strings): string {
  const text = label.trim();
  if (/^5\s*h(\s*window)?$/i.test(text)) return strings.window5h;
  if (/^(week|weekly|7\s*d(ays)?)$/i.test(text)) return strings.windowWeek;
  return text.replace(/\b5\s*h window\b/i, strings.window5h);
}

export function formatMoney(amount: number, currency: string): string {
  try {
    return new Intl.NumberFormat(undefined, { style: "currency", currency }).format(amount);
  } catch {
    return `${amount.toFixed(2)} ${currency}`;
  }
}

export function moneyLeft(row: MoneyReading): number | null {
  if (row.limit != null && row.spent != null) return row.limit - row.spent;
  if (row.balance != null) return row.balance;
  return null;
}

export function formatClock(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return new Intl.DateTimeFormat(undefined, {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).format(date);
}

export function issueText(issue: Issue, strings: Strings): string {
  switch (issue.code) {
    case "not-installed":
      return strings.notInstalled;
    case "not-logged-in":
      return strings.notLoggedIn;
    case "no-subscription":
      return strings.noSubscription;
    case "timeout":
      return strings.timeout;
    case "counter-failed":
      return strings.counterFailed(issue.detail || strings.failed);
    case "counter-idle":
      return strings.counterIdle;
    case "message":
      return issue.detail || strings.failed;
    default:
      return issue.detail || strings.failed;
  }
}

/** Windows of one provider, split into its own (5h, Week) and model groups. */
export interface WindowGroups<T> {
  /** Windows with a short name of their own, shown on the provider's row. */
  main: { window: T; label: string }[];
  /** Extra windows named after a model group (e.g. Antigravity's "Claude and GPT models"). */
  groups: { name: string; windows: { window: T; label: string }[] }[];
}

/** Longest window name that still fits the row; longer names get a line of their own. */
const SHORT_LABEL = 8;

/**
 * Splits windows by the "<group> · <window>" labels that readers and the AgenticOS bridge
 * give extra model groups. A window with a long name and no group is a group of its own.
 */
function spanRank(label: string): number {
  const text = label.toLowerCase();
  const cut = text.lastIndexOf(" · ");
  const span = cut > 0 ? text.slice(cut + 3) : text;
  if (/\b5\s?h\b|five|hour/.test(span)) return 0;
  if (/\bday\b|daily|\b1d\b/.test(span)) return 1;
  if (/week|\b7d\b|seven/.test(span)) return 2;
  return 3;
}

export function groupWindows<T extends { label: string }>(windows: T[], strings: Strings): WindowGroups<T> {
  const result: WindowGroups<T> = { main: [], groups: [] };
  for (const window of windows) {
    const text = window.label.trim();
    const cut = text.lastIndexOf(" · ");
    let name: string | null = null;
    let label: string;
    if (cut > 0) {
      name = text.slice(0, cut).trim();
      label = shortWindowLabel(text.slice(cut + 3), strings);
    } else {
      label = shortWindowLabel(text, strings);
      if (label.length > SHORT_LABEL) {
        name = label;
        label = "";
      }
    }
    if (!name) {
      result.main.push({ window, label });
      continue;
    }
    const group = result.groups.find((item) => item.name === name);
    if (group) group.windows.push({ window, label });
    else result.groups.push({ name, windows: [{ window, label }] });
  }
  // Every provider lists the shortest window first (5h, then Week), whatever order the
  // source used. The sort is stable, so windows of the same span keep their order.
  const bySpan = (a: { window: T; label: string }, b: { window: T; label: string }) =>
    spanRank(a.window.label) - spanRank(b.window.label);
  result.main.sort(bySpan);
  for (const group of result.groups) group.windows.sort(bySpan);
  return result;
}

/** Short tag for a model group in the docked bar: "Claude and GPT models" is "CG". */
export function groupInitials(name: string): string {
  const capitals = name
    .split(/\s+/)
    .filter((word) => /^[A-Z0-9]/.test(word))
    .map((word) => word[0])
    .join("");
  return (capitals || name.slice(0, 2)).slice(0, 3);
}
