# AI Limits Desktop Counter

A tiny always-on-top Windows widget that shows what is left of your AI subscription limits
(Claude Code, Codex, Antigravity, Grok, and any provider you add in a config file): the
5-hour and weekly windows as percent left, plus dollar amounts (spend, credits) where the
provider reports them. It lives in a screen corner, can be moved and resized, and has a
tray menu you can change by editing a JSON file.

![Look the widget is based on (demo data)](docs/reference/agenticos-limits-panel.png)

**Status:** stage 1 is on `cursor/stage-1-skeleton-4099` and is not merged. The window,
tray and settings exist. Live numbers come from a local AgenticOS when one is open
(stable port 7700, testing port 7701). CLI readers are the next stage. See the plan in
[AGENTS.md](AGENTS.md).

- How it gets the data: [docs/limit-sources.md](docs/limit-sources.md). It only runs the
  official CLIs you are already logged into and never reads their login tokens. While
  AgenticOS is open it reads that dashboard on `127.0.0.1` instead.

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
- Settings → Window → Dock pins the widget to a screen corner; "Gap from screen edge" is
  the space it keeps from that corner. Dragging the widget sets Dock to Free.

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
screenshots. Demo data is off in the app until you turn it on. The checks above do not
cover the Windows window, the tray, docking, or a running AgenticOS.
- How to configure and mod it: [docs/configuration.md](docs/configuration.md).
- Visual spec: [docs/design.md](docs/design.md).

License: [MIT](LICENSE).
