# Decisions

Every section starts with its date: `## YYYY-MM-DD: <title>`. Newest at the bottom.

## 2026-12-08: A standalone widget that borrows AgenticOS's look and rules

The project is a small always-on-top widget for Windows with a tray icon, not a part of
AgenticOS. It reuses AgenticOS's limits panel design (`docs/design.md`) and its working
rules (`AGENTS.md`), adapted for a public repository. AgenticOS's code is private, so the
needed parts (tokens, meter CSS, CLI output formats) are written down in this repo instead
of linked.

## 2026-12-08: Tauri 2 + React + TypeScript, readers in Rust

Same frontend stack as AgenticOS, so the styles port directly; Tauri gives a small binary,
a tray, transparent always-on-top windows and an NSIS installer. The limit readers and the
scheduler live in the Rust backend, so the app needs no Node.js at run time and every
child process can be started hidden. Trade-off: the AgenticOS readers (Node) are ported,
not reused as code. Chosen by default in the planning session; the owner may change it
before stage 1 starts.

## 2026-12-08: Dollar amounts are shown when a source reports them

The one functional difference from AgenticOS, at the owner's request: next to the percent
windows, a provider card shows money (spend against a cap, or a credit balance). It is
shown only when the source reports it, in the source's currency, never estimated from
tokens. Which sources carry money is still unverified (see `docs/limit-sources.md`).

## 2026-12-08: Config files drive providers, tray menu, layout and themes

At the owner's request the widget must be easy for other people to adapt. Providers, the
tray menu, settings, layouts and themes are JSON files with shipped JSON Schemas
(`docs/configuration.md`). A generic `command` reader lets anyone add a provider without
code. Broken user files are skipped with a visible notice, never a crash.

## 2026-12-08: English only, including the UI

At the owner's request everything is in English: code, docs, config files and the UI.
Strings still live in one locale file, so a translation can be added later without
touching components.

## 2026-12-08: The public repository holds no personal data

Rule 1 in `AGENTS.md`. A pre-commit hook blocks keys, private e-mail addresses and Windows
user folders; screenshots and fixtures use demo or invented data only.

## 2026-12-08: MIT license

Chosen by the owner so that others may use, modify and share the widget with the
copyright notice kept. The copyright holder is the owner's GitHub login, not a personal
name, in line with the no-personal-data rule.

## 2026-12-08: AgenticOS bridge syncs the widget while a local instance is open

The owner asked for this with stage 1. When AgenticOS is listening on `127.0.0.1`
(stable `7700`, testing `7701`, overridable in settings), the widget reads
`GET /api/limits` and `GET /api/limits-status` and shows that payload. A manual
refresh `POST`s `/api/limits-refresh` with the instance token from `GET /api/instance`,
then reads the same payload back, so the widget and the dashboard stay on one read.
The token stays in memory, is never written to disk or the log, and is sent only to
that refresh endpoint. The app never opens a CLI credential file for this. If several
instances answer, the preferred one wins (default stable) and the others are named in
settings. Demo mode ignores the bridge numbers so screenshots stay fixed. Dollar
amounts are shown only when the payload includes `currency` plus a balance or a spent
amount and a limit. CLI readers remain stage 2 and must not run a second read while
the bridge is connected.

## 2026-12-08: The running app shows the build number, not a git branch

`config/version.json` starts at `261208.0`. Tauri's package version stays `0.0.0`
because this project does not use semver. The window shows the build number from
`version.json`. A merge to `main` titled `Release build-YYMMDD.X` is tagged
`build-YYMMDD.X` by `.github/workflows/tag.yml`. The workflow does not bump the number.

## 2026-12-08: Demo data is off unless someone turns it on

Outside demo mode the widget shows "no data yet" until AgenticOS (or, in stage 2, a
CLI) answers. The shipped demo fixture is invented and frozen at `2026-01-01T10:00:00Z`
so the reset text does not drift. Playwright drives that fixture in a browser. The
desktop window, tray, docking and a live AgenticOS were not part of that check.

## 2026-12-09: CLI readers, a scheduler, and a user-folder cache

Stage 2 reads Claude Code, Codex, Antigravity, and Grok through the official CLI commands
in `docs/limit-sources.md`, plus a generic command provider mapped with JSON pointers.
The parsers are pure and tested with invented fixtures. The shell starts each process
hidden and writes the full output to the user log. The first paint only probes the
AgenticOS bridge, so a CLI timeout cannot freeze the window. A background pass runs a
provider when it is due. Failures retry after 1 and 3 minutes, then follow the interval
while automatic refresh is on. "No subscription" is held until a manual refresh. Demo
mode and a connected bridge skip the CLIs. The last row, including the next due time, is
stored in `cache.json` in the user config folder.

## 2026-12-09: Money needs a currency, and Grok on-demand amounts stay hidden

Codex credits are shown only when the payload includes a currency string plus a balance
or both spent and a limit. Grok's on-demand and monthly totals are not shown, because
the unit is not confirmed. Claude's "Estimated cost" text is the no-subscription signal,
not a dollar row. Nothing is estimated from tokens.

## 2026-12-09: Three built-in layouts, no layout file

`compact`, `cards`, and `minimal` already shipped with stage 1 and are the whole set.
`docs/configuration.md` had mentioned `layouts/*.json` for stage 3 without a schema, so
no layout plugin was added.

## 2026-12-09: Start with Windows writes the current user's Run key

On Windows the shell writes or deletes the value `AI Limits Desktop Counter` under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. The command is `current_exe()`,
quoted when the path contains a space, so a dev build and an installed build each
register the binary that is actually running. The registry call is compiled only for
Windows. Elsewhere the setting is saved and the log says it applies only on Windows.
The NSIS bundle names the publisher `kte-source`. The installer stays unsigned.
