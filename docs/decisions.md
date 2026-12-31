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

## 2026-12-08: Setup and start are double-click `.cmd` files

Same convention as AgenticOS: a user never types commands. `Setup.cmd` installs missing
prerequisites through winget (after asking), installs dependencies and builds the app
without the installer bundle; `Start.cmd` runs the built executable. The NSIS installer
(stage 3) will replace this for people who do not build from source. Stage 1 shipped
only `npm` commands, which is why no setup existed before.

## 2026-12-08: The widget never waits silently for its backend

After a deadlock kept the window on "Loading…" with no hint, the first `snapshot` call
answers at once from memory and the AgenticOS probe runs only in the background thread,
which pushes a `snapshot` event when done. If the first answer does not come within 10 s,
the window says so and the full error goes to the console; `log.txt` records the start
and how long the first check took. Locks on the shared model are never held across a call
that may lock it again.

## 2026-12-08: The settings window paints its own dark background

The widget window is transparent, so `html` has no background outside the browser preview.
The settings window is an ordinary opaque window: with no page background, WebView2 showed
its default white, and the dark themes' light text became unreadable. The settings view now
sets `html[data-view="settings"]` to the theme's `--bg-0` with `color-scheme: dark` (dark
native checkboxes, sliders and selects in the theme's accent), and the Rust window builder
gives it a dark background color so it does not flash white while loading. `npm run shots`
checks the settings page with the browser background switched off.

## 2026-12-08: Updates are double-click files that pull a branch and rebuild

Same names and behavior as AgenticOS and RPG-Narrator: `Update-Stable.cmd` (main),
`Update-Dev.cmd` (dev), `Update-Test-Branch.cmd` (any branch, merged ones hidden), and the
console prints `build-X -> build-Y`. Unlike those projects there are no separate stable and
testing installs: the widget is built in its own folder, so all three switch that one
folder. The logic is a Node script (`scripts/update.mjs`), since Node is already required to
build and the script can be tested with real git repositories on Linux and in Windows CI.
Edits to tracked files are put aside with `git stash` rather than refused or thrown away. A
folder unpacked from a ZIP is turned into a clone in place, with the object format read from
the remote (the repository uses SHA-256). The `.cmd` files run the script as their last
single line, because a checkout may rewrite a batch file while `cmd` is reading it. Source
and build are separate steps so a later switch to prebuilt release downloads replaces only
those.

## 2026-12-09: Two layouts, every number named, and setup steps behind the provider name

After the owner's first test on Windows (demo data):

- The `cards` layout is removed; `compact` and `minimal` stay. A user `settings.json` that
  still says `cards` loads as `compact`, and a user `tray.json` loses that menu option on
  load; both are logged, the files on disk are not rewritten.
- Compact and minimal show each window's short name ("5h", "Week", or the source's label)
  next to its percent, because two bare percentages could not be told apart.
- Clicking a provider's tile or name opens settings at that provider: where its numbers
  come from now (demo, AgenticOS, or nothing), the ways to connect it (AgenticOS today;
  direct CLI reading marked "not built yet" until stage 2), and install and login steps
  from an optional `setup` object in the provider file, so a modded provider can describe
  its own setup. The usage link opens only a `links` entry of the provider file
  (`https://`), never a URL the page passes in.
- Right-click on the widget opens the tray menu (built from `tray.json`, same item ids).
- The widget draws its own resize handles in the window's transparent 8 px border (edges
  12 px, corners 18 px, resize cursors) and calls the window's resize drag, instead of
  relying on the thin native border of a frameless window. With Lock position on, only
  the right, bottom and bottom-right handles remain, because they do not move the window.
- Scrollbars are thin with an accent-colored thumb, from tokens.
- "Margin" worked only for a docked window and measured to the invisible border, so the
  visible gap was 8 px larger than set and dragging (which switches to Free) made it do
  nothing. It is now "Gap from screen edge": the app subtracts the border (scaled with
  `window.scale`), so the visible gap equals the setting, and settings disables the field
  with a note while Dock is Free.

## 2026-12-09: Commands that open windows are async

A synchronous `#[tauri::command]` runs on the main thread; building a webview window from
it deadlocks on Windows (the provider click froze the app). Every command that may open a
window is `#[tauri::command(async)]`, and a source test (`src-tauri/tests/sync_commands.rs`)
fails when a synchronous command calls `open_settings*` or `WebviewWindowBuilder`.

## 2026-12-09: CLI readers, a scheduler, and a user-folder cache

Stage 2 reads Claude Code, Codex, Antigravity, and Grok through the official CLI commands
in `docs/limit-sources.md`, plus a generic command provider mapped with JSON pointers.
The parsers are pure and tested with invented fixtures. The shell starts each process
hidden and writes the full output to the user log. The first paint answers from
memory (cached rows included) and CLIs run only in the background thread, so a CLI
timeout cannot freeze the window. A background pass runs a
provider when it is due. Failures retry after 1 and 3 minutes, then follow the interval
while automatic refresh is on. "No subscription" is held until a manual refresh. Demo
mode and a connected bridge skip the CLIs. The last row, including the next due time, is
stored in `cache.json` in the user config folder.

## 2026-12-09: Money needs a currency, and Grok on-demand amounts stay hidden

Codex credits are shown only when the payload includes a currency string plus a balance
or both spent and a limit. Grok's on-demand and monthly totals are not shown, because
the unit is not confirmed. Claude's "Estimated cost" text is the no-subscription signal,
not a dollar row. Nothing is estimated from tokens.

## 2026-12-09: Two built-in layouts, no layout file

`compact` and `minimal` (`cards` was removed after the first Windows test) are the whole set.
`docs/configuration.md` had mentioned `layouts/*.json` for stage 3 without a schema, so
no layout plugin was added.

## 2026-12-09: Start with Windows writes the current user's Run key

On Windows the shell writes or deletes the value `AI Limits Desktop Counter` under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. The command is `current_exe()`,
quoted when the path contains a space, so a dev build and an installed build each
register the binary that is actually running. The registry call is compiled only for
Windows. Elsewhere the setting is saved and the log says it applies only on Windows.
The NSIS bundle names the publisher `kte-source`. The installer stays unsigned.

## 2026-12-09: Install and Log in buttons open a visible terminal

The owner asked for one-click setup like AgenticOS's Help view. The provider file's
`setup` gets two optional fields: `installCommand` (program + args) and `loginArgs` (the
provider's own program with these arguments). The page sends only the provider id and the
step; the backend takes the command from the loaded config, so the page cannot run
anything a provider file does not list.

Both run in a new console window (`cmd.exe /d /s /k`, `CREATE_NEW_CONSOLE`) that stays
open, because installers ask questions and logins print codes and open the browser. This
is a window the user asked for by clicking, so rule 7 (no console flashes) is not touched:
reads stay hidden. Arguments with `"`, `%` or `!` are refused instead of escaped. A missing
installer program or an uninstalled CLI is a short reason under the buttons and a log line.

Shipped commands: Claude Code `winget install -e --id Anthropic.ClaudeCode` and `claude
auth login` (as in AgenticOS); Codex `npm install -g @openai/codex` (there is no winget
package for the CLI; Node.js is already needed to build the widget) and `codex login`;
Grok xAI's documented `irm https://x.ai/cli/unified/install.ps1 | iex` and `grok` (signs in
on first start); Antigravity has no documented Windows one-liner we could read, so it gets
`links.install` (Open install page) and `agy` for the login. The install network traffic
is the installer's own, started by the user's click, so rule 8 holds.

A CLI installed after the widget started is not on its PATH. On Windows the widget now
adds the user and machine PATH from the registry before each CLI read and setup step, and
passes the combined PATH to the child. A `command.paths` entry may also name the program
file itself (the shipped `%USERPROFILE%\.local\bin\claude.exe` was treated as a folder
and never matched).

## 2026-12-10: The dock button draws a topmost bar over the taskbar

The owner asked for a dock button next to Refresh that puts the limits on the Windows
taskbar, or in a long line just above it. Windows 11 removed deskbands, and there is no
public API for third-party taskbar widgets. Making the window a child of Explorer's
taskbar (what TrafficMonitor does) ties a WebView2 window to another process's window and
its transparency, which is fragile and breaks when Explorer restarts. So the bar is our
own frameless topmost window placed over the taskbar's empty part (the strip of the
monitor below its work area, left of a centered taskbar's icons by default). Windows
brings the taskbar back above topmost windows when it is clicked, so a 250 ms poll on
Windows puts the bar back on top when a taskbar window sits above it, and steps it behind
a full-screen foreground window. Above-the-taskbar is a work-area-wide strip that does not
reserve space (no app bar registration), so it covers the bottom of maximized windows.
Without a bottom taskbar the bar falls back to that strip. The free window's placement in
`window.json` is not touched while docked, so undocking restores it; the bar's own spot is
in `taskbar.json`. The bar is dragged sideways by the page (`drag_bar`), not by the
system's window drag, so it cannot leave its row.

## 2026-12-10: The window's height follows its content

The owner asked for a window without empty space under the rows. The page measures its
content (a `ResizeObserver` on the panel's inner box, in window pixels, so the widget's
zoom is included) and calls `fit_height`; the backend sets the height, clamped between
72 px and the work area, and keeps the edge the widget is docked to (a free window keeps
the edge on its half of the screen). Only the width is the user's: with `autoHeight` on,
the top and bottom resize handles are not drawn. `autoHeight` is a setting (default on,
also a tray toggle) so a user who wants a fixed height can have it. The width does not
follow the content: in minimal the content wraps to the width, so both following each
other would never settle.

Model groups (`<group> · <window>` labels from Antigravity and the AgenticOS bridge) are
split by the page, not by the readers, so cached and bridged data look the same. The
minimize button only hides the window, the same as the tray's Show / hide; there is no
taskbar button to minimize to (`skipTaskbar`).

## 2026-12-10: The strip above the taskbar reserves its row as an app bar

The owner asked for the strip to be treated as part of the taskbar so browsers do not go
under it. On Windows the strip registers itself with `SHAppBarMessage` (`ABM_NEW`, then
`ABM_QUERYPOS` and `ABM_SETPOS` on the bottom edge), the documented way the taskbar and
docking toolbars reserve screen space; the shell moves the band above the taskbar and
shrinks the work area. The registration is removed when the widget undocks, switches to
the bar over the taskbar, hides or quits. No callback message is registered (the Tauri
window's procedure is not ours to subclass), so the shell's full-screen and position
notices are not received: the existing 250 ms poll steps the strip behind a full-screen
window instead, and the band is set again every time the window is placed. A crash can
leave the space reserved until Explorer drops the dead window; the next start registers
the strip again. Other systems keep the plain floating strip.

## 2026-12-10: Released Windows builds on main, source builds elsewhere, update from the widget

The owner asked for three things: `main` ships a ready-made executable, `dev` keeps
building from source as `main` did, and an Update button next to Refresh that appears and
glows softly when an update exists, so the user decides when to update.

- **CI checkout.** `actions/checkout` creates a SHA-1 repository and cannot fetch this
  SHA-256 one, so every workflow had failed. Each job now runs `git init
  --object-format=sha256` and fetches the pushed commit itself.
- **Releases.** `release.yml` replaces `tag.yml`: a push to `main` whose commit is titled
  `Release build-YYMMDD.X` (matching `config/version.json`) builds the executable on
  `windows-latest` with `AI_LIMITS_CHANNEL=release` and creates the GitHub Release
  `build-YYMMDD.X` (which also creates the tag) with `ai-limits-desktop-counter.exe` and
  `ai-limits-desktop-counter.exe.sha256`. A portable executable, not the NSIS installer:
  it can replace itself, and the defaults are embedded, so it needs no other files.
- **Folder scripts.** `bin\ai-limits-desktop-counter.exe` is the one executable
  `Start.cmd` runs (older folders fall back to `target\release`). On `main`, `Setup.cmd`
  and `Update-Stable.cmd` download the newest release with `scripts/get-release.ps1`
  (PowerShell, SHA-256 check, `bin\release.txt` holds the tag): no Node.js, Rust or C++
  tools. On any other branch they build as before and copy the result to `bin\`.
  `Setup.cmd build` forces a source build on `main`.
- **Update check (rule 8 exception decided by the owner).** The widget asks
  `api.github.com` 20 s after the start and every 6 hours, unauthenticated (60 requests
  an hour is plenty). `build.rs` records where the executable came from: a release build
  compares build numbers with `releases/latest`; a source build compares its commit with
  its branch (`compare/<commit>...<branch>`, offered only when the branch is ahead, so a
  local commit is never "updated" away). `checkUpdates` in settings turns it off. A failed
  check is a log line only (the button simply does not appear); a failed update shows on
  the button (red, reason in its tooltip) and in the log.
- **Applying.** Release: download, check SHA-256, rename the running executable to
  `.old` (Windows allows renaming a running program, not overwriting it), put the new one
  in place, start it, quit; the next start deletes `.old`. Source: a visible terminal runs
  `node scripts/update.mjs <branch>` (the same as `Update-Dev.cmd`), which closes, rebuilds
  and restarts the widget.
- **Default view.** The strip above the taskbar (`taskbarDock: true`,
  `taskbarPlace: above-taskbar`) is the default for a new install. The first start copies
  the defaults into the user's `settings.json`, so later starts keep what the user chose.

## 2026-12-10: Status keeps one line per older build

The status list in `AGENTS.md` had grown to one long paragraph per build. It now keeps
the full note only for the newest work and one line per older build; the details stay in
git history and in the sections above, and everything untested is in
`docs/windows-checklist.md`. Merged task branches may be deleted from GitHub (the owner
approved it for the 18 merged branches on this date). The README puts install, use and
update first and building from source under Develop.

## 2026-12-10: Time to reset on every meter

The owner asked for the time to reset on the bars. Undocked (compact) meters are 14px
instead of 6px and carry the countdown inside them. For the docked bar the owner compared
two mockups, a pulsing mark on the meter when a reset is near (A) and the countdown above
a lowered meter (B), and picked B. "Near" is under an hour for a 5h window and under a day
for a weekly one; other windows are never marked. The countdown is measured from the
snapshot's `asOf`, like the tooltip, so it moves with each refresh. The demo fixture's
OpenAI week resets in 17 h so the screenshots show a near reset.

## 2026-12-10: CLI readers work without AgenticOS, as AgenticOS reads them

The owner's Windows test showed no limits without AgenticOS, Codex and Grok never
refreshing, and Check now doing nothing. The readers were compared with AgenticOS's
(`limits-codex.mjs`, `usage-grok.mjs`), which work on the owner's computer. Three causes:

- `.cmd` shims (npm's `codex.cmd`, `agy.cmd`) were started through `cmd.exe /d /s /c` with
  the line passed as a normal argument, so its quotes reached `cmd.exe` as `\"` and the
  shim never ran. The line now goes raw (`build_command`).
- After the JSON-RPC answer the widget waited for `codex app-server` / `grok agent stdio`
  to exit while keeping their stdin open. They never exit, so the first such read hung,
  held the read lock, and every later read (all providers, Check now) waited forever. Now
  stdin is closed, the process gets 1.5 s, then it is killed (`taskkill /T` on Windows).
- Grok's `authenticate` had no `methodId`, and `initialize` no `protocolVersion`. Both now
  match AgenticOS; the billing parser also reads fields under `config`, on-demand use and a
  period that already ended, like AgenticOS.

The default provider files list the install paths AgenticOS uses (`%APPDATA%\npm\codex.cmd`,
Grok's three, `agy.cmd`), and the built-in readers search them after the provider's own
`paths` and `PATH`, so a `providers/*.json` copied by an older build still finds the CLI.
Check now is always shown in a provider's setup panel and says what the read found.

## 2026-12-10: Grok without authenticate, 5h before Week, readable countdowns

The owner's Grok showed "Method not found". Newer Grok CLIs answer `authenticate` with
JSON-RPC `-32601` and use their stored login for `_x.ai/billing` directly (as CodexBar's
notes describe), so the reader now goes on to the billing call after that error; other
`authenticate` errors still stop the read. Errors name the step (`initialize:`,
`authenticate:`, `_x.ai/billing:`) so the row says which call failed.

Antigravity's CLI lists the weekly bucket before the 5-hour one. Every provider now shows
the shortest window first: the parser sorts its windows, and the widget sorts each
provider's windows and each model group by span, whatever the source.

The countdown on the docked bar was 9px in the dimmest text color; it is now 10.5px in
the main text color, and the one inside compact meters is 10.5px as well.

## 2026-12-10: Find CLIs the way AgenticOS does

The owner's Grok still failed in the widget ("no `_x.ai/billing`") while AgenticOS read it.
AgenticOS spawns the bare command, which on Windows only starts an executable found on
`PATH`, and checks its listed paths only after that. The widget checked the provider's
paths first, and the first Grok path was `%APPDATA%\npm\grok.cmd`, an npm shim that can be
another tool with the same name. Program lookup now goes: `PATH` executables (`.exe`,
`.com`), then any `PATH` match, then the provider's paths with named shims after named
executables. Grok's paths list the installer's `grok.exe` locations before the npm shim.
The log line of every read starts with the program path it ran, and messages the server
sends on its own (`method` set) no longer count as answers.

The docked bar's countdown is `--text-2` (a brighter grey than the old `--text-3`, not
white) at weight 500, as the owner asked.

## 2026-12-11: No extensionless programs on Windows

`build-261210.9` broke Codex without AgenticOS: "%1 is not a valid Win32 application (os
error 193)". The PATH search now also looked for the bare name, and npm puts an
extensionless shell script (`codex`) next to `codex.cmd`. On Windows the lookup tries only
the `PATHEXT` names. The owner also decided that the widget stays standalone: it never
reuses AgenticOS's per-instance login folders; it only shows AgenticOS's shared data while
AgenticOS runs.

## 2026-12-12: Reads run on an invisible desktop

The owner saw a black console window flash at every refresh. Every process the widget
starts already had `CREATE_NO_WINDOW`, so the window comes from a helper the CLI starts on
its own with a new console (updaters, background daemons and PowerShell calls are known to
do this in Codex and Claude Code). The widget cannot change how a CLI starts its helpers,
so on Windows every limit read now starts on a desktop of its own (`AiLimitsHiddenReads`,
made with `CreateDesktopW` once per run and never shown): any window a process there
creates, its descendants' included, stays invisible. The CLI is started with
`CreateProcessW` (`crates/core/src/readers/spawn.rs`) so `lpDesktop` can be set; only its
three pipe ends are inherited (`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`). If the desktop cannot
be made or used, the read runs on the normal desktop as before and the log line says why.
The visible terminals of Install, Log in and source updates stay on the normal desktop.
A read that waits for input in a window would wait unseen until its timeout; reads never
ask for input, so the timeout is the only cost.

## 2026-12-12: Work goes to dev first, then main

The owner's rule from today replaces the 2026-12-08 "push everything straight to main".
A finished branch is merged into `dev` first (`dev-YYMMDD.X`); only after that is `dev`
released to `main` (`Release build-YYMMDD.X`), which builds the executable. Nothing goes
to `main` that is not already on `dev`. `build-261212.0` broke this order and was merged
back into `dev` as `dev-261212.0`.

## 2026-12-19: A release executable trusts its own build number

Checking the self-update before the owner's Windows test showed two gaps. A release
executable read `config\version.json` from the folder above `bin\` when one was there (a
`main` checkout or ZIP), so after the Update button had replaced it, the new executable
still showed the folder's older build and offered the same update again at every start.
A release build now uses only the build number compiled into it; source builds still read
the folder's file. The Update button also did not touch `bin\release.txt`, so
`Update-Stable.cmd` and `Setup.cmd` downloaded the same release again. A self-update now
rewrites that marker with the new tag when the marker exists (an executable started from
anywhere else gets no new file).


## 2026-12-19: A login folder per provider, set in the setup panel

The owner asked to finish the open issue "logins per folder". AgenticOS keeps a CLI login
per instance; the widget only had `command.env` in a provider file. A provider file now
names the variable that moves its CLI's login folder (`setup.loginFolder`: `CODEX_HOME`,
`CLAUDE_CONFIG_DIR`, `GROK_HOME`, from each CLI's documentation), and the setup panel shows
a **Login folder** field for it. The value lives in the user's `settings.json`
(`loginFolders`), not in the provider file, so it survives a provider file update. Log in
creates the folder and runs the CLI with the variable set; every read sets it too. Empty
keeps the CLI's default folder. A folder that does not exist, or a value that is not a
full path, is the row's issue: the read never falls back to the default login, because
the numbers would then belong to another account. `agy` documents no such variable, so
Antigravity has no field and the panel says why. The widget still never points at
AgenticOS's instance folders on its own (decision 2026-12-11); a user may type any folder.

## 2026-12-19: Console flash from agy's updater is documented, not fixed

`agy` starts `agy.exe --bg-updater` about every 15 minutes, also during the widget's read.
With Windows Terminal as the default terminal app its console opens outside the hidden
desktop and flashes. The owner confirmed that choosing Windows Console Host as the default
terminal stops it and chose no code fix for now. Settings has a new **Help** section
(known issues) and the README says the same.

## 2026-12-19: Antigravity keeps "Open install page"

The owner is fine with the setup panel offering "Open install page" for Antigravity instead
of an Install button, so the open issue is closed. Dollar amounts on live CLIs are parked
until the owner brings them up again.

## 2026-12-19: The widget repairs itself after display sleep

The owner's strip vanished after the screens slept and only Task Manager helped. The log
showed the app kept reading limits, while the tray icon stayed but its menu did nothing and
the strip's reserved space stayed: the window's event loop had stopped. The cause could not
be seen from the log, so the fix covers each way it can go wrong and logs it:
a watchdog thread polls the monitors with plain Win32 calls every 2 s; when they change (or
the computer wakes) it waits 3 s and places the widget again from scratch (a fresh app bar
registration, the monitor saved in `taskbar.json`); while monitors come and go the bar no
longer re-places or remembers itself, and it stops after a few tries if Windows keeps moving
it. The page sends a heartbeat; a page silent for 3 minutes is reloaded (at most every
5 minutes; WebView2 can slow a hidden page's timers to once a minute). The event loop must
run a posted task: after 10 s without it the log names the thread's last step, after about
a minute the app starts a new copy of itself and quits. The app bar lock is no longer held
across shell calls. Tray → **Bring back widget** (`bring-back`) does the same recovery by
hand and is added to old tray files when they load. Two log findings were fixed with it:
the app's state files (`cache.json`, `window.json`, `taskbar.json`) no longer count as a
config change (the whole config reloaded every minute), and `log.txt` rotates at 5 MB.

## 2026-12-22: Reset times are read tolerantly, unknown ones are reported

Claude Code's `/usage` is text for people and its date wording comes from the runtime, so it
changes without notice (`Jan 3, 10am`, `Jan 3 at 10am`). The parser accepts the known
wordings. When it meets a new one it keeps the percent and puts `unknown reset time: …` on
the row, instead of dropping the countdown silently. A date without a year is the one nearest
to now, so a reset that has just passed is not shown as a year away.

## 2026-12-22: Check for updates by hand

After a release the owner had to wait up to 6 hours, or restart the widget, for the Update
button, and asked for a manual check. Tray → **Check for updates** (`check-updates`, added
to old tray files when they load) and **Check now** in Settings → Window ask GitHub at once.
The tray item opens Settings at the answer, because "this is the newest build" would
otherwise be invisible. Both work while the automatic check is off: the click is the
consent. A failed check, automatic or manual, now shows its reason in Settings; before it
was only in the log. The build is compared as before: a release with the newest GitHub
Release, a source build with its own branch.

## 2026-12-23: Built-in themes appear in Settings, new Gold theme, terracotta Amber, and working Opacity

The five built-in dark glass themes (`Reactor`, `Amber`, `Aurora`, `Crimson`, `Graphite`)
lived in `tokens.css` and `BUILTIN_THEMES`, and the browser preview listed all of them,
but `crates/core/src/config.rs` loaded only `themes/*.json` (so on Windows Settings showed
only `Forest` and could not switch back to `Reactor`). `deserialize_themes` now prepends
`BUILTIN_THEMES` (with empty token lists, matching the browser preview) before the shipped
and user JSON themes; a user file with a built-in id is still skipped with a notice. At
the owner's request a second shipped JSON theme, `Gold` (`config/defaults/themes/gold.json`,
warm yellow-gold accents over dark golden glass), is embedded and exported alongside
`Forest`, bringing the shipped set to seven themes, and `Amber` is tuned toward Anthropic's
warm terracotta-copper hue (`docs/design.md` and `src/styles/tokens.css`).

Also fixed in `src/styles/tokens.css`: `--panel` was computed on `:root`, where `--glass`
was always `0.92`, so setting `--glass` on `.shell` from the Opacity slider did not change
`.panel`'s transparency. Recomputing `--panel` on `.panel` makes Opacity take effect on
both the widget and the docked bar, and `:where(:root)` carries `Reactor`'s palette as a
zero-specificity fallback before `data-theme` is set or if a custom theme omits tokens.

## 2026-12-28: Only the user's own resize sets the strip's width

After the 2026-12-19 fix the strip came back after display sleep, but at about half the
screen width. A resize Windows makes by itself (a DPI change when the window lands on
another monitor for a moment, a monitor that wakes at another resolution) was saved as if
the user had dragged the bar's end. Now the bar's own placement records the size it set;
a resize that changes the height is Windows' and places the bar again instead of being
saved; a resize while displays come and go is ignored. A strip that covers the whole work
area width is saved as `"full": true`, not as a pixel width, so it fills whichever monitor
it is on and its resolution.

## 2026-12-30: The status section holds only the current state

`AGENTS.md` is loaded in every session. The per-build log and the finished stage table were removed;
they stay in git history.

## 2026-12-30: Test-build version badge on dev and test branches, Settings-only on main

The owner asked to see which test version is running in the corner of the docked bar and in
every view of the widget window when using `dev` or a test branch, while keeping `main`
clean outside Settings. `Snapshot` now includes a `build` object derived from the
compile-time `Channel` (`crates/core/src/version.rs`: `channel`, `branch`, short `commit`,
and `testLabel` — `dev-YYMMDD.X` on `dev`, the branch name on any other non-`main` branch,
and absent on `main` release/source or unknown builds).

- **Bar:** on `dev` and test branches a `.branch-tag` badge sits in the left corner of the
  bar (`grid-column: 1` on `above-taskbar` so the provider line stays centered on screen;
  fixed left slot with a 112 px cap on `on-taskbar`). Absent on `main`.
- **Widget window:** on `dev` and test branches the badge renders inside `.panel-content`
  at the bottom-right corner so it is visible in every view (`compact`, `minimal`, `narrow`,
  with `showHeader` on or off) and included in `fitHeight`. Absent on `main`.
- **Settings:** every build shows its branch/channel in the Settings header and under About
  (`main · YYMMDD.X` and `Channel: main (release)` / `main (source · <commit>)` on `main`;
  the badge and commit hash on `dev` and test branches).

## 2026-12-31: README screenshots are rendered from the real built widget

`README.md` previously showed only the original AgenticOS reference image
(`docs/reference/agenticos-limits-panel.png`), which stays in `docs/reference/` for the
visual spec (`docs/design.md`). The README now displays three screenshots of the actual
program rendered with Playwright from the production Vite build and the frozen demo
fixture (`scripts/readme-screenshots.mjs`, `npm run shots:readme`):

- `docs/screenshots/above-taskbar.png` — the default full-width strip between a dark
  browser window and the Windows Start menu/taskbar.
- `docs/screenshots/on-taskbar.png` — the docked bar sitting directly on the taskbar next
  to the Start menu and browser icon.
- `docs/screenshots/compact.png` — the compact floating card docked to the bottom-right
  corner above the taskbar.

Each scene embeds the live built app inside a transparent iframe (`data-browser="0"`) over
a drawn desktop, browser edge and taskbar (demo data only), so the images can be made again
whenever the UI changes. The README says that these surroundings are illustrative. GitHub
shows README images about 840 px wide, so the bar scenes are at most 940 px wide and leave
out one demo provider (Google, the widest); at the full width of four providers the numbers
were too small to read.

## 2026-12-31: The widget's `agy` reads turn its updater off

`agy` starts `agy.exe --bg-updater` about every 15 minutes. With Windows Terminal as the
default terminal app, the updater's console escapes the hidden desktop and flashes. The
owner does not want users to change Windows settings, so the Antigravity reader sets
`AGY_CLI_DISABLE_AUTO_UPDATE=true` (this replaces the 2026-12-19 help note only answer).
It is set in code, not in `antigravity.json`, so installs that already copied that file get
it too. `agy` run by hand, and the Log in terminal, still update. A third-party report
(stablyai/orca pull request 30387) says `agy` 1.4.2 on Windows 11 honors only `true`;
older versions may ignore it.

## 2026-12-31: Build tools are checked before a folder switches to a source branch

Only `main` has a ready-made download; `dev` and task branches are built on the user's PC.
On a PC without Rust the updater used to check out the branch, fail the build and then list
that branch as installed while the old program kept running. It now checks the tools before
changing anything, and reads what is installed from markers next to the program in `bin\`.

## 2026-12-31: History lives in CHANGELOG.md, AGENTS.md has a warning size, not a limit

The owner does not want `AGENTS.md` to grow without end (one of their projects passed 140k
lines) and does not want a hard cap that could cut important information. The per-build log
and the finished plan moved from `AGENTS.md` to `CHANGELOG.md`, which is read only when
needed. Past about 400 lines or 30 KB the AI says so and asks whether to clean up. This
replaces "history stays in git" from 2026-12-30.

## 2026-12-31: Setup runs after the update script has exited

A program started while Node has read from the console can lose its key presses on Windows
(the owner's Y at Setup's `choice` prompt did nothing; reproduced on Windows on 2026-12-31).
The update script never starts an interactive child: it exits with code 10 and the `.cmd`
file starts `Setup.cmd tools`.

## 2026-12-31: A read ends with its CLI, retries count from the failure

A CLI can start a helper that inherits its output and lives on (an updater, a daemon). The
read ends when the CLI itself exits: the rest of stdout and stderr gets at most half a second
each, then the read returns what it has. The helper is left alone; only a timeout or a
JSON-RPC server that does not leave is killed with its children. The retry minutes (`1, 3`)
count from the first failure in a row, not from the first read of the installation, and each
wait starts when the failed read ended.

## 2026-12-31: Opt-in automatic start of idle 5-hour counters

A provider's 5-hour countdown only begins once the first tokens are sent (the owner's
experience with OpenAI, Anthropic and Google). Settings → Refresh offers **Start 5h counter
automatically** (`startCounter`, default off) with a checkbox per provider. After a healthy
CLI read with an idle `five_hour` window the backend sends one "hi" and reads the limits
again. It spends the user's limits while nobody watches, so:

- **Two guards.** The `1`/`0` flag (`counterStartFlag` in `cache.json`): one message per idle
  window. The hard cap: one message per provider in 4 hours, whatever else happens. It lives
  in `counter-start.txt`, written under a file lock *before* the CLI starts, so it holds with a
  broken `cache.json` and with two widgets on one PC. If it cannot be written, nothing is sent.
  Four hours and not five, because a provider may round the start of a window down.
- **A failure is loud and not final.** The reason stays on the provider's row until the window
  runs, also when the message was sent and the window is still idle 10 minutes later. The next
  try comes after the 4 hours.
- **Nothing is sent** with the weekly limit used up (it could only fail or cost extra), in
  Demo mode, with AgenticOS connected, or without a `five_hour` window.
- **As little as possible is run:** an empty working folder (the CLI would otherwise read and
  follow the project files of the folder the widget started from), Claude Code's `haiku` alias
  without tools (about a fifth of the request of the default model with tools), Codex's own
  default model without the user's `config.toml`, in a read-only sandbox.
- The commands are compiled in and not in the shipped provider files, which are copied to the
  user's folder once and would keep an old command forever. `startCounterArgs` overrides them.
