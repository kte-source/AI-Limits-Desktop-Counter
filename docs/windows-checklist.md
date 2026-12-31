# Windows verification checklist

Run this on a Windows machine before calling a build done. The cloud checks compile the
Rust readers, the TypeScript, and the demo screenshots. They do not open a window, a
tray, the registry, an NSIS installer, or a logged-in CLI.

- [ ] `npm run tauri dev` opens the frameless widget with no extra console window.
- [ ] The widget stays above other windows, drags, resizes, and comes back in the same
      place after a restart.
- [ ] Each dock corner snaps above the taskbar. Dragging switches the dock to free.
- [ ] Fit height (default): the window ends right under the last row, in compact and
      minimal, at 100 % and 150 % scale. Switching layout, hiding a provider or narrowing
      the window so rows wrap resizes it at once. Docked to a bottom corner the bottom
      edge stays put; only the side edges resize. Off in settings: all edges resize again.
- [ ] Minimal with Antigravity's extra model group: the group sits on its own line under
      Google, nothing runs off the right edge, and narrowing the window wraps the numbers.
- [ ] The minimize button (−) hides the widget; a left click on the tray icon brings it
      back in the same place. On the docked bar it does the same.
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
- [ ] Settings → OpenAI → **Login folder** `D:\Logins\codex` (any empty folder), Enter,
      **Log in**: the folder is created and the login lands there (`auth.json` inside);
      **Check now** reads with it. A folder that does not exist shows "does not exist" on
      the row. **Use default** goes back to `%USERPROFILE%\.codex`. Same for Anthropic
      (`CLAUDE_CONFIG_DIR`) and xAI (`GROK_HOME`).
- [ ] Manual refresh updates the widget. With AgenticOS open it also updates that dashboard.
- [ ] **Start with Windows** creates
      `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value
      `AI Limits Desktop Counter`, quoted if the path has spaces. Turning it off deletes
      the value. A reboot starts the app only when the value is present.
- [ ] `npm run tauri build` produces
      `src-tauri/target/release/ai-limits-desktop-counter.exe` and an NSIS installer under
      `src-tauri/target/release/bundle/nsis/`. Install, launch from a desktop shortcut to
      that exe, then uninstall. SmartScreen is expected while the installer is unsigned.

## Dock to the taskbar

- [ ] The dock button (⇲, next to Refresh) turns the widget into one line. With a centered
      Windows 11 taskbar it sits over the taskbar's empty part, left of the icons and right
      of the Widgets button, without covering Start or a pinned icon. Undock (⇱) brings
      back the previous size, position and corner.
- [ ] Clicking the taskbar, Start or a pinned icon: the bar comes back above the taskbar
      within a quarter of a second and does not flicker while the taskbar has focus.
- [ ] A full-screen video or game covers the bar; leaving full screen shows it again.
- [ ] Dragging the bar moves it sideways only and it stays on the taskbar row; pulling its
      left or right end resizes it. After a restart it comes back where it was left.
- [ ] Settings → Docked bar → Above the taskbar: a full-width strip just above the
      taskbar. With an auto-hidden taskbar, "On the taskbar" falls back to that strip and
      `log.txt` says so.
- [ ] At 125 % and 150 % display scale the bar is as high as the taskbar and its text fits.
- [ ] No console window flashes while the bar is shown, also during Refresh and the timed
      refresh with all four CLIs installed. `log.txt` has no "the read ran on the normal
      desktop" note.
- [ ] Above the taskbar: a maximized browser ends at the strip's top edge instead of going
      under it, and so does a window snapped to the bottom half. Undock, hide (−) or Quit:
      maximized windows grow back down to the taskbar. Switching to "On the taskbar" gives
      the row back too. `log.txt` says "strip registered as an app bar" and "removed".
- [ ] Kill the app from Task Manager while the strip is shown, start it again: the strip
      comes back in one row (not two), and undocking frees the space.
- [ ] Let the screens go to sleep (or switch a monitor off) for a few minutes with the strip
      shown, then wake them: within a few seconds the strip is back on its monitor and the
      tray menu works. `log.txt` has a "displays:" line and "the displays changed (…):
      placing the widget again".
- [ ] Stretch the strip across the whole screen, let the screens sleep and wake them: it
      comes back full width, not half. `taskbar.json` has `"full": true`.
- [ ] Tray → Bring back widget shows the widget, registers the strip again and reloads its
      page. An old `tray.json` gets this item right after "Show / hide widget".
- [ ] If the window's thread ever stops answering, `log.txt` says "has not answered for
      10 s (last step: …)", and after about a minute the app restarts itself.
- [ ] `log.txt` stays under about 5 MB (the older part moves to `log.1.txt`), and "Reload
      config" lines no longer appear every minute.

## Releases and updates

- [ ] The newest GitHub Release has `ai-limits-desktop-counter.exe` and its `.sha256`.
      Downloading and double-clicking the executable alone starts the widget.
- [ ] On a PC without Rust: `Update-Test-Branch.cmd` says branches are built from source,
      lists what is missing, changes nothing when a branch is picked, offers the setup, and
      "(installed now)" stays on the build in `bin\`.
- [ ] A fresh ZIP of `main`: `Setup.cmd` downloads into `bin\` without asking for Node.js,
      Rust or the C++ tools, and `Start.cmd` runs it. A new install starts as the strip
      above the taskbar; after ⇱ and a restart it starts as a window.
- [ ] `Update-Stable.cmd` on a current folder says "Already at build-…".
- [ ] With an older release running, ⇧ appears next to Refresh within about a minute and
      glows softly. Clicking it closes the widget and starts the new build; `log.txt` says
      "update: … is in place, restarting" and, at the next start, "update: removed ….old".
- [ ] After that update the widget shows the new build (not the folder's older
      `config\version.json`), no ⇧ comes back, and `bin\release.txt` holds the new tag, so
      `Update-Stable.cmd` says "Already at build-…".
- [ ] A folder on `dev` (or a task branch) with a newer commit on GitHub: ⇧ opens a
      terminal that fetches, rebuilds and restarts the widget.
- [ ] Tray → Check for updates (also in the right-click menu, also with an older
      `tray.json`) opens Settings at the update line and shows the answer; Check now does
      the same. With the network off it says why the check failed.
- [ ] Settings → Check for updates off: no ⇧ and no "update available" or "update check" lines in `log.txt` after a
      restart.
- [ ] No console window flashes during the check.
