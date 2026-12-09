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
    case "message":
      return issue.detail || strings.failed;
    default:
      return issue.detail || strings.failed;
  }
}
