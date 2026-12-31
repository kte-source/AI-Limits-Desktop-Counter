# AI Limits Desktop Counter — project instructions

Read this file and `docs/decisions.md` before starting. Before finishing, update the
status here, add an entry to `CHANGELOG.md` and record new decisions (every section in
`docs/decisions.md` starts with its date: `## YYYY-MM-DD: <title>`). `CHANGELOG.md` is the
history of builds: do not read it at the start, look it up only when you need to know what
changed or when. The visual spec is `docs/design.md`, the limit sources are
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
   hidden (`CREATE_NO_WINDOW` on Windows), and limit reads start on an invisible desktop
   (`readers/spawn.rs`) so helpers a CLI starts itself stay hidden too. AgenticOS learned
   this the hard way.
8. **No surprise network calls.** The app itself talks only to the CLIs it runs. No
   telemetry. The one exception, decided by the owner on 2026-12-10: the update check to
   `api.github.com` and the download of a release the user clicked Update for
   (`checkUpdates`, can be turned off; see `docs/decisions.md`).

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
- `cargo test --workspace` — config, bridge, dock math, command and terminal quoting, CLI
  parsers, scheduler, cache, startup command quoting
- `npm run test:scripts` — the update script (`scripts/update.mjs`) against real git
  repositories in a temp folder
- `npm run shots` — Playwright checks and screenshots of the widget and settings in demo
  mode (needs the build, and Chromium via `npx playwright install chromium`)
- `npm run shots:readme` — regenerates the README showcase screenshots in
  `docs/screenshots/` from the built app in demo mode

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
- **`dev` first, then `main` (owner's rule, 2026-12-12).** A finished branch goes into
  `dev`; `main` only ever gets a release of `dev`. Never merge a task branch straight
  into `main`.
- **Version naming** (same as AgenticOS): `config/version.json` holds `build` as
  `YYMMDD.X`; `X` counts merges to that branch on that day from `0`. The shown label is
  `build-YYMMDD.X` on `main`, `dev-YYMMDD.X` on `dev`, the branch name elsewhere. Every
  merge to `dev` or `main` bumps `build` in the merge commit; a merge to `main` is titled
  `Release build-YYMMDD.X`. Tags and GitHub Releases are created only by the release
  workflow (`.github/workflows/release.yml`, which also attaches the Windows executable),
  never by hand. No semver.
- **CI checkout:** `actions/checkout` cannot fetch this SHA-256 repository. Workflows
  check out with `git init --object-format=sha256` and a fetch; copy that step into new
  jobs.
- Wishes and to-dos go only into "Open issues" below. Do not create other tracking files
  (`CHANGELOG.md` is history, not a to-do list).

## Keeping this file small

This file is loaded in every session, so it holds only the current state and the rules.

- **Status** is replaced, never appended to: the latest release, what is built, what is not
  yet seen working on Windows.
- **History** goes to `CHANGELOG.md` (newest on top), **decisions** to `docs/decisions.md`.
- There is no size limit, and nothing important is cut to save space. There is a warning
  threshold: when this file passes about **400 lines or 30 KB**, whichever comes first, tell
  the owner its current size and ask whether to clean up. Never trim it on your own because
  of its size.

## Status (current state only: replace, do not append)

- Latest release: `build-261231.5`: opt-in automatic start of idle 5-hour counters, with a hard
  cap and failures kept on the row. `build-261231.4`: a CLI's leftover helper process no longer blocks limit
  reads, retries wait again, long output no longer crashes a read. `build-261231.3`: Setup's
  questions get the keyboard when an update starts it. `build-261231.2` added the test-build badge on `dev` and branch builds and moved the
  history to `CHANGELOG.md`. `build-261231.1` turned `agy`'s updater off for the
  widget's reads and added the build tools check to the update scripts.
- All planned stages are built and on `main`: widget and tray, limit readers, themes and
  layouts, installer, self-update. The owner confirmed on Windows that limits read without
  AgenticOS and that the Claude Code countdown is back.
- **Not yet seen working on Windows** (older items are in `docs/windows-checklist.md`): no
  `agy` updater window, the build tools check and `Setup.cmd tools`, the test-build badge,
  the strip after the screens wake, theme switching and opacity, Check for updates, a login
  into a custom folder, display sleep recovery, Bring back widget, and opt-in auto-start of
  idle 5-hour counters on live CLIs.

## Open issues

- **5h counter auto-start, live check:** no message was sent to a real CLI yet. Check on
  Windows, per provider, that the countdown starts after the "hi", and what Codex and `agy`
  report as the reset time of a window that has not started. `log.txt` has the full output.
- **Widget lost after display sleep, root cause:** the owner saw the strip vanish, its
  space stay reserved and the tray menu do nothing while reads went on (event loop
  stopped). The 2026-12-19 fix recovers and restarts, but the cause is unknown: when it
  happens again, read `log.txt` for "has not answered for 10 s (last step: …)" and
  "displays:" lines.
- **Release and self-update, live check:** six releases (`build-261210.6` to
  `build-261212.0`) carry the executable and a matching `.sha256`. Still to check on
  Windows ("Releases and updates" in `docs/windows-checklist.md`): `Setup.cmd` downloads
  it, the Update button appears for an older build, the swap and restart work, and after
  a release with the 2026-12-19 fix the button does not come back.
- **Dollar amounts on a live CLI** (parked by the owner on 2026-12-19): parsers show Codex credits only when a currency is
  present, and they do not show Grok on-demand totals or invent a Claude spend line. The
  field names are still not confirmed on real (anonymized) output. See
  `docs/limit-sources.md`.
- **Claude Code without Pro/Max:** the parser treats "Estimated cost" without "% used" as
  "no subscription" and does not retry. A live CLI has not been run here.
- **AgenticOS bridge, live check:** the client is implemented and tested against a fake
  local server. It has not been pointed at a running AgenticOS. Confirm ports `7700` and
  `7701` and that a manual refresh updates both the dashboard and the widget.
- **Taskbar bar spot:** the default spot on the taskbar is a guess (176 px for the Widgets
  button, 230 px kept free before the centered icons). Finding the Start button through UI
  Automation would place it exactly; decide after the owner's Windows test.
- **Code signing:** an unsigned installer triggers SmartScreen. Decide later.
- **Antigravity login folder:** `agy` documents no variable for its login folder, so it
  has no Login folder field. Add `setup.loginFolder` to `antigravity.json` when Google
  documents one.
- **Console flash from `agy`'s updater, live check:** `claude/agy-updater-flash` turns the
  updater off for the widget's reads. The owner tests it on the laptop with Windows Terminal
  as the default terminal for at least 30 minutes before a merge.
