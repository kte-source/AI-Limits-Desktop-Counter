# AI Limits Desktop Counter — project instructions

Read this file and `docs/decisions.md` before starting. Before finishing, update the
status here and record new decisions (every section in `docs/decisions.md` starts with its
date: `## YYYY-MM-DD: <title>`). The visual spec is `docs/design.md`, the limit sources are
described in `docs/limit-sources.md`, the configuration and modding format in
`docs/configuration.md`.

## What this is

A tiny desktop widget for Windows that stays in a screen corner, on top of other windows,
and shows what is left of AI subscription limits (Claude Code, Codex, Antigravity, Grok,
and any provider someone adds through a config file): the 5-hour and weekly windows as
percent left, plus the **dollar amount** (spend, credits, extra usage) wherever a source
reports one. It has a tray icon with its menu and a settings window. The look is taken
from the subscription limits panel of the owner's AgenticOS project
(`docs/reference/agenticos-limits-panel.png`, demo data).

It is meant for other people too: everything a user may want to change (providers,
tray menu, refresh, layout, theme) lives in plain config files, so they can adapt it and
add features without rebuilding the app.

## Rules we never break

1. **The repository is public. No personal data, ever, also by accident.** No e-mails,
   account, organization, team or session ids, user names in paths (`C:\Users\<name>`),
   plan names tied to a real person, real usage numbers or tokens. Command output, logs and
   screenshots the owner pastes often contain them: replace such values with made-up ones
   (`xxx`, `C:\Users\me`, an invented UUID) or leave them out before anything goes into
   code, tests, docs, fixtures or a commit message. Screenshots in the repo show demo data
   only. `.gitignore` and `.githooks/pre-commit` enforce part of this
   (`git config core.hooksPath .githooks`); the rest is on you. If you find personal data
   already in the repo, tell the owner and fix it on a branch; do not rewrite history
   without the owner's decision.
2. **Only code, templates, default config files and docs go into the repo.** User
   settings, cached limits, logs and keys stay in the user's app data folder.
3. **We do not read login tokens.** The app never opens a CLI's stored login (tokens,
   cookies, credential files) and never calls undocumented provider APIs with it. Data comes
   from official CLI commands, status lines and logs (see `docs/limit-sources.md`). Repo
   specific exceptions are listed here and nowhere else: none. A user-defined provider in a
   config file runs whatever command its author wrote; the default configs we ship follow
   this rule.
4. **Never hide errors.** A failed refresh shows a short reason in the widget (on the
   provider's row) and the full output goes to the log file and the console.
5. **Never claim something works on Windows if you only checked it on Linux.** Cloud
   sessions have no Windows, tray or real CLIs with logins. Say plainly what is untested.
6. **Looks come first.** Check every UI change on a Playwright screenshot (demo data)
   before handing it over. The visual language follows `docs/design.md`.
7. **No console window flashes.** Every child process (CLI reads, PATH lookups) starts
   hidden (`CREATE_NO_WINDOW` on Windows). AgenticOS learned this the hard way.
8. **No surprise network calls.** The app itself talks only to the CLIs it runs. No
   telemetry, no update pings unless the owner decides otherwise.

## Code conventions

- **Everything is in English:** code, comments, tests, commits, docs, config files and the
  UI. UI strings still live in one locale file (`en`), never hard-coded in components, so
  someone can add a translation later.
- **Stack (decision 2026-12-08):** Tauri 2 (Rust) + React + TypeScript + Vite, the same as
  AgenticOS's interface, so its styles port directly. Limit readers and the scheduler live
  in the Rust backend; the frontend only draws.
- **Colors, typography and animations only in the design tokens file** (`tokens.css`,
  values from `docs/design.md`). Themes are `[data-theme]`; provider colors come from the
  provider's config.
- **Config over code.** Providers, the tray menu, widget layout and themes are data files
  validated by a JSON Schema shipped in the repo (`docs/configuration.md`). A broken user
  file never crashes the app: it is skipped with a visible notice and a log line, and the
  defaults stay.
- **Provider readers are pure parsers with tests.** Fixtures are invented values shaped
  like real output.
- **Never show made-up numbers.** Outside demo mode, a provider without data shows a "no
  data" state. A dollar amount appears only when the source reports it; it is never
  estimated from tokens.
- Keep model identifiers out of commits, code and PR descriptions. The UI never hard-codes
  model version numbers.
- Commits follow Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`,
  `chore:`).

## How to check

- `npm run typecheck` — TypeScript
- `npm run build` — production bundle
- `cargo test --workspace` — config, bridge, dock math, command quoting, CLI parsers,
  scheduler, cache, startup command quoting
- `npm run shots` — Playwright checks and screenshots of the widget and settings in demo
  mode (needs the build, and Chromium via `npx playwright install chromium`)

The desktop window, tray, transparent always-on-top behavior, docking on a real monitor,
and a live AgenticOS are not covered by these commands. They need Windows.

## Workflow

- `main` holds releases, `dev` is integration, every task gets its own short branch
  (`task/<what>`, `fix/<what>`; AI sessions use their own prefix, e.g. `claude/*`,
  `codex/*`, `cursor/*`). One branch = one AI at a time.
- **Every task starts on a new branch.** Commit straight to `dev` or `main` only when the
  owner asks for it in that task.
- **Push the finished branch, then stop.** Merge into `dev` or `main` only when the owner
  asks, with green tests and an updated copy of this file. PRs only when the owner asks.
- **Version naming** (same as AgenticOS): `config/version.json` holds `build` as
  `YYMMDD.X`; `X` counts merges to that branch on that day from `0`. The shown label is
  `build-YYMMDD.X` on `main`, `dev-YYMMDD.X` on `dev`, the branch name elsewhere. Every
  merge to `dev` or `main` bumps `build` in the merge commit; a merge to `main` is titled
  `Release build-YYMMDD.X`. Tags are created only by the tag workflow (to be added in
  stage 1), never by hand. No semver.
- Wishes and to-dos go only into "Open issues" below. Do not create other tracking files.

## Plan

| Stage | Scope | Status |
|---|---|---|
| 0 | Project rules, plan, visual spec, limit source notes, config format, personal data guard | done, on `main` |
| 1 | App skeleton: Tauri 2 window (frameless, transparent, always on top, movable, resizable, remembers position and size, docks to a chosen corner), tray icon and menu built from `tray.json`, settings window, design tokens and the limit card ported from `docs/design.md`, demo data, config loading with schema validation, version label, tag workflow, Windows build in CI, AgenticOS bridge (sync from the local dashboard when it is open) | done on `cursor/stage-1-skeleton-4099`, not merged |
| 2 | Real data: Rust readers for Claude Code, Codex, Antigravity and Grok through their official CLIs (hidden processes, timeouts, short error on the row, full log), the generic command provider from config, dollar amounts where reported, scheduler with enable toggle and interval (5/10/15/30/60/120 min or custom 1–1440, default 15), manual refresh, last values cached in app data | done on `cursor/stage-2-and-3-4099`, not merged |
| 3 | Polish and ship: themes, motion levels, low-limit warning, start with Windows, compact and full layouts, installer (NSIS), README for users and modders, Windows verification checklist run by the owner | done on `cursor/stage-2-and-3-4099`, not merged. Themes, motion, low-limit warning, and the three layouts already shipped in stage 1. The Windows checklist is written for the owner to run; it has not been run here |

## Status (keep updated)

- 2026-12-09, `cursor/stage-2-and-3-4099`: stages 2 and 3, branched from stage 1, not merged.
  CLI readers (Claude Code, Codex, Antigravity, Grok, generic command), scheduler, user
  `cache.json`, start-with-Windows Run key (Windows-only code path), NSIS publisher
  fields, user and modder README, Windows checklist. Checked here: `cargo test --workspace`
  (53 tests in `ai-limits-core`),
  `npm run typecheck`, `npm run build`, Playwright screenshots of the demo widget and
  settings. Not checked: the Windows window, tray, docking, registry, hidden child
  processes on Windows, the NSIS installer, a live CLI, and a running AgenticOS.
- 2026-12-08, `cursor/stage-1-skeleton-4099`: stage 1 app skeleton and the AgenticOS bridge.
  Tauri 2 shell, widget (compact, cards, minimal), settings, demo fixtures, JSON Schema
  config loading, tray menu, version label `261208.0`, tag workflow, Linux and Windows CI.
  Checked here: `cargo test` (28 at the time), `npm run typecheck`, `npm run build`,
  Playwright screenshots of the demo widget and settings. Not checked: the real Windows
  window, tray, docking, hidden child processes, and a running AgenticOS. CLI readers
  landed in stage 2; while the bridge is connected they do not run a second read.
- 2026-12-08, `claude/project-thread-4axfvt`, fast-forwarded into `main` at the owner's request
  (no version bump or tag: `config/version.json` and the tag workflow come in stage 1): stage 0. Repository rules (adapted from
  AgenticOS), the plan above, `docs/design.md`, `docs/limit-sources.md`,
  `docs/configuration.md`, `docs/decisions.md`, a reference screenshot of the AgenticOS
  limits panel with demo data, `.gitignore`, `.gitattributes` and the pre-commit personal
  data guard, MIT `LICENSE`. No app code yet: other AI sessions build it, starting with stage 1.

## Open issues

- **Dollar amounts on a live CLI:** parsers show Codex credits only when a currency is
  present, and they do not show Grok on-demand totals or invent a Claude spend line. The
  field names are still not confirmed on real (anonymized) output. See
  `docs/limit-sources.md`.
- **Claude Code without Pro/Max:** the parser treats "Estimated cost" without "% used" as
  "no subscription" and does not retry. A live CLI has not been run here.
- **AgenticOS bridge, live check:** the client is implemented and tested against a fake
  local server. It has not been pointed at a running AgenticOS. Confirm ports `7700` and
  `7701` and that a manual refresh updates both the dashboard and the widget.
- **Code signing:** an unsigned installer triggers SmartScreen. Decide later.
- **Logins per folder:** AgenticOS keeps a separate CLI login per instance
  (`CODEX_HOME`, Claude config folder). The widget uses the CLIs' default folders unless a
  provider config sets environment variables.
