# Windows verification checklist

Run this on a Windows machine before calling a build done. The cloud checks compile the
Rust readers, the TypeScript, and the demo screenshots. They do not open a window, a
tray, the registry, an NSIS installer, or a logged-in CLI.

- [ ] `npm run tauri dev` opens the frameless widget with no extra console window.
- [ ] The widget stays above other windows, drags, resizes, and comes back in the same
      place after a restart.
- [ ] Each dock corner snaps above the taskbar. Dragging switches the dock to free.
- [ ] The tray icon opens the menu from `tray.json`. Show/hide, refresh, and settings work.
- [ ] A left click on the tray toggles the widget.
- [ ] Settings: theme, motion, layout (compact, minimal), low-limit warning, and
      the refresh interval. A broken JSON file shows a notice and the app stays up.
- [ ] Demo data shows the frozen sample and does not spawn a CLI (no CLI lines in `log.txt`).
- [ ] With demo off and AgenticOS closed, each installed CLI shows limits or a short reason
      (`not logged in`, `no subscription`, `timeout`). The full output is in `log.txt`.
      A missing CLI is hidden on the widget and marked in Settings.
- [ ] Claude "Estimated cost" with no percent line shows "no subscription" and does not
      keep retrying. A manual refresh tries once.
- [ ] Dollar amounts appear only when that CLI's output includes a currency. Grok
      on-demand totals stay off the card.
- [ ] Quit, reopen: the last numbers are there before the next CLI read finishes.
- [ ] With AgenticOS open, the widget matches its limits panel and the log says the bridge
      connected. Closing AgenticOS falls back to the CLIs.
- [ ] Settings → a provider → **Install** opens a terminal that runs the shown command and
      stays open (winget for Anthropic, npm for OpenAI, PowerShell for xAI). After it
      finishes, **Log in** finds the new CLI without restarting the widget.
- [ ] **Log in** opens a terminal with the CLI's login and the browser sign-in; **Check
      now** then shows the limits. With the CLI missing, the panel says "not installed".
- [ ] Manual refresh updates the widget. With AgenticOS open it also updates that dashboard.
- [ ] **Start with Windows** creates
      `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value
      `AI Limits Desktop Counter`, quoted if the path has spaces. Turning it off deletes
      the value. A reboot starts the app only when the value is present.
- [ ] `npm run tauri build` produces
      `src-tauri/target/release/ai-limits-desktop-counter.exe` and an NSIS installer under
      `src-tauri/target/release/bundle/nsis/`. Install, launch from a desktop shortcut to
      that exe, then uninstall. SmartScreen is expected while the installer is unsigned.
