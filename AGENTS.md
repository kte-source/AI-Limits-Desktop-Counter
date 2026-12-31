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
- Wishes and to-dos go only into "Open issues" below. Do not create other tracking files.

## Plan

| Stage | Scope | Status |
|---|---|---|
| 0 | Project rules, plan, visual spec, limit source notes, config format, personal data guard | done, on `main` |
| 1 | App skeleton: Tauri 2 window (frameless, transparent, always on top, movable, resizable, remembers position and size, docks to a chosen corner), tray icon and menu built from `tray.json`, settings window, design tokens and the limit card ported from `docs/design.md`, demo data, config loading with schema validation, version label, release workflow, Windows build in CI, AgenticOS bridge (sync from the local dashboard when it is open) | done, on `main` since `build-261209.3` |
| 2 | Real data: Rust readers for Claude Code, Codex, Antigravity and Grok through their official CLIs (hidden processes, timeouts, short error on the row, full log), the generic command provider from config, dollar amounts where reported, scheduler with enable toggle and interval (5/10/15/30/60/120 min or custom 1–1440, default 15), manual refresh, last values cached in app data | done, on `main` since `build-261209.3`; untested with live CLIs on Windows |
| 3 | Polish and ship: themes, motion levels, low-limit warning, start with Windows, compact and minimal layouts, installer (NSIS), README for users and modders, Windows verification checklist run by the owner | done, on `main` since `build-261209.3`. Themes, motion, low-limit warning, and the two layouts shipped in stage 1. The Windows checklist is written for the owner to run; it has not been run here |

## Status (keep updated)

- `build-261231.2` (released to `main` at the owner's request, via `dev-261231.3`),
  `task/test-version-badge`: **test-version badge on `dev` and
  test branches, Settings-only on `main`**. `crates/core/src/version.rs` (`BuildInfo` /
  `build_info`) populates `snapshot.build` from the compile-time `Channel` (`dev-YYMMDD.X`
  on `dev`, the branch name on other non-`main` branches, and no test badge on `main`).
  On `dev` and test branches the badge renders in the left corner of the docked bar
  (`above-taskbar` keeps the provider line centered; `on-taskbar` caps long branch names at
  112 px with full branch/build/commit on hover), in the bottom-right of every undocked
  widget view (`compact`, `minimal`, `narrow`, with `showHeader` on or off, included in
  `fitHeight`), and in Settings (header + About). On `main` (release or source), the bar
  and widget stay clean and only Settings shows the branch/channel (`main · YYMMDD.X` and
  `Channel: main (release)` / `main (source · <commit>)`). Checked here: `cargo test
  --workspace`, typecheck, build, `npm run test:scripts`, Playwright shots (`bar-*-dev.png`,
  `bar-*-branch.png`, `widget-*-dev.png`, `widget-compact-branch.png`, `settings-dev.png`,
  `settings-branch.png`). **Untested on Windows:** live `dev` / test-branch and `main`
  release builds on a Windows taskbar.
- `build-261231.1` (released to `main` at the owner's request, via `dev-261231.2`),
  `claude/build-tools-check`: **testing `dev` or a task branch says it
  needs build tools**. The update scripts and the Update button of a source build check for
  Rust and the C++ build tools before touching the folder, offer `Setup.cmd tools`, say
  which widget stays installed when something fails, and "(installed now)" names the build
  in `bin\` (`release.txt` or the new `built.txt`), not the checked-out code. Checked here:
  `npm run test:scripts`. **Untested on Windows:** every `.cmd` change, the `vswhere` check,
  the install offer. The check works only in folders whose scripts include it.
- `build-261231.1` (released to `main` at the owner's request, via `dev-261231.1`),
  `claude/agy-updater-flash`: **no updater window from `agy`
  reads**. The Antigravity reader sets `AGY_CLI_DISABLE_AUTO_UPDATE=true` for its own
  process only; Help and README say so. Checked here: `cargo test --workspace`, typecheck,
  build, Help screenshot. **Untested on Windows:** that the owner's flash is gone with
  Windows Terminal as the default terminal.
- `dev-261231.0` (merged into `dev` at the owner's request), `task/readme-screenshots`:
  **README screenshots of the real widget**. Three images in
  `docs/screenshots/` (strip above the taskbar, bar on the taskbar, floating compact) replace
  the AgenticOS reference image; `npm run shots:readme` makes them from the built app with
  demo data over a drawn desktop. The bar images show three providers so the numbers stay
  readable at GitHub's width, and the README intro names the strip as the default. Docs and a
  script only, nothing to test on Windows.
- `build-261228.0` (released to `main` at the owner's request, via `dev-261228.0`),
  `claude/bar-width-after-wake`: **the strip keeps its full width
  after the screens wake**. The owner's strip came back at about half the screen width.
  Windows resizing the bar (a DPI change, a waking monitor) changed its height and the
  resize was saved as the user's width. Now only a size the user dragged is saved, a
  system resize places the bar again, and a strip stretched across the whole work area is
  saved as full width (`"full": true` in `taskbar.json`), so it fills any monitor. The
  owner's log confirms the setup: while the 3840 px main monitor sleeps, Windows lists a
  2560 px monitor at the origin, the recovery puts the strip there, and that width was
  saved as the user's. Checked here: `cargo test --workspace` (new dock tests), `cargo
  check` for a Windows target. **Untested on Windows:** the wake itself.
- `build-261223.0` (released to `main` at the owner's request, via `dev-261223.0`),
  `fix/themes-and-opacity`:
  **all built-in dark glass themes, new Gold theme, terracotta Amber, and working Opacity**. `crates/core/src/config.rs`
  now prepends the five built-in themes (`Reactor`, `Amber`, `Aurora`, `Crimson`,
  `Graphite`) before `themes/*.json` (`Forest`, new yellow-gold `Gold` in
  `config/defaults/themes/gold.json`, and user themes), so the desktop app shows all
  seven themes instead of only `Forest`. `Amber` in `src/styles/tokens.css` (and
  `docs/design.md`) is tuned toward Anthropic's terracotta hue. `src/styles/tokens.css`
  also recomputes `--panel` on `.panel` so the Opacity slider (`--glass` on `.shell`)
  updates the glass transparency on both the widget and the docked bar, with `Reactor`
  as `:where(:root)` fallback. Checked here: `cargo test --workspace`, typecheck, build,
  `npm run test:scripts`, Playwright shots (all 7 themes + Opacity alpha check).
  **Untested on Windows:** theme switching and live glass transparency on the transparent
  Tauri window and docked bar.
- `build-261222.2` (released to `main` at the owner's request, via `dev-261222.2`),
  `claude/project-thread-4y5rxl`:
  **check for updates by hand**. Tray →
  Check for updates (`check-updates`, added to old `tray.json` files on load) and Settings →
  Window → Check now ask GitHub at once and show the answer in Settings: newest build, found
  (with an Update button) or why the check failed. Checked here: `cargo test --workspace`,
  typecheck, build, Playwright shots (`check-updates-*.png`). **Untested on Windows:** the
  tray item opening Settings at the answer and a live check.
- `build-261222.1` (released to `main` at the owner's request, via `dev-261222.1`),
  `claude/project-thread-6d7s4l`: **the Claude Code countdown is back**,
  now with the cause confirmed in the owner's log (`build-261222.0` did not fix it). The CLI
  puts the elapsed time between the percent and the reset (`12% used · 1h 5m of 5h · resets
  …`); the parser now looks for the `resets` part wherever it stands. Checked here: `cargo
  test -p ai-limits-core`. **Untested on Windows:** the countdown in the widget.
- `build-261222.0` (released to `main` at the owner's request, via `dev-261222.0`),
  `claude/project-thread-6d7s4l`: **Claude Code reset times are read in every known wording**. The parser knew only `Jan 3, 10am`; `Jan 3 at 10am` (seen in public
  reports of newer CLI versions), a date with a year (resets after New Year) and a time alone
  silently lost the countdown. An unknown text now shows `unknown reset time: …` on the row.
  Checked here: `cargo test -p ai-limits-core`. **Untested on Windows:** a live read; the
  wording the owner's CLI prints was not seen, so the cause there is inferred.
- `build-261219.3` (released to `main` at the owner's request, via `dev-261219.3`),
  `claude/project-thread-baty3i`: **the widget repairs itself after display sleep**. A
  watchdog thread (`crates/core/src/watchdog.rs` decides, `watch_displays` polls) places
  the widget again a few seconds after monitors change or the PC wakes (fresh app bar, the
  monitor saved in `taskbar.json`), reloads a page silent for 3 minutes, and restarts the
  app when the event loop has not run a posted task for about a minute (the log names the
  thread's last step after 10 s). Tray → **Bring back widget** (`bring-back`, added to old
  `tray.json` files on load). Also: state files no longer trigger a config reload every
  minute, `log.txt` rotates at 5 MB, Help and README entry. Checked here: `cargo test
  --workspace` (new watchdog and config tests), `cargo check` for a Windows target,
  typecheck, build, Playwright shots (`help.png`), Windows CI. **Untested on Windows:**
  everything about display sleep, the restart, the reload and the tray item.
- `build-261219.2` (released to `main` at the owner's request, via `dev-261219.2`), `claude/project-thread-v4x7ho`:
  the unused `CREATE_NO_WINDOW` import that warned in the owner's Windows build is gone;
  `main` (`build-261219.1`) merged back. Checked here: Windows CI.
- `build-261219.1` (released to `main` at the owner's request, via `dev-261219.1`),
  `claude/project-thread-v4x7ho`: **login folder per provider**. The setup panel of Claude
  Code, Codex and Grok has a Login folder field (`settings.json` `loginFolders`); Log in
  creates the folder and sets `CLAUDE_CONFIG_DIR`, `CODEX_HOME` or `GROK_HOME`, and every
  read sets it too. Empty keeps the CLI's default; a missing folder is the row's issue.
  Antigravity has no field (`agy` documents no such variable). New **Help** section in
  Settings (and README "Known issues"): the console flash from `agy`'s updater and the
  Windows Console Host fix. Checked here: `cargo test --workspace` (new `login.rs` tests,
  missing-folder read), typecheck, build, Playwright shots (`provider-login-folder.png`,
  `help.png`), Windows CI. **Untested on Windows:** a live login into a custom folder and
  reads from it for each CLI.
- `build-261219.0` (released to `main` at the owner's request, via `dev-261219.0`),
  `claude/project-thread-3d8bjz`: self-update fixes found before the
  owner's live check. A release executable shows the build compiled into it, not an older
  `config\version.json` of its folder (that made the Update button come back after every
  update), and an update rewrites `bin\release.txt`. Checked here: `cargo test
  --workspace`, `npm run test:scripts`, GitHub's `releases/latest`, `compare` with a
  SHA-256 commit, and the published `.sha256` against the `build-261212.0` executable.
  **Untested on Windows:** the whole update flow (see Open issues).
- `dev-261212.0`: `main` (`build-261212.0`) merged back into `dev`; from now on work goes
  to `dev` first (decision 2026-12-12).
- `build-261212.0` (released to `main` under the owner's old "push to main" rule),
  `claude/project-thread-2n1oa0`: no console flash at refresh. Limit reads start on an
  invisible desktop, so windows of helpers the CLIs start themselves stay hidden. Checked
  here: `cargo test --workspace` on Linux, Windows CI (new tests start a program, a `.cmd`
  shim and stdin on the hidden desktop). **Untested on Windows:** that the owner's flash is
  gone with live CLIs.
- `build-261211.0` (released to `main` under the owner's standing "push to main" rule),
  `claude/project-thread-rtyki5-4`: Codex works again without AgenticOS. The lookup no
  longer picks npm's extensionless `codex` script (os error 193). Checked here: `cargo test
  --workspace`, Windows CI. **Untested on Windows:** the live Codex read.
- `build-261210.9` (released to `main` at the owner's request): `dev-261210.0` to
  `dev-261210.2` below. The owner confirmed on Windows that the limits now read without
  AgenticOS; Grok shows the weekly window and a subscription notice from its own CLI.
- `dev-261210.2` (merged into `dev` at the owner's request), `claude/project-thread-rtyki5-3`:
  CLIs are found like AgenticOS finds them (an executable on `PATH` first, then the
  provider's paths, shims last), so a same-named npm `grok.cmd` no longer shadows the
  real `grok.exe`; the log names the program each read ran; the bar countdown is a brighter
  grey (`--text-2`). Checked here: `cargo test --workspace`, typecheck, build, Playwright
  shots, Windows CI. **Untested on Windows:** which `grok` the owner's machine has, and
  the live Grok read.
- `dev-261210.1` (merged into `dev` at the owner's request), `claude/project-thread-rtyki5-2`:
  Grok goes on to `_x.ai/billing` when `authenticate` is "Method not found" (newer CLIs),
  and errors name the failed call; every provider lists 5h before Week (Antigravity listed
  Week first); the reset countdowns are larger and brighter. Checked here: `cargo test
  --workspace`, typecheck, build, Playwright shots, Windows CI. **Untested on Windows:** a
  live Grok read with the owner's CLI version.
- `dev-261210.0` (merged into `dev` at the owner's request), `claude/project-thread-rtyki5`: **limits read
  without AgenticOS**, the way AgenticOS reads them. `.cmd` shims (npm `codex.cmd`,
  `agy.cmd`) start again (the `cmd.exe` line goes raw); the Codex and Grok JSON-RPC
  servers are closed and stopped after their answer (the first such read used to hang
  and block every later read and Check now); Grok sends `protocolVersion` and
  `authenticate` with `methodId`; the readers also search AgenticOS's install paths; Check
  now is always in a provider's setup panel and says what the read found. Checked here:
  `cargo test --workspace` (new: a server that never exits is stopped, Grok handshake,
  raw shim line), typecheck, build, Playwright shots (`provider-setup-check.png`), Windows
  CI. **Untested on Windows:** live reads of Codex, Grok, Antigravity and Claude Code, the
  `taskkill /T` stop, and no console flash from the shims.
- `build-261210.8` (merged into `main` at the owner's request), `claude/project-thread-klgjjc`: **time to reset on the meters**. Undocked compact meters
  are 14px and show the countdown inside (`↻ 2h 14m`); the docked bar shows it above a
  lowered meter (the owner picked this over a pulsing mark). A 5h reset under an hour and
  a weekly one under a day are in the accent color. Checked here: typecheck, build,
  Playwright shots with new checks (countdown text, near-reset mark, countdown above the
  meter). **Untested on Windows:** the look on a real taskbar and at other display scales.
- `build-261210.7` (merged into `main` at the owner's request), `claude/project-thread-orrfdd`: repository cleanup. README puts install and update
  first and moves building from source under Develop; this status list keeps one line per
  older build (full notes are in git history and `docs/decisions.md`); stale plan and
  open-issue lines fixed. Docs only, nothing to test on Windows.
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
- Earlier builds, all on `main`. Everything marked untested here is in
  `docs/windows-checklist.md`:
  - `build-261210.5`: the strip above the taskbar is a Windows app bar (maximized windows
    stop above it). Untested on Windows.
  - `build-261210.4`: the strip's text is centered on the screen. Untested on Windows.
  - `build-261210.3`: no gap under a model group's name in compact. Untested on Windows.
  - `build-261210.2`: model groups get their own lines, fit height (`window.autoHeight`),
    minimize button (`hide_widget`), test that every command has a permission. Untested on
    Windows.
  - `build-261210.1`: dock button (⇲): one-line bar over or above the taskbar
    (`window.taskbarPlace`, `taskbar.json`). Untested on Windows.
  - `build-261210.0`: one-click Install and Log in buttons in a provider's setup panel;
    registry PATH refresh before CLI reads. Untested on Windows.
  - `build-261209.3`: stages 2 and 3 (CLI readers, scheduler, `cache.json`, Run key, NSIS
    fields, README, Windows checklist) merged from Cursor's branch. Untested with live CLIs.
  - `build-261209.2`: clicking a provider no longer hangs the app (async window commands,
    `tests/sync_commands.rs`).
  - `build-261209.1`: update scripts close on any key.
  - `build-261209.0`: fixes from the owner's first Windows test (right-click menu, window
    labels, `cards` layout removed, resize handles, provider setup panel, edge gap).
  - `build-261208.4`: `Update-Stable.cmd`, `Update-Dev.cmd`, `Update-Test-Branch.cmd`
    (`scripts/update.mjs`).
  - `build-261208.3`: readable dark settings window.
  - `build-261208.2`: "Loading…" forever fixed (mutex self-deadlock), live `Setup.cmd`
    build output.
  - 2026-12-08: `Setup.cmd` and `Start.cmd`; stage 1 skeleton and AgenticOS bridge
    (Cursor); stage 0 rules and docs.

## Open issues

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
