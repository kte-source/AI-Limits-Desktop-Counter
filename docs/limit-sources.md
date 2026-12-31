# Limit sources

How the built-in providers read "what is left". Everything goes through the official CLI
the user is already logged into; we never open a CLI's token or credential files (rule 3).
All examples use **invented values**.

The Rust readers follow this contract. The "confirmed" notes say what AgenticOS saw on
Windows; this repository's tests use the invented samples below, not a live account.

Common rules for every reader:

- Start the process hidden (`CREATE_NO_WINDOW`), `shell: false`, with a timeout (Claude
  and Antigravity 45 s, Codex 20 s, Grok 30 s). On Windows, `.cmd` shims from npm need to be
  run through `cmd.exe /d /s /c "<line>"`, and that line must reach `cmd.exe` raw
  (`raw_arg`): the standard argument quoting turns its quotes into `\"` and the shim never
  starts.
- The JSON-RPC readers (Codex, Grok) talk to a server that runs until its stdin closes.
  Once the answer is in, close stdin and stop the process (with its children: a shim
  leaves the CLI under `cmd.exe`). Never wait for it to exit on its own.
- Find the program by scanning `PATH` and `PATHEXT` in-process, plus the extra paths from
  the provider config. Do not spawn `where` (it can flash a console window).
- On failure keep the last good values, show a short reason on the provider row
  (`not installed`, `not logged in`, `no subscription`, `timeout`, `exit 1: <first stderr
  line>`), and write the full stdout/stderr to the log.
- The first read after app start can fail because the network or the CLI is not ready:
  retry after 1 and 3 minutes, then follow the normal interval. The same retries follow any
  later failure; the minutes count from the first failure in a row.
- The read ends when the CLI exits. A helper it started may keep stdout or stderr open for
  much longer: wait at most half a second for the rest of the output.

Normalized result (what every reader, built-in or configured, returns):

```json
{
  "provider": "claude-code",
  "plan": "Max",
  "updatedAt": "2026-01-01T10:00:00Z",
  "windows": [
    { "id": "five_hour", "label": "5 h window", "used": 0.62, "resetsAt": "2026-01-01T12:14:00Z" },
    { "id": "seven_day", "label": "Week", "used": 0.41, "resetsAt": "2026-01-04T16:00:00Z" }
  ],
  "money": [
    { "id": "extra", "label": "Extra usage", "currency": "USD", "spent": 7.6, "limit": 20, "balance": null, "resetsAt": "2026-02-01T00:00:00Z" }
  ]
}
```

`used` is a fraction 0–1. `money` is optional and appears only when the source reports
it: `spent` + `limit` for a spend cap, `balance` for prepaid credits. Never estimate money
from tokens.

## Claude Code

`claude -p /usage --output-format json --setting-sources project,local --no-session-persistence`

Answers locally, no model turn (`num_turns: 0`). Confirmed on Windows:

```json
{ "type": "result", "num_turns": 0, "local_command": "usage",
  "result": "You are currently using your subscription to power your Claude Code usage\n\nCurrent session: 26% used · resets Jan 1, 3:20am (Europe/Warsaw)\nCurrent week (all models): 80% used · resets Jan 3, 10am (Europe/Warsaw)" }
```

- Lines are `<label>: <number>% used`, then optional parts separated by ` · `. Newer CLI
  versions put the elapsed time first (`· 1h 5m of 5h · resets …`, `· day 3 of 7 · resets …`,
  confirmed on Windows on 2026-12-22), so take the part that starts with `resets`. "Current session" is the
  5-hour window, "Current week (all models)" the weekly one; "Current week (<family>)"
  is an extra weekly window labeled with that family.
- The reset text is a wall-clock time in the named time zone. Its wording changes between
  CLI versions and systems: `Jan 3, 10am`, `Jan 3 at 10am`, `Jan 3, 2027, 10am` (a year when
  it is not the current one) and a time alone (`10am`) are all read. Without a year, take the
  date nearest to now. A text the parser does not know keeps the percent and shows
  `unknown reset time: …` on the row. No reset text at all (an unused window) is normal.
- Without a Pro/Max login the same command prints a cost summary ("Estimated cost: …"):
  report `no subscription`, do not retry.
- **Money (unverified):** the status line data that Claude Code passes to a `statusLine`
  script documents an optional `rate_limits.spend_limit`. Whether `/usage` prints extra
  usage or spend as text is unknown. Stage 2: capture an anonymized `/usage` output from an
  account with extra usage enabled and parse it if present.

## Codex

`codex app-server`, JSON-RPC over stdio (one JSON object per line):

1. send `{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"ai-limits-desktop-counter","version":"1"}}}` and wait for its answer;
2. send `{"jsonrpc":"2.0","method":"initialized"}`;
3. send `{"jsonrpc":"2.0","id":2,"method":"account/rateLimits/read","params":{}}`; stop the process when the answer
   comes. Keep stdin open until then, or no answer arrives.

Confirmed on Windows (codex-cli 0.170):

```json
{"id":2,"result":{"rateLimits":{"limitId":"codex",
  "primary":{"usedPercent":0,"windowDurationMins":300,"resetsAt":1767261600},
  "secondary":{"usedPercent":3,"windowDurationMins":10080,"resetsAt":1767700000},
  "planType":"plus"}}}
```

`primary` is the 5-hour window, `secondary` the weekly one (`windowDurationMins` decides
the label), `resetsAt` is epoch seconds. **Money (unverified):** the answer may carry a
credits object (balance, unlimited flag). Stage 2 must check it on real output.

## Antigravity

The read sets `AGY_CLI_DISABLE_AUTO_UPDATE=true` (a provider's `env` entry of that name
wins), so `agy` does not start its updater, whose console window flashed. Only `true` works.

`agy --print /usage --output-format json`: no model turn. The JSON can be surrounded by
banner lines; take the outermost `{…}` or the first line that parses. Confirmed on Windows
(agy 1.5.12):

```json
{ "status": "SUCCESS", "command": { "name": "usage", "data": { "groups": [
  { "name": "Gemini Models", "buckets": [
    { "id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.97, "reset_time": "2026-01-05T00:00:00Z" },
    { "id": "gemini-5h", "window": "5h", "remaining_fraction": 0.96, "reset_time": "2026-01-01T15:00:00Z" } ] },
  { "name": "Other group", "buckets": [ { "id": "other-weekly", "window": "weekly", "remaining_fraction": 0.5, "reset_time": "…" } ] } ] } } }
```

`gemini-5h` and `gemini-weekly` fill the standard windows; other buckets become extra
windows labeled with their group name. Do not hard-code model names. No money known.

## Grok

`grok agent stdio`, newline-delimited JSON-RPC 2.0: `initialize` (with `protocolVersion: 1`
and `clientCapabilities`), then `authenticate` with `params.methodId` taken from the
`authMethods` of the `initialize` answer (`grok.com` when offered; reuses the CLI's own
login, takes a few seconds; newer CLIs answer it with `-32601` Method not found and need
no call, so go on), then `_x.ai/billing`; each request waits for the previous
answer. Confirmed on Windows (Grok Build 1.0.89).

The answer varies; accept, in this order:

- `subscriptionUsage.windows[]` or `windows[]` with `usedPercent`/`used_percent`, `id`
  (`5h` → 5-hour window, otherwise weekly) and `resetsAt`;
- `rate_limits.five_hour|primary` and `rate_limits.seven_day|secondary|weekly`;
- `creditUsagePercent` with `currentPeriod`/`billingCycle` (`start`, `end`) as the weekly
  window; an active period with the percent omitted means 0%.
- Plan: `subscription_tier_display`, `subscription_tier`, `plan_type`.
- **Not shown as money:** `onDemandUsed.val` / `onDemandCap.val` and
  `usage.totalUsed.val` / `monthlyLimit.val` look like amounts, but the unit (dollars or
  cents) is not confirmed. This build does not display them.

## AgenticOS bridge

When AgenticOS is open, the widget does not spawn the CLIs. It polls
`http://127.0.0.1:{port}` only (stable `7700`, testing `7701`):

- `GET /api/instance` — `instance`, `label`, and the in-memory refresh token.
- `GET /api/limits` — harness map. Windows use `used` (0–1, or 0–100) and `resetsAt`.
  A `model` field is dropped and never shown.
- `GET /api/limits-status` — last attempt. `not-installed` hides the row,
  `no-subscription`, `timeout` and `no-login` become the short reasons in the UI.
  A newer failure keeps the last good windows.
- `POST /api/limits-refresh` with header `x-aos-token` and `{ "harness": "<id>" }` —
  only for a manual refresh, and only that endpoint.

Money is mapped only from a `money` array, or from a `spend_limit` window that itself
contains `currency` and either `balance` or both `spent` and `limit`. A used-percent
without those amounts stays a percent window, not a dollar row.

## What this build shows

- Claude: percent lines become windows. "Current session" is the 5-hour window, "Current
  week (all models)" is the week, and "Current week (family)" is an extra week labeled
  "Week · family" using the family text from the line. A reset clock is interpreted in the
  named zone. "Estimated cost" with no "% used" is "no subscription": the row stays on
  that message and is not retried until a manual refresh. No spend line is invented.
- Codex: `usedPercent` and `windowDurationMins` (300 → 5 hours, 10080 → week). `planType`
  is title-cased. Credits become money only when the payload has a currency string plus a
  balance, or spent and a limit.
- Antigravity: `remaining_fraction` is what is left, so used is one minus that.
  `gemini-5h` and `gemini-weekly` are the standard windows. Other buckets use the group
  name. No money.
- Grok: the three shapes above. On-demand and monthly totals are not shown as money.
- A generic `command` provider runs `command.args`, parses stdout as JSON, and maps it
  with the JSON pointers in `map`. A missing `map` is a visible message, not a crash.
- A missing program is "not installed" (hidden in the widget, noted in settings). Timeout,
  a non-zero exit, and "not logged in" keep the last good windows and mark them stale.
  "No subscription" clears the windows.
- Demo mode, and a connected AgenticOS bridge, skip the CLIs. The last CLI readings sit
  in `cache.json` in the user config folder and are drawn immediately on the next launch.

## Starting an idle 5-hour counter (opt-in)

With `startCounter.enabled` (default off) a `five_hour` window that has not started gets one
hidden "hi". Guards and reasons are in `docs/decisions.md` (2026-12-31). A window counts as
idle at 0% used with no countdown, or with a reset a full 5 hours ahead (a source may report
"now + 5 h" until something is used).

- **Claude Code:** `claude -p hi --output-format json --model haiku --tools= --strict-mcp-config --setting-sources project,local --no-session-persistence`
- **Codex:** `codex exec --skip-git-repo-check --ephemeral --ignore-user-config --sandbox read-only --json hi`
- **Antigravity:** `agy --print hi --output-format json` (with `AGY_CLI_DISABLE_AUTO_UPDATE=true`).
  It uses the model chosen in `agy`; with a model outside the Gemini group the Gemini window
  stays idle and the row says so.
- **Grok:** `grok -p hi --output-format json --max-turns 1 --no-memory` (only when a
  `five_hour` window is reported; weekly-only billing is skipped)

They run in an empty temp folder with the same hidden desktop and `loginFolders` as limit
reads, for at most 120 s (or `timeoutSeconds`, if longer). The Claude Code, Codex and Grok
options were checked against the CLIs' `--help`; no live message was sent from here.

## Not covered

Gemini CLI and Cursor have no official limits command; AgenticOS reads only their token
usage. They are out of scope unless the owner asks.
