# AI Limits Desktop Counter

A tiny always-on-top Windows widget that shows what is left of your AI subscription limits
(Claude Code, Codex, Antigravity, Grok, and any provider you add in a config file): the
5-hour and weekly windows as percent left, plus dollar amounts where the provider reports
them. It sits in a screen corner, can be moved and resized, and has a tray menu you can
change by editing a JSON file.

![Look the widget is based on (demo data)](docs/reference/agenticos-limits-panel.png)

The app runs the official CLIs you are already logged into. It never reads their login
tokens. When AgenticOS is open on this machine it reads that dashboard on `127.0.0.1`
(stable port 7700, testing port 7701) and does not start the CLIs again.

- How it gets the data: [docs/limit-sources.md](docs/limit-sources.md)
- How to configure and mod it: [docs/configuration.md](docs/configuration.md)
- Visual spec: [docs/design.md](docs/design.md)
- Windows checks for a release: [docs/windows-checklist.md](docs/windows-checklist.md)

## Use it

Build on Windows (this needs the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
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

## Mod it

Providers, the tray menu, themes, and settings are JSON. Add a provider that prints JSON
by dropping a file in the user `providers` folder with `"reader": "command"` and a `map`
of JSON pointers. See [docs/configuration.md](docs/configuration.md). Layouts are the two
built-in ones (`compact`, `minimal`). Colors and type live in `src/styles/tokens.css`.

## Install and run (Windows)

1. Download the repository (Code → Download ZIP) and unpack it.
2. Double-click `Setup.cmd`. It offers to install Node.js, Rust and the C++ build tools
   through winget when they are missing (if it installs something, close the window and
   run it again), downloads the dependencies and builds the widget.
3. Double-click `Start.cmd` to run the widget.

## Use

- Drag the header to move the widget; drag any edge or corner to resize it.
- Right-click the widget for the same menu as the tray icon.
- Click a provider's name to see where its numbers come from and how to connect it.
  **Install** and **Log in** open a terminal with the CLI's installer or login.
- Settings → Window → Dock pins the widget to a screen corner; "Gap from screen edge" is
  the space it keeps from that corner. Dragging the widget sets Dock to Free.
- The ⇲ button next to Refresh docks the widget to the taskbar as one line (over the
  taskbar's empty part, or just above it: Settings → Window → Docked bar). Drag the bar
  sideways or pull its ends to fit; ⇱ puts the widget back where it was.

## Update (Windows)

Updating needs [Git for Windows](https://git-scm.com) (`winget install -e --id Git.Git`).

- `Update-Stable.cmd` fetches the newest `main` from GitHub and rebuilds the widget.
- `Update-Dev.cmd` does the same with `dev` (the integration branch, once it exists).
- `Update-Test-Branch.cmd` lists the repository's branches (main and dev first; branches
  already merged into them are hidden) and switches this folder to the one you pick, so
  you can try a task branch before it is merged. Run `Update-Stable.cmd` to go back.

The console prints the change, for example `build-261208.3 -> build-261208.4`, or says the
folder is already at that build. A running widget is closed for the build and started again.
A folder unpacked from a ZIP becomes a git clone on the first update. If you changed files
that belong to the repository, they are saved with `git stash` first (`git stash list`,
`git stash pop`); your settings live in the app data folder and are never touched. The
console shows a short reason when something fails; the full log is `update.log`, the build
output `build.log`.

## Develop

```bash
npm run typecheck
npm run build
cargo test --workspace
npx playwright install chromium
npm run shots
```

`npm run shots` checks the widget and the settings window with the demo fixture and writes
screenshots. Those checks do not cover the Windows window, the tray, the registry, a real
CLI, or a running AgenticOS.

License: [MIT](LICENSE).
