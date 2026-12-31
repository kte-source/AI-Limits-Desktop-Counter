# Configuration and modding

Everything a user may want to change is a plain JSON file, so people can adapt the widget
and add features without rebuilding it. This document is the contract the app implements.

## Where the files live

- **Defaults** ship in the repo under `config/defaults/` and inside the app bundle. They
  are never edited at run time.
- **User files** live in the app's config folder (`%APPDATA%\AI Limits Desktop Counter\`
  on Windows). On first start the app copies the defaults there. A user file overrides the
  default with the same name; a missing key falls back to the default.
- The tray menu has **Open config folder** and **Reload config**. The app also watches the
  folder and reloads on change.
- **JSON Schemas** for every file ship in the repo under `schemas/` and are referenced by
  `"$schema"`, so editors autocomplete and validate.
- A file that does not parse or fails the schema is skipped: the widget shows a short
  notice ("tray.json: line 12, unknown action 'foo'"), the log has the full error, and the
  defaults stay in effect. The app never crashes on a user file.

```
config/
  settings.json        general settings
  tray.json            tray menu
  providers/*.json     one file per provider (built-in or custom)
  themes/*.json        extra themes
```

The widget layouts are the two built-in ones: `compact` (default) and `minimal`. There is no `layouts/*.json` plugin. `cache.json` in the user folder holds the
last CLI readings and the refresh schedule. It is not a config file and it is never
committed.

## settings.json

```json
{
  "$schema": "../schemas/settings.schema.json",
  "window": {
    "alwaysOnTop": true,
    "dock": "bottom-right",
    "margin": 12,
    "lockPosition": false,
    "scale": 1.0,
    "opacity": 0.9,
    "clickThrough": false,
    "showHeader": true,
    "taskbarDock": true,
    "taskbarPlace": "above-taskbar",
    "autoHeight": true
  },
  "refresh": { "enabled": true, "intervalMinutes": 15, "onStart": true, "startRetriesMinutes": [1, 3] },
  "layout": "compact",
  "theme": "reactor",
  "motion": "full",
  "lowThreshold": 0.15,
  "startWithWindows": false,
  "providers": ["claude-code", "codex", "antigravity", "grok"],
  "bridge": { "enabled": true, "ports": [7700, 7701], "prefer": "stable" },
  "demo": false,
  "checkUpdates": true,
  "loginFolders": {},
  "startCounter": { "enabled": false, "providers": ["claude-code", "codex", "antigravity", "grok"] }
}
```

- `dock`: `top-left`, `top-right`, `bottom-left`, `bottom-right` or `free`. A docked
  window snaps to that corner of the current monitor's work area (above the taskbar) and
  stays there when the resolution changes; dragging it switches to `free`, and the window
  position and size are remembered per monitor.
- `margin` (shown in settings as "Gap from screen edge"): the visible gap in pixels between
  a docked widget's panel and the work area's edges. The window has an invisible 8 px
  border around the panel for the resize handles; the app moves the window past the edge
  by that much, so the gap you see is the gap you set. Ignored while `dock` is `free`.
- `taskbarDock` (the dock button next to Refresh, and "Dock to the taskbar" in the tray):
  the widget becomes one line at the bottom of the screen with every provider's windows.
  On by default (with `taskbarPlace` `above-taskbar`), so a new install starts as the
  strip; the first start copies the defaults into the user's `settings.json`, so later
  starts keep whatever the user chose last.
  Undocking brings back the window's previous size, position and `dock`, which stay in
  `window.json` while the bar is shown. Dragging the bar moves it sideways only; its ends
  resize it. Its spot per place is kept in `taskbar.json` in the config folder; a strip
  stretched across the whole screen is kept as `"full": true` and fills any monitor.
- `taskbarPlace`: `on-taskbar` puts the bar over the empty part of the Windows taskbar
  (by default left of a centered taskbar's icons, after the Widgets button); Windows 11 has
  no API for taskbar widgets, so it is a topmost window that the app keeps above the
  taskbar and steps behind full-screen apps. `above-taskbar` is a strip the width of the
  work area just above the taskbar. On Windows it is registered as an app bar, like the
  taskbar itself: the work area shrinks by its height, so maximized and snapped windows
  stop above it. The space is given back when the widget undocks, hides or quits. Without a
  taskbar along the bottom edge (auto-hide, or a taskbar on another edge), `on-taskbar`
  falls back to `above-taskbar` and the log says so.
- `autoHeight` ("Fit height to content", default on): the window is as tall as its
  rows, and grows or shrinks when a provider, a notice or a wrapped line comes or goes.
  Only the side edges resize it then; the height is the content's, up to the work area's
  height (then the panel scrolls). A window docked to a bottom corner keeps its bottom
  edge; a free window keeps the edge on its half of the screen. Off: the window keeps the
  height you drag it to. The minimize button (−, next to the dock button) hides the widget;
  a left click on the tray icon or "Show / hide widget" brings it back.
- `layout`: `compact` (bars with the window name and percent left) or `minimal` (window
  names and numbers only). The `cards` layout of earlier builds was removed; a file that
  still says `cards` loads as `compact` and the log says so.
- `intervalMinutes`: 1–1440. The settings window offers 5/10/15/30/60/120 or a custom value.
- `providers`: order and visibility of the providers in the widget. A provider that is not
  installed is hidden with a one-line note in settings.
- `bridge`: when enabled, the widget syncs with a local AgenticOS on `127.0.0.1` and the
  listed ports. `prefer` is `stable`, `testing` or `any`. The preferred instance wins
  when several answer; if it is down, any instance that answers is used. See
  `docs/limit-sources.md`.
- `demo`: sample numbers. Off by default. While it is on, the bridge and the CLIs are
  not drawn.
- `checkUpdates` (Settings → Window → "Check for updates", default on): 20 s after the
  start and then every 6 hours the widget asks `api.github.com` whether a newer build
  exists: a released build compares its build number with the newest GitHub Release, a
  build from source compares its commit with its branch. A newer build shows the Update
  button next to Refresh; nothing is downloaded or installed until it is clicked. A
  build without git information (e.g. from a source ZIP) never checks. Off: no
  automatic request. **Check now** under the switch and tray → **Check for updates** ask
  at once, also while it is off, and show the answer in Settings.
- `startWithWindows`: on Windows, the app writes or removes the Run value
  `AI Limits Desktop Counter` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
  The command is the current executable, quoted when the path contains spaces. On other
  systems the value is saved and the log says it applies only on Windows.
- `startCounter` (Settings → Refresh → "Start 5h counter automatically", default off):
  `enabled` (boolean) and `providers` (array of provider ids). When enabled, if a fresh
  healthy CLI read reports a selected provider's `five_hour` window as idle (0% used and
  no active reset countdown) and its persistent `counterStartFlag` in `cache.json` is `0`,
  the widget persists `counterStartFlag = 1` first, runs the provider's tiny `"hi"`
  command hidden on the invisible desktop, and on success performs one immediate follow-up
  limit read. Once the `five_hour` window becomes active (`used > 0` or a future reset
  time), `counterStartFlag` resets to `0`. Skipped in Demo mode, while AgenticOS is
  connected, or for providers without a `five_hour` window.

## tray.json

The tray menu is data. Items are shown in order.

```json
{
  "$schema": "../schemas/tray.schema.json",
  "leftClick": "toggle-widget",
  "items": [
    { "type": "action", "label": "Show / hide widget", "action": "toggle-widget" },
    { "type": "action", "label": "Bring back widget", "action": "bring-back" },
    { "type": "action", "label": "Refresh now", "action": "refresh-all" },
    { "type": "action", "label": "Check for updates", "action": "check-updates" },
    { "type": "separator" },
    { "type": "toggle", "label": "Always on top", "setting": "window.alwaysOnTop" },
    { "type": "toggle", "label": "Lock position", "setting": "window.lockPosition" },
    { "type": "choice", "label": "Dock", "setting": "window.dock",
      "options": ["top-left", "top-right", "bottom-left", "bottom-right", "free"] },
    { "type": "toggle", "label": "Dock to the taskbar", "setting": "window.taskbarDock" },
    { "type": "choice", "label": "Layout", "setting": "layout", "options": ["compact", "minimal"] },
    { "type": "separator" },
    { "type": "action", "label": "Settings…", "action": "open-settings" },
    { "type": "action", "label": "Open config folder", "action": "open-config-folder" },
    { "type": "action", "label": "Reload config", "action": "reload-config" },
    { "type": "separator" },
    { "type": "open", "label": "Claude usage page", "target": "https://claude.ai/settings/usage" },
    { "type": "action", "label": "Quit", "action": "quit" }
  ]
}
```

The same menu opens when you right-click the widget. A `tray.json` from an older build
that has `toggle-widget` but no `bring-back` gets the Bring back item right after it when
it loads, and one that has `refresh-all` but no `check-updates` gets Check for updates
right after it (the file on disk is not changed).

Item types:

| type | fields | does |
|---|---|---|
| `action` | `action` | a built-in action: `toggle-widget`, `bring-back` (shows the widget and places it again from scratch, with a fresh app bar and a reloaded page), `refresh-all`, `refresh:<provider>`, `check-updates` (asks GitHub for a newer build now and shows the answer in Settings), `open-settings`, `open-config-folder`, `reload-config`, `open-log`, `quit` |
| `toggle` | `setting` | flips a boolean in `settings.json` and shows a check mark |
| `choice` | `setting`, `options` | a submenu with radio items for one setting |
| `submenu` | `items` | nested items |
| `open` | `target` | opens a URL or a file/folder with the system handler |
| `command` | `command`, `args`, `cwd` | runs a program hidden; its exit code and first error line show as a tray notification |
| `separator` | | a line |

`label` is plain English text; a mod may write its own language. A `command` item runs
exactly what its author wrote; the app never downloads or installs anything.

## providers/*.json

One file per provider. Built-in providers point at a Rust reader; anyone can add a
provider with the generic `command` reader and a JSON mapping.

```json
{
  "$schema": "../../schemas/provider.schema.json",
  "id": "claude-code",
  "name": "Anthropic",
  "tile": "AN",
  "color": "217, 89, 38",
  "reader": "builtin:claude-code",
  "command": { "program": "claude", "paths": ["%USERPROFILE%\\.local\\bin\\claude.exe"], "env": {} },
  "timeoutSeconds": 45,
  "links": { "usage": "https://claude.ai/settings/usage" },
  "setup": {
    "install": "Claude Code, the claude command (installed with winget).",
    "login": "Sign in with a Pro or Max subscription in the browser.",
    "installCommand": { "program": "winget", "args": ["install", "-e", "--id", "Anthropic.ClaudeCode"] },
    "loginArgs": ["auth", "login"]
  }
}
```

A custom provider (the generic reader runs the command, parses stdout as JSON and maps
fields with JSON Pointers):

```json
{
  "id": "my-provider",
  "name": "My Provider",
  "tile": "MP",
  "color": "120, 200, 90",
  "reader": "command",
  "command": { "program": "my-cli", "args": ["usage", "--json"] },
  "timeoutSeconds": 20,
  "map": {
    "plan": "/plan",
    "windows": [
      { "id": "daily", "label": "Day", "usedPercent": "/daily/used_pct", "resetsAt": "/daily/reset_epoch", "resetsAtUnit": "s" }
    ],
    "money": [
      { "id": "credits", "label": "Credits", "currency": "USD", "balance": "/credits/remaining" }
    ]
  }
}
```

- `usedPercent` (0–100), `usedFraction` (0–1) or `remainingFraction` (0–1): one of them.
- `resetsAt`: ISO string or epoch (`resetsAtUnit`: `s` or `ms`).
- `money`: `spent` + `limit`, or `balance`, plus `currency`.
- `env` sets environment variables for the CLI (e.g. a non-default `CODEX_HOME`).
- `setup` (optional): plain-text `install` and `login` steps. Clicking a provider's name in
  the widget opens settings at that provider, which shows where its data comes from now,
  the ways to connect it, these steps and the provider file to edit.
  - `setup.installCommand` (optional, `program` + `args`) adds an **Install** button. It
    runs in a new, visible terminal window that stays open (`cmd /k`), so the user sees
    prompts and progress. The program must be on PATH (`winget`, `npm`, `powershell`).
  - `setup.loginArgs` (optional) adds a **Log in** button: the provider's own
    `command.program` (found the same way as for reading, with its `env`) runs with these
    arguments in a new terminal. `[]` starts the program alone, for CLIs that log in on
    their first start.
  - Arguments may not contain `"`, `%` or `!` (cmd would expand them); such a button shows
    the reason instead of running. The panel shows the exact command next to each button.
  - `setup.loginFolder` (optional, `env` + `default`) names the environment variable that
    moves the CLI's login folder (`CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `GROK_HOME`) and the
    CLI's own folder. The setup panel then shows a **Login folder** field. The folder the
    user enters is saved in `settings.json` under `loginFolders` (`{ "codex":
    "D:\\Logins\\codex" }`); Log in creates it and sets the variable, and every read
    sets it too. A folder that does not exist is the row's issue (no fallback to the
    default login). Empty keeps the default. It overrides the same variable in `env`.
- `links.install` (optional, `https://` only): shown as "Open install page", for CLIs with
  no one-line installer.
- `links.usage` (optional, `https://` only): shown as "Open usage page" in the provider's
  setup steps.
- `startCounterArgs` (optional, array of strings): arguments passed to `command.program`
  when `startCounter` triggers for an idle 5-hour window. An empty array `[]` disables
  auto-start for that provider; omitting it uses the built-in reader's default if one
  exists, or leaves a custom `command` provider unsupported.
- A provider file with the id of a built-in provider overrides its fields (e.g. color or
  timeout) without replacing the reader.

## themes/*.json

```json
{ "id": "forest", "name": "Forest",
  "tokens": { "bg-0": "#040805", "panel-rgb": "12, 24, 16", "accent-rgb": "90, 220, 140",
              "accent-3-rgb": "150, 200, 255", "text-1": "#e8f5ec", "text-2": "#a3c6ad", "text-3": "#718a78" } }
```

Only the token names listed in `docs/design.md` are accepted; anything else is ignored with
a notice. Status colors cannot be overridden.

## Adding a feature that needs code

A new built-in reader is a `reader` name handled in `crates/core/src/readers/mod.rs`, a
pure parser with invented fixtures, and a note in `docs/limit-sources.md`. A new tray
action is a match arm in the shell (`src-tauri/src/lib.rs`) plus the action name in
`tray.json`. Prefer a `command` provider when the data already comes out as JSON.
