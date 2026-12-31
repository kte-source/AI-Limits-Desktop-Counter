# AI Limits Desktop Counter

A tiny always-on-top Windows widget that shows what is left of your AI subscription limits
(Claude Code, Codex, Antigravity, Grok, and any provider you add in a config file): the
5-hour and weekly windows as percent left, plus dollar amounts where the provider reports
them. By default it is a slim strip just above the taskbar; it can also sit on the taskbar
or float in a screen corner. It has a tray menu you can change by editing a JSON file.

The screenshots show the real widget with demo data; the desktop and taskbar around it are
illustrative.

### Above the taskbar (default)

A full-width strip. Maximized windows stop above it.

![Strip with the limits of three providers above the taskbar](docs/screenshots/above-taskbar.png)

### On the taskbar

Choose it in **Settings → Window → Docked bar**.

![Bar with the limits of three providers on the taskbar](docs/screenshots/on-taskbar.png)

### Floating

Click `⇱` on the bar to turn it into a window you can move and resize.

<img src="docs/screenshots/compact.png" alt="Compact widget with four providers in the bottom-right corner" width="392" />

The app runs the official CLIs you are already logged into. It never reads their login
tokens. When AgenticOS is open on this machine it reads that dashboard on `127.0.0.1`
(stable port 7700, testing port 7701) and does not start the CLIs again.

- How it gets the data: [docs/limit-sources.md](docs/limit-sources.md)
- How to configure and mod it: [docs/configuration.md](docs/configuration.md)
- Visual spec: [docs/design.md](docs/design.md)
- Windows checks for a release: [docs/windows-checklist.md](docs/windows-checklist.md)

## Install and run (Windows)

The quickest way: download `ai-limits-desktop-counter.exe` from the newest
[release](https://github.com/kte-source/AI-Limits-Desktop-Counter/releases/latest) and run
it. It is unsigned, so SmartScreen may ask once ("More info" → "Run anyway").

With the scripts:

1. Download the repository (Code → Download ZIP) and unpack it.
2. Double-click `Setup.cmd`. On `main` (and a ZIP of it) it downloads the released build
   into `bin\`; nothing else needs to be installed. On any other branch (`dev`, a task
   branch) it builds from source: it offers to install Node.js, Rust and the C++ build
   tools through winget when they are missing (if it installs something, close the window
   and run it again), downloads the dependencies, builds the widget and copies it to
   `bin\`. `Setup.cmd build` builds from source on `main` too.
3. Double-click `Start.cmd` to run the widget.

On the first start the widget sits as a strip just above the taskbar. ⇱ turns it into a
window; from then on it starts the way you left it.

## Use

On first launch the app copies its default config into
`%APPDATA%\AI Limits Desktop Counter\`. Demo numbers are off. Turn **Demo data** on in
Settings if you want the sample card without a CLI. **Start with Windows** adds or removes
a Run entry named `AI Limits Desktop Counter`. Automatic refresh is on, every 15 minutes,
and the first read runs at startup (then again after 1 and 3 minutes if that read fails).
The last readings are kept in `cache.json` in that same folder.

A provider that is not installed is hidden on the widget and listed in Settings. A failed
refresh keeps the last good numbers, shows a short reason on the row, and writes the full
CLI output to `log.txt` and the console. There is no console window for the CLIs
themselves.

- Drag the header to move the widget; drag any edge or corner to resize it.
- Right-click the widget for the same menu as the tray icon.
- Click a provider's name to see where its numbers come from and how to connect it.
  **Install** and **Log in** open a terminal with the CLI's installer or login.
- Settings → Window → Dock pins the widget to a screen corner; "Gap from screen edge" is
  the space it keeps from that corner. Dragging the widget sets Dock to Free.
- ⇧ next to Refresh appears only when an update is available (see Update below).
- The ⇲ button next to Refresh docks the widget to the taskbar as one line (over the
  taskbar's empty part, or just above it: Settings → Window → Docked bar). Drag the bar
  sideways or pull its ends to fit; ⇱ puts the widget back where it was.
- A provider's **Login folder** (Settings → the provider) keeps a separate CLI login for
  the widget: Log in and every read set `CLAUDE_CONFIG_DIR`, `CODEX_HOME` or `GROK_HOME`
  to that folder. Empty uses the CLI's own folder. Antigravity's `agy` has no such setting.

### Known issues

- **The widget is gone after the screens slept.** The widget now notices when monitors go
  away and come back and places itself again; if it still is not visible, use tray →
  **Bring back widget**. If the app stops reacting, it restarts itself after about a
  minute, and `log.txt` says what it was doing.

- **A console window flashes now and then.** Antigravity's `agy` starts its own updater
  (`agy.exe --bg-updater`) about every 15 minutes, also during the widget's read. When
  Windows Terminal is the default terminal app, that window opens outside the widget's
  hidden desktop and flashes. Fix: in Windows Terminal open Settings → Startup → Default
  terminal application and choose **Windows Console Host**. Settings → Help says the same.

## Update (Windows)

When a newer build exists, an **Update** button (⇧) appears next to Refresh and glows
softly. Nothing is installed until you click it:

- A released build downloads the new executable from GitHub, checks its SHA-256, puts it
  in place of the running one and restarts.
- A build from source (`dev`, a task branch) opens a terminal that runs the same update as
  `Update-Dev.cmd`: fetch, rebuild, restart.

The widget asks GitHub (`api.github.com`) 20 seconds after it starts and then every 6
hours. To ask at once, choose **Check for updates** in the tray menu (or right-click the
widget), or press **Check now** in Settings → Window; the answer shows there. The
**Check for updates** switch in Settings turns the automatic check off. Every check and its
result are in `log.txt`.

The scripts do the same from the folder. Switching branches needs
[Git for Windows](https://git-scm.com) (`winget install -e --id Git.Git`) and Node.js.

**Testing `dev` or a task branch builds the widget on your PC, so it also needs Rust and
the Microsoft C++ build tools.** Only `main` is downloaded ready-made. The update scripts
check this before they change anything; if a tool is missing they say so, offer to set it
up (`Setup.cmd tools`, which asks before installing) and leave the installed widget as it
is. If a build fails, the message names the widget that is still installed.

- `Update-Stable.cmd` fetches the newest `main` from GitHub and downloads its released
  build (no build tools; without Node.js or git it only downloads the release).
- `Update-Dev.cmd` fetches `dev` (the integration branch) and builds it
  from source.
- `Update-Test-Branch.cmd` lists the repository's branches (main and dev first; branches
  already merged into them are hidden) and switches this folder to the one you pick, so
  you can try a task branch before it is merged. Run `Update-Stable.cmd` to go back.

The console prints the change, for example `build-261208.3 -> build-261208.4`, or says the
folder is already at that build. A running widget is closed for the download or build and
started again.
A folder unpacked from a ZIP becomes a git clone on the first update. If you changed files
that belong to the repository, they are saved with `git stash` first (`git stash list`,
`git stash pop`); your settings live in the app data folder and are never touched. The
console shows a short reason when something fails; the full log is `update.log`, the build
output `build.log`.

## Mod it

Providers, the tray menu, themes, and settings are JSON. Add a provider that prints JSON
by dropping a file in the user `providers` folder with `"reader": "command"` and a `map`
of JSON pointers. See [docs/configuration.md](docs/configuration.md). Layouts are the two
built-in ones (`compact`, `minimal`). Colors and type live in `src/styles/tokens.css`.

## Develop

Build from source on Windows (this needs the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
and a working Rust toolchain):

```bash
npm install
npm run tauri build
```

The program is `src-tauri/target/release/ai-limits-desktop-counter.exe`. A desktop
shortcut should point at that file. The NSIS installer, when the bundle step succeeds, is
under `src-tauri/target/release/bundle/nsis/`. It is unsigned, so Windows SmartScreen will
warn. That is an open decision, not a bug in the installer script.

For day-to-day development:

```bash
npm install
npm run tauri dev
```

Checks:

```bash
npm run typecheck
npm run build
cargo test --workspace
npm run test:scripts
npx playwright install chromium
npm run shots
npm run shots:readme
```

`npm run shots` checks the widget and the settings window with the demo fixture and writes
verification screenshots; `npm run shots:readme` renders the showcase images in
`docs/screenshots/` from the built app in demo mode. Those checks do not cover the Windows
window, the tray, the registry, a real CLI, or a running AgenticOS.

License: [MIT](LICENSE).
