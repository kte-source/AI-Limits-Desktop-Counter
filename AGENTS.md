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
  `Release build-YYMMDD.X`. Tags and GitHub Releases are created only by the release
  workflow (`.github/workflows/release.yml`, which also attaches the Windows executable),
  never by hand. No semver.
- **CI checkout:** `actions/checkout` cannot fetch this SHA-256 repository. Workflows
  check out with `git init --object-format=sha256` and a fetch; copy that step into new
  jobs.
- Wishes and to-dos go only into "Open issues" below. Do not create other tracking files.

## Plan

| Stage | Scope | Status |
|---|---|---|
| 0 | Project rules, plan, visual spec, limit source notes, config format, personal data guard | done, on `main` |
| 1 | App skeleton: Tauri 2 window (frameless, transparent, always on top, movable, resizable, remembers position and size, docks to a chosen corner), tray icon and menu built from `tray.json`, settings window, design tokens and the limit card ported from `docs/design.md`, demo data, config loading with schema validation, version label, tag workflow, Windows build in CI, AgenticOS bridge (sync from the local dashboard when it is open) | done on `cursor/stage-1-skeleton-4099`, not merged |
| 2 | Real data: Rust readers for Claude Code, Codex, Antigravity and Grok through their official CLIs (hidden processes, timeouts, short error on the row, full log), the generic command provider from config, dollar amounts where reported, scheduler with enable toggle and interval (5/10/15/30/60/120 min or custom 1–1440, default 15), manual refresh, last values cached in app data | done, on `main` since `build-261209.3`; untested with live CLIs on Windows |
| 3 | Polish and ship: themes, motion levels, low-limit warning, start with Windows, compact and minimal layouts, installer (NSIS), README for users and modders, Windows verification checklist run by the owner | done, on `main` since `build-261209.3`. Themes, motion, low-limit warning, and the two layouts shipped in stage 1. The Windows checklist is written for the owner to run; it has not been run here |

## Status (keep updated)

- `build-261210.6` (merged into `main` under the owner's standing "push
  to main" rule), `claude/release-exe-updates`: **released builds on `main`, source builds elsewhere, update from the
  widget**. CI checks out the SHA-256 repository itself (every workflow had failed at
  `actions/checkout`). `release.yml` (replaces `tag.yml`) builds the Windows executable
  for a `Release build-YYMMDD.X` commit and publishes it with its `.sha256` as the GitHub
  Release of that name. `Setup.cmd` and `Update-Stable.cmd` on `main` download it into
  `bin\` (`scripts/get-release.ps1`, no build tools); other branches build and copy to
  `bin\`; `Start.cmd` runs `bin\`. The widget asks GitHub for a newer build 20 s after
  start and every 6 h (`checkUpdates`); an **Update** button (⇧) appears before Refresh,
  in the window header and on the bar, with a soft glow; a release build replaces its own
  executable and restarts, a source build opens a terminal with `scripts/update.mjs
  <branch>`. New installs start as the strip above the taskbar. Checked here: `cargo test
  --workspace` (update parsing, build compare, executable swap), `npm run test:scripts`,
  typecheck, build, Playwright shots (`update.png`, `update-failed.png`,
  `bar-update.png`, the strip stays centered), CI checkout on Linux and Windows.
  **Untested on Windows:** `get-release.ps1`, the new `Setup.cmd`/`Start.cmd`/
  `Update-Stable.cmd` paths, the self-replace and restart, the terminal update of a
  source build, and the first real release run (it happens on the merge).
- `build-261210.5` (merged into `main` under the owner's standing "push to main" rule),
  `claude/strip-app-bar`: the strip above the taskbar is registered as a Windows **app
  bar** (`SHAppBarMessage`), so maximized and snapped windows stop above it like they do
  for the taskbar. The space is given back on undock, switching to the bar over the
  taskbar, hide and quit; the full-screen step-back poll now covers the strip too. Band
  math (`strip_band`, `settle_band`) has tests. Checked here: `cargo test --workspace`,
  `cargo check` for the Windows MSVC target, typecheck, build, Playwright shots.
  **Untested on Windows:** the registration itself, maximized and snapped windows, the
  release on undock, hide and quit, and a restart after a crash.
- `build-261210.4` (merged into `main` under the owner's standing "push to main" rule),
  `claude/center-taskbar-strip`: the owner liked the above-taskbar strip and asked for its
  text centered. The strip is a three-column grid; the line sits in the middle column and
  the left column is kept as wide as the buttons (measured), so the line is centered on the
  screen. The Playwright check fails when the line is more than 2 px off center (1920 px
  strip). **Untested on Windows.**
- `build-261210.3` (merged into `main` under the owner's standing "push to main" rule),
  `claude/project-thread-g7kpjm`: in compact, a model group's name left a tall gap under
  it on Windows (its 7em flex basis became its height in the column). Fixed, and the
  Playwright fit check now fails when a group name is taller than one line. **Untested
  on Windows.**
- `build-261210.2` (merged into `main` under the owner's standing "push to main" rule),
  `claude/project-thread-g7kpjm`: the owner's screenshots showed Google's extra model
  group ("Claude and GPT models · 5h …") running off the right edge in minimal, and empty
  space under the rows. Model groups (`<group> · <window>` labels) now get their own line
  in minimal (group name, then 5h / Week), a heading over their meters in compact and an
  initials-tagged block on the docked bar; minimal numbers wrap instead of overflowing.
  **Fit height** (`window.autoHeight`, default on, settings and tray): the window takes
  its content's height through `fit_height`, keeping the docked edge; only the side edges
  resize while it is on. A **minimize button** (−) next to the dock button, also on the
  bar, hides the widget (`hide_widget`); the tray brings it back. New test: every command
  has a `build.rs` entry and an `allow-*` permission (the missing ones were caught only by
  running the app). Checked here: `cargo test --workspace`, `cargo check` for the Windows
  MSVC target, typecheck, build, `npm run test:scripts`, Playwright shots (`fit-*.png`,
  exact fit at zoom 1, 1.25 and 1.5) and the real app under Xvfb (a bottom-right window
  went from 420 to 264 px with its bottom edge kept). **Untested on Windows:** the fit
  at other DPI scales, the hide button and tray restore, and live Antigravity group data.
- `build-261210.1` (merged into `main` under the owner's standing "push to main" rule),
  `claude/project-thread-gd2xqx`: a **dock button** (⇲) next to Refresh, and "Dock to the
  taskbar" in the tray and settings, turns the widget into one line at the bottom of the
  screen; ⇱ undocks and restores the previous size, position and corner (`window.json` is
  not touched while docked). `window.taskbarPlace` `on-taskbar` (default) draws the bar
  over the empty part of a bottom taskbar, left of a centered taskbar's icons, as a topmost
  window (no taskbar widget API on Windows 11); a Windows-only 250 ms poll puts it back
  above the taskbar after a taskbar click and behind full-screen apps. `above-taskbar` is a
  work-area-wide strip (also the fallback without a bottom taskbar). The bar is dragged
  sideways only (`drag_bar`), its ends resize it, its spot is in `taskbar.json`. Checked
  here: `cargo test --workspace` (bar geometry tests), `cargo check` for the Windows MSVC
  target, typecheck, build, `npm run test:scripts`, Playwright shots (`bar-*.png`), and the
  real app under Xvfb (docked as a 1920×32 strip at the bottom, the fallback, with
  `window.json` kept). **Untested on Windows:** the bar over the real taskbar, the
  topmost poll and full-screen step-back, the default spot next to the Start button and
  Widgets, sideways drag, other DPI scales; see `docs/windows-checklist.md`.
- `build-261210.0` (merged into `main` under the owner's standing "push to main" rule),
  `claude/project-thread-ekj2vi`: one-click **Install** and **Log in** buttons in a
  provider's setup panel, like AgenticOS's Help view. Provider files get
  `setup.installCommand` and `setup.loginArgs`; the backend opens a visible terminal
  (`cmd /k`, `CREATE_NEW_CONSOLE`) with the command from the config, shows the exact command
  in the panel, a short reason under the buttons on failure and the full line in the log.
  Before each CLI read and setup step the widget adds the registry PATH (Windows), so a CLI
  installed from the panel is found without a restart; a `paths` entry may now name the
  program file. Checked here: `cargo test --workspace`, `cargo check` for the Windows MSVC
  target, typecheck, build, Playwright shots (`provider-setup.png`,
  `provider-setup-run.png`). **Untested on Windows:** the terminal window itself, winget,
  npm and the xAI PowerShell installer, `claude auth login`, `codex login`, the registry
  PATH refresh.
- `build-261209.3` (merged into `main` at the owner's request), Cursor's
  `cursor/stage-2-and-3-4099` (stages 2 and 3) merged with `main` on
  `claude/project-thread-nylalb`. The branch was cut from stage 1 before the 261208/261209
  fixes; the merge keeps `main`'s first `snapshot` answering from memory (the branch
  probed AgenticOS synchronously on the first paint again), the async settings window with
  its error notice, the start log line, and adds the CLI scheduler's wait. Provider setup
  text no longer says direct CLI reading is "not built yet", and docs no longer list the
  removed `cards` layout. Checked here: `cargo test --workspace`, typecheck, build,
  `npm run test:scripts`, Playwright shots. **Untested on Windows:** every CLI read (hidden
  processes, timeouts, real output shapes), the Run key, the NSIS installer; see
  `docs/windows-checklist.md`.
- `build-261209.2` (merged into `main` at the owner's request), `claude/project-thread-y76w5p`:
  the owner reported that clicking a provider opened the settings window and then the whole
  app hung. Cause: `open_provider_setup` was a synchronous Tauri command, which runs on the
  main thread, and creating a webview window there deadlocks on Windows. It is now `async`;
  a failed settings window shows a notice and a log line instead of being ignored, and
  `src-tauri/tests/sync_commands.rs` fails if a synchronous command opens a window. Checked
  here: `cargo test --workspace` (the new test fails on the old code). **Untested on
  Windows**; Linux never showed the hang.
- `build-261209.1` (merged into `main` at the owner's request), `claude/update-any-key`: the
  update scripts end with "Press any key to close." (one key press, like `pause` in
  `Setup.cmd`) instead of waiting for Enter. Checked on Linux in a pseudo-terminal.
  **Untested on Windows.**
- `build-261209.0` (merged into `main` at the owner's request), `claude/project-thread-fe7f2y`: fixes from the owner's
  first Windows test with demo data. Right-click on the widget opens the tray menu; compact
  and minimal name each window next to its percent ("5h", "Week"); the `cards` layout is
  removed (old settings load as compact, old tray menus drop the option); thin
  accent-colored scrollbars; resize handles drawn in the transparent border (12 px edges,
  18 px corners, resize cursors); clicking a provider's name opens settings at its setup
  steps (source now, AgenticOS, direct CLI marked "not built yet", install and login text
  from the new optional `setup` in provider files, usage link); "Margin" is now "Gap from
  screen edge", equals the visible gap (the 8 px border is subtracted) and is disabled
  while Dock is Free. Checked here: typecheck, build, `cargo test --workspace` (31),
  Playwright checks and screenshots, and the real app under Xvfb on Linux (right-click
  menu shows the tray items, a corner drag resized the window, a name click opened
  settings at that provider, top-left dock with gap 12 put the panel 12 px from the edge,
  an old `cards` setting loaded as compact). **Untested on Windows:** the context menu on
  the transparent window, resize handles and cursors in WebView2, the dock gap at other
  DPI scales.
- `build-261208.4` (merged into `main` at the owner's request), `claude/project-thread-nxd620`: update from a script, the same as AgenticOS and
  RPG-Narrator. `Update-Stable.cmd` (main), `Update-Dev.cmd` (dev) and
  `Update-Test-Branch.cmd` (pick a branch; merged ones hidden) run `scripts/update.mjs`:
  fetch the branch, stash local edits to tracked files, check it out, `npm ci` only when the
  lock file changed, close the running widget, build (`build.log`), start it again, print
  `build-X -> build-Y` or "already at". A ZIP folder becomes a SHA-256 clone on the first
  run. Short reason on screen, full log in `update.log`. Checked here: `npm run
  test:scripts` (10 tests with real git repos) and a real run on a copy of `main` unpacked
  like a ZIP (fetch from GitHub, `npm ci`, full Tauri build, second run says "already at").
  **Untested on Windows:** the `.cmd` files, closing and restarting the widget
  (PowerShell `Stop-Process`), Git for Windows with this SHA-256 repository, and the `.cmd`
  rewriting itself during the update.
- `build-261208.3` (merged into `main` at the owner's request), `claude/project-thread-umsodf`: the owner reported unreadable settings on
  Windows (light text on a white window). Cause: the settings window had no page background
  (only the browser preview set one), so WebView2 painted white under the dark theme. The
  settings view now paints the theme's dark background with dark native controls, and the
  window is created with a dark background color. `npm run shots` checks the settings page
  without the browser background (`settings-desktop.png`). Checked here: typecheck, build,
  `cargo test --workspace`, Playwright screenshots. **Untested on Windows.**
- `build-261208.2` (merged into `main` at the owner's request, untested on Windows), `claude/project-thread-jr9enk`: the owner reported the widget stays on
  "Loading…" and starting is slow. Cause found and reproduced on Linux (Xvfb + gdb): the
  background check in `Host::sync` locked `model` twice when the config had not changed,
  so it deadlocked on its first run and every `snapshot` call waited forever. Fixed; the
  first `snapshot` call now answers from memory without waiting for the AgenticOS probe,
  the two ports are probed in parallel, the window shows a visible error if the backend
  does not answer within 10 s (full error in the console), and `log.txt` records the start
  and how long the first check took. `Setup.cmd` now shows the build progress live and
  writes it to `build.log`. The version test no longer pins a build number. Checked here:
  `cargo test --workspace`, typecheck, build, the real app under Xvfb (log shows the first
  check finishing) and a Playwright shot of the timeout message. **Untested on Windows**,
  including the new `Setup.cmd` build step (PowerShell `Tee-Object`).
- 2026-12-08, `claude/setup-fix`: the owner reported `Setup.cmd` "does nothing". Cause not
  known (no output was seen). Rewritten without parenthesised blocks (the `%ProgramFiles(x86)%`
  path is a known `cmd` pitfall), prints `[ok]` / `[missing]` for each check, writes
  `setup.log` and shows its last lines on failure. Still untested on Windows.
- 2026-12-08, `claude/setup-script` (based on `cursor/stage-1-skeleton-4099`): `Setup.cmd`
  and `Start.cmd` in the repository root, same convention as AgenticOS (double-click, no
  typed commands). Setup checks Node.js, Rust and the C++ build tools (offers winget
  installs), runs `npm ci` and `npm run tauri -- build --no-bundle`; Start runs
  `target\release\ai-limits-desktop-counter.exe` (runs Setup first if it is missing).
  **Untested:** both scripts were written on Linux and never run on Windows.
- 2026-12-09, `cursor/stage-2-and-3-4099`: stages 2 and 3, branched from stage 1, merged into `main` as `build-261209.3`.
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

- **Release and self-update, live check:** the first `release.yml` run (on the next
  `Release` commit) must publish the executable; then check on Windows that `Setup.cmd`
  downloads it, that the Update button appears for an older build and that the swap and
  restart work. `gh release create --target` with a SHA-256 commit id is untested.
- **Dollar amounts on a live CLI:** parsers show Codex credits only when a currency is
  present, and they do not show Grok on-demand totals or invent a Claude spend line. The
  field names are still not confirmed on real (anonymized) output. See
  `docs/limit-sources.md`.
- **Claude Code without Pro/Max:** the parser treats "Estimated cost" without "% used" as
  "no subscription" and does not retry. A live CLI has not been run here.
- **AgenticOS bridge, live check:** the client is implemented and tested against a fake
  local server. It has not been pointed at a running AgenticOS. Confirm ports `7700` and
  `7701` and that a manual refresh updates both the dashboard and the widget.
- **Antigravity install command:** no documented Windows one-liner was readable, so the
  panel offers "Open install page" instead of an Install button. Add `installCommand` when
  Google documents one.
- **Taskbar bar spot:** the default spot on the taskbar is a guess (176 px for the Widgets
  button, 230 px kept free before the centered icons). Finding the Start button through UI
  Automation would place it exactly; decide after the owner's Windows test.
- **Code signing:** an unsigned installer triggers SmartScreen. Decide later.
- **Logins per folder:** AgenticOS keeps a separate CLI login per instance
  (`CODEX_HOME`, Claude config folder). The widget uses the CLIs' default folders unless a
  provider config sets environment variables.
