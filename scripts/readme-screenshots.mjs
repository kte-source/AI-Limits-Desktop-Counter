/**
 * Generates the README screenshots (`docs/screenshots/*.png`) using the real built widget
 * rendered by Playwright against `vite preview` (demo fixture only, no personal data).
 *
 * Each scene embeds the live app in a transparent iframe over a clean desktop/browser
 * backdrop so the screenshots show the actual UI in context:
 *   1. `above-taskbar.png` — default full-width strip between a browser and the taskbar
 *   2. `on-taskbar.png`    — docked bar sitting directly on the taskbar next to Start/browser
 *   3. `compact.png`       — compact floating widget docked to the bottom-right corner
 */
import { spawn } from "node:child_process";
import { mkdir, readFile } from "node:fs/promises";
import path from "node:path";
import { chromium } from "playwright";

const root = process.cwd();
const out = process.env.README_SHOTS_DIR || path.join(root, "docs", "screenshots");
await mkdir(out, { recursive: true });

const trayIconBase64 = (await readFile(path.join(root, "src-tauri", "icons", "32x32.png"))).toString("base64");
const trayIconUri = `data:image/png;base64,${trayIconBase64}`;

const PORT = 4175;
const BASE_URL = `http://127.0.0.1:${PORT}`;

const preview = spawn(
  process.execPath,
  ["node_modules/vite/bin/vite.js", "preview", "--host", "127.0.0.1", "--port", String(PORT), "--strictPort"],
  { stdio: "inherit", detached: true },
);

function stopPreview() {
  try {
    process.kill(-preview.pid, "SIGTERM");
  } catch {
    preview.kill("SIGTERM");
  }
}

const SHARED_CSS = `
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body {
    width: 100%;
    height: 100%;
    overflow: hidden;
    font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
    background: #070b12;
    color: #dbe6f2;
    -webkit-font-smoothing: antialiased;
  }
  .desktop {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background:
      radial-gradient(900px 420px at 82% 85%, rgba(36, 94, 152, 0.32), transparent 68%),
      radial-gradient(640px 360px at 18% 12%, rgba(56, 128, 184, 0.16), transparent 70%),
      linear-gradient(150deg, #09101b 0%, #0d1626 52%, #070c14 100%);
  }

  /* Browser window */
  .browser {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    display: flex;
    flex-direction: column;
    background: #0d1117;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .browser-tabs {
    height: 36px;
    background: #161b22;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    padding: 0 0 0 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .tabs-left {
    display: flex;
    align-items: flex-end;
    gap: 4px;
    height: 100%;
  }
  .tab {
    height: 30px;
    padding: 0 14px;
    border-radius: 8px 8px 0 0;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: #8b949e;
  }
  .tab.active {
    background: #1f2630;
    color: #e6edf3;
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-bottom: none;
  }
  .tab-dot {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    background: linear-gradient(135deg, #38bdf8, #3b82f6);
    flex: none;
  }
  .tab-dot.muted {
    background: #30363d;
  }
  .tab-plus {
    width: 26px;
    height: 26px;
    margin-bottom: 3px;
    display: grid;
    place-items: center;
    color: #8b949e;
    font-size: 15px;
  }
  .win-controls {
    display: flex;
    height: 100%;
  }
  .win-btn {
    width: 44px;
    height: 100%;
    display: grid;
    place-items: center;
    color: #9ba7b4;
    font-size: 12px;
  }

  .browser-toolbar {
    height: 38px;
    background: #1f2630;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
  }
  .nav-btns {
    display: flex;
    gap: 8px;
    color: #7d8590;
    font-size: 14px;
  }
  .address-bar {
    flex: 1;
    max-width: 760px;
    height: 26px;
    border-radius: 13px;
    background: #131820;
    border: 1px solid rgba(255, 255, 255, 0.08);
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    font-size: 12px;
    color: #9ba7b4;
  }
  .address-bar .lock {
    color: #7d8590;
    display: inline-flex;
    align-items: center;
  }
  .address-bar .host {
    color: #e6edf3;
  }

  .browser-body {
    flex: 1;
    padding: 20px 36px;
    background:
      radial-gradient(600px 260px at 78% 15%, rgba(56, 189, 248, 0.05), transparent 70%),
      #0d1117;
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr) 260px;
    gap: 28px;
    overflow: hidden;
  }
  .doc-nav {
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-right: 1px solid rgba(255, 255, 255, 0.06);
    padding-right: 18px;
  }
  .doc-nav-title {
    font-size: 11px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: #6e7681;
    margin-bottom: 2px;
  }
  .doc-nav-item {
    font-size: 12.5px;
    color: #8b949e;
    padding: 4px 8px;
    border-radius: 6px;
  }
  .doc-nav-item.active {
    background: rgba(56, 189, 248, 0.1);
    color: #e6edf3;
    border-left: 2px solid #56d4ff;
  }
  .doc-main h1 {
    font-size: 19px;
    font-weight: 600;
    color: #e6edf3;
    margin-bottom: 8px;
  }
  .doc-main p {
    font-size: 13px;
    line-height: 1.55;
    color: #8b949e;
    max-width: 680px;
    margin-bottom: 12px;
  }
  .doc-code {
    background: #161b22;
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 8px;
    padding: 10px 14px;
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
    font-size: 12px;
    line-height: 1.55;
    color: #a5d6ff;
  }
  .doc-code .dim { color: #6e7681; }
  .doc-aside {
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-left: 1px solid rgba(255, 255, 255, 0.06);
    padding-left: 18px;
  }
  .doc-chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .doc-chip {
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: #8b949e;
  }
  .doc-meta {
    font-size: 12px;
    color: #6e7681;
    line-height: 1.5;
  }

  /* Windows 11 dark taskbar */
  .taskbar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 48px;
    background: linear-gradient(180deg, rgba(28, 31, 38, 0.94), rgba(20, 22, 28, 0.96));
    border-top: 1px solid rgba(255, 255, 255, 0.09);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 12px;
    z-index: 2;
  }
  .tb-widgets {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 10px;
    border-radius: 6px;
    color: #d6dde6;
    font-size: 12px;
    line-height: 1.2;
  }
  .tb-widgets small {
    display: block;
    font-size: 10.5px;
    color: #9ba5b4;
  }
  .tb-center {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .tb-left-apps {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .tb-icon {
    position: relative;
    width: 40px;
    height: 40px;
    border-radius: 6px;
    display: grid;
    place-items: center;
  }
  .tb-icon.active {
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.05);
  }
  .tb-icon.active::after {
    content: "";
    position: absolute;
    bottom: 2px;
    width: 16px;
    height: 3px;
    border-radius: 99px;
    background: #60cdff;
  }
  .tb-search {
    height: 32px;
    padding: 0 12px 0 10px;
    margin: 0 2px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.08);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: #c5ced9;
  }
  .tb-tray {
    display: flex;
    align-items: center;
    gap: 10px;
    color: #d6dde6;
    font-size: 12px;
  }
  .tb-tray-app {
    width: 18px;
    height: 18px;
    border-radius: 3px;
    display: block;
  }
  .tb-clock {
    text-align: right;
    font-size: 11.5px;
    line-height: 1.25;
    color: #e4eaf2;
    font-variant-numeric: tabular-nums;
    padding-left: 4px;
  }

  /* Live app iframe */
  iframe.app-frame {
    position: absolute;
    border: 0;
    background: transparent;
    z-index: 10;
  }
`;

const ICONS = {
  start: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none">
    <defs><linearGradient id="win" x1="0" y1="0" x2="24" y2="24" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#60cdff"/><stop offset="100%" stop-color="#0078d4"/>
    </linearGradient></defs>
    <rect x="2" y="2" width="9.2" height="9.2" rx="1.4" fill="url(#win)"/>
    <rect x="12.8" y="2" width="9.2" height="9.2" rx="1.4" fill="url(#win)"/>
    <rect x="2" y="12.8" width="9.2" height="9.2" rx="1.4" fill="url(#win)"/>
    <rect x="12.8" y="12.8" width="9.2" height="9.2" rx="1.4" fill="url(#win)"/>
  </svg>`,
  search: `<svg width="14" height="14" viewBox="0 0 20 20" fill="none" stroke="#c5ced9" stroke-width="1.8">
    <circle cx="9" cy="9" r="5.8"/><line x1="13.4" y1="13.4" x2="17.5" y2="17.5" stroke-linecap="round"/>
  </svg>`,
  explorer: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none">
    <path d="M2.5 6.5C2.5 5.4 3.4 4.5 4.5 4.5H9.2L11 6.5H19.5C20.6 6.5 21.5 7.4 21.5 8.5V17.5C21.5 18.6 20.6 19.5 19.5 19.5H4.5C3.4 19.5 2.5 18.6 2.5 17.5V6.5Z" fill="#f0b429"/>
    <rect x="2.5" y="9" width="19" height="10.5" rx="2" fill="#f7c948"/>
    <rect x="8.5" y="13" width="7" height="2.2" rx="1.1" fill="#2563eb"/>
  </svg>`,
  browser: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="12" r="9.5" fill="#1d4ed8"/>
    <path d="M12 2.5A9.5 9.5 0 0 1 21 15.2C18.8 17.6 14.8 17.4 12.6 14.8C10.9 12.8 11.4 9.7 13.7 8.4C11.2 7.8 8.3 9.2 7.6 11.9C6.9 14.5 8.4 17.3 11 18.2A9.5 9.5 0 0 1 12 2.5Z" fill="#38bdf8"/>
    <circle cx="12" cy="12" r="3.8" fill="#0ea5e9" stroke="#e0f2fe" stroke-width="1.3"/>
  </svg>`,
  terminal: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none">
    <rect x="2.5" y="4" width="19" height="16" rx="3" fill="#1f2937" stroke="#64748b" stroke-width="1.2"/>
    <path d="M7 9.5L10.5 12.5L7 15.5" stroke="#e2e8f0" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
    <line x1="12.5" y1="15.5" x2="17" y2="15.5" stroke="#60cdff" stroke-width="1.8" stroke-linecap="round"/>
  </svg>`,
  weather: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none">
    <circle cx="14.5" cy="9.5" r="4.2" fill="#fbbf24"/>
    <path d="M7 18.5H16.5C18.4 18.5 20 17 20 15.1C20 13.4 18.7 12 17 11.8C16.5 9.9 14.8 8.5 12.8 8.5C10.5 8.5 8.6 10.3 8.5 12.6C6.8 12.9 5.5 14.3 5.5 16C5.5 17.4 6.1 18.5 7 18.5Z" fill="#e2e8f0"/>
  </svg>`,
  wifi: `<svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="#d6dde6" stroke-width="1.5" stroke-linecap="round">
    <path d="M3 7.8C6.9 4.4 13.1 4.4 17 7.8"/>
    <path d="M5.7 10.8C8.1 8.7 11.9 8.7 14.3 10.8"/>
    <path d="M8.3 13.8C9.3 12.9 10.7 12.9 11.7 13.8"/>
    <circle cx="10" cy="16.2" r="1" fill="#d6dde6" stroke="none"/>
  </svg>`,
  volume: `<svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="#d6dde6" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3.5 8H6.8L10.8 4.8V15.2L6.8 12H3.5V8Z" fill="#d6dde6"/>
    <path d="M13.5 7.5C14.7 8.8 14.7 11.2 13.5 12.5"/>
    <path d="M15.6 5.5C17.8 7.9 17.8 12.1 15.6 14.5"/>
  </svg>`,
  chevron: `<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="#9ba5b4" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 10L8 6L12 10"/>
  </svg>`,
  lock: `<svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="#8b949e" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
    <rect x="3.5" y="7" width="9" height="6.5" rx="1.5"/>
    <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/>
  </svg>`,
};

function browserHtml(bottomPx) {
  return `
    <div class="browser" style="bottom: ${bottomPx}px;">
      <div class="browser-tabs">
        <div class="tabs-left">
          <div class="tab active"><span class="tab-dot"></span><span>AI Limits Desktop Counter</span></div>
          <div class="tab"><span class="tab-dot muted"></span><span>Configuration</span></div>
          <div class="tab-plus">+</div>
        </div>
        <div class="win-controls">
          <span class="win-btn">─</span>
          <span class="win-btn">□</span>
          <span class="win-btn">×</span>
        </div>
      </div>
      <div class="browser-toolbar">
        <div class="nav-btns"><span>←</span><span>→</span><span>↻</span></div>
        <div class="address-bar">
          <span class="lock">${ICONS.lock}</span>
          <span><span class="host">github.com</span>/kte-source/AI-Limits-Desktop-Counter</span>
        </div>
      </div>
      <div class="browser-body">
        <aside class="doc-nav">
          <div class="doc-nav-title">Overview</div>
          <div class="doc-nav-item active">Getting started</div>
          <div class="doc-nav-item">Docked bar &amp; layouts</div>
          <div class="doc-nav-item">Providers &amp; themes</div>
          <div class="doc-nav-item">Configuration schema</div>
        </aside>
        <main class="doc-main">
          <h1>AI Limits Desktop Counter</h1>
          <p>
            Always-on-top Windows widget for Claude Code, Codex, Antigravity, Grok, and custom JSON
            providers. Keeps your 5-hour and weekly subscription windows in sight without leaving
            your browser or editor.
          </p>
          <div class="doc-code">
            <span class="dim"># official CLIs only · no login tokens read · JSON themes &amp; providers</span><br/>
            %APPDATA%\\AI Limits Desktop Counter\\settings.json
          </div>
        </main>
        <aside class="doc-aside">
          <div class="doc-nav-title">Views</div>
          <div class="doc-chip-row">
            <span class="doc-chip">Above taskbar</span>
            <span class="doc-chip">On taskbar</span>
            <span class="doc-chip">Compact</span>
            <span class="doc-chip">Minimal</span>
          </div>
          <div class="doc-meta">
            Seven built-in dark glass themes, automatic refresh, and one-click dock switching.
          </div>
        </aside>
      </div>
    </div>
  `;
}

function trayHtml() {
  return `
    <div class="tb-tray">
      ${ICONS.chevron}
      <img class="tb-tray-app" src="${trayIconUri}" alt="" />
      ${ICONS.wifi}
      ${ICONS.volume}
      <div class="tb-clock">11:00<br/>2026-01-01</div>
    </div>
  `;
}

function aboveTaskbarPage(appUrl) {
  return `<!doctype html>
  <html><head><meta charset="utf-8"><style>${SHARED_CSS}</style></head>
  <body>
    <div class="desktop">
      ${browserHtml(80)}
      <iframe
        id="widget-frame"
        class="app-frame"
        allowtransparency="true"
        src="${appUrl}"
        style="left: 0; bottom: 48px; width: 1440px; height: 32px;"
      ></iframe>
      <div class="taskbar">
        <div class="tb-widgets">
          ${ICONS.weather}
          <div>18°C<small>Clear</small></div>
        </div>
        <div class="tb-center">
          <div class="tb-icon">${ICONS.start}</div>
          <div class="tb-search">${ICONS.search}<span>Search</span></div>
          <div class="tb-icon">${ICONS.explorer}</div>
          <div class="tb-icon active">${ICONS.browser}</div>
          <div class="tb-icon">${ICONS.terminal}</div>
        </div>
        ${trayHtml()}
      </div>
    </div>
  </body></html>`;
}

function onTaskbarPage(appUrl, barLeft, barWidth) {
  return `<!doctype html>
  <html><head><meta charset="utf-8"><style>${SHARED_CSS}</style></head>
  <body>
    <div class="desktop">
      ${browserHtml(48)}
      <div class="taskbar">
        <div class="tb-left-apps">
          <div class="tb-icon">${ICONS.start}</div>
          <div class="tb-search">${ICONS.search}<span>Search</span></div>
          <div class="tb-icon">${ICONS.explorer}</div>
          <div class="tb-icon active">${ICONS.browser}</div>
          <div class="tb-icon">${ICONS.terminal}</div>
        </div>
        ${trayHtml()}
      </div>
      <iframe
        id="widget-frame"
        class="app-frame"
        allowtransparency="true"
        src="${appUrl}"
        style="left: ${barLeft}px; bottom: 0; width: ${barWidth}px; height: 48px;"
      ></iframe>
    </div>
  </body></html>`;
}

function compactPage(appUrl, widgetHeight) {
  // The compact widget has an 8px transparent resize border (.shell padding: 8px).
  // Placing the iframe 4px from the right edge and 52px from the bottom yields the exact
  // default 12px visible gap from the right edge and from the 48px taskbar.
  return `<!doctype html>
  <html><head><meta charset="utf-8"><style>
    ${SHARED_CSS}
    .corner-browser {
      position: absolute;
      left: -340px;
      top: -120px;
      right: 120px;
      bottom: 64px;
      border-radius: 0 10px 10px 0;
      border: 1px solid rgba(255, 255, 255, 0.08);
      background: #0d1117;
      box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45);
      overflow: hidden;
    }
    .corner-browser-top {
      height: 160px;
      background: #161b22;
      border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    }
    .corner-browser-lines {
      padding: 24px 36px 24px 360px;
      display: flex;
      flex-direction: column;
      gap: 12px;
    }
    .fake-line {
      height: 10px;
      border-radius: 5px;
      background: rgba(255, 255, 255, 0.06);
    }
    .fake-block {
      margin-top: 8px;
      height: 92px;
      border-radius: 8px;
      background: #161b22;
      border: 1px solid rgba(255, 255, 255, 0.06);
    }
  </style></head>
  <body>
    <div class="desktop">
      <div class="corner-browser">
        <div class="corner-browser-top"></div>
        <div class="corner-browser-lines">
          <div class="fake-line" style="width: 64%;"></div>
          <div class="fake-line" style="width: 88%;"></div>
          <div class="fake-line" style="width: 72%;"></div>
          <div class="fake-block"></div>
          <div class="fake-line" style="width: 82%;"></div>
          <div class="fake-line" style="width: 54%;"></div>
        </div>
      </div>
      <iframe
        id="widget-frame"
        class="app-frame"
        allowtransparency="true"
        src="${appUrl}"
        style="right: 4px; bottom: 52px; width: 360px; height: ${widgetHeight}px;"
      ></iframe>
      <div class="taskbar" style="justify-content: flex-end;">
        ${trayHtml()}
      </div>
    </div>
  </body></html>`;
}

async function prepareFrame(page) {
  const frameEl = await page.locator("#widget-frame").elementHandle();
  if (!frameEl) throw new Error("missing #widget-frame");
  const frame = await frameEl.contentFrame();
  if (!frame) throw new Error("missing iframe contentFrame");
  await frame.locator(".panel").waitFor({ timeout: 10000 });
  // Match the real transparent Tauri window on Windows so the glass panel blends over the desktop.
  await frame.evaluate(() => {
    document.documentElement.dataset.browser = "0";
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  });
  await frame.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(150);
  return frame;
}

try {
  await waitFor(`${BASE_URL}/`);
  const browser = await chromium.launch();
  const context = await browser.newContext({
    deviceScaleFactor: 2,
    locale: "en-US",
    timezoneId: "Europe/Warsaw",
  });
  const page = await context.newPage();

  // Measure the compact widget's exact fit height before placing it in the corner scene.
  await page.setViewportSize({ width: 360, height: 900 });
  await page.goto(`${BASE_URL}/?demo=1&layout=compact&theme=reactor&motion=off`, { waitUntil: "networkidle" });
  await page.waitForFunction(() => document.documentElement.dataset.fitHeight);
  const compactHeight = Number(await page.evaluate(() => document.documentElement.dataset.fitHeight));

  // 1. Strip above the taskbar (default): between a maximized browser and the Start menu/taskbar.
  await page.setViewportSize({ width: 1440, height: 340 });
  await page.setContent(aboveTaskbarPage(`${BASE_URL}/?fixture=demo&bar=above-taskbar&motion=off`), {
    waitUntil: "networkidle",
  });
  const aboveFrame = await prepareFrame(page);
  const aboveOverflow = await aboveFrame.locator(".bar-line").getAttribute("data-overflow");
  if (aboveOverflow === "true") throw new Error("above-taskbar README shot overflows");
  await page.screenshot({ path: path.join(out, "above-taskbar.png") });

  // 2. Bar on the taskbar: directly on the Windows taskbar right next to Start & the browser icon.
  await page.setViewportSize({ width: 1440, height: 308 });
  await page.setContent(onTaskbarPage(`${BASE_URL}/?fixture=demo&bar=on-taskbar&motion=off`, 292, 816), {
    waitUntil: "networkidle",
  });
  const onFrame = await prepareFrame(page);
  const onOverflow = await onFrame.locator(".bar-line").getAttribute("data-overflow");
  if (onOverflow === "true") throw new Error("on-taskbar README shot overflows");
  await page.screenshot({ path: path.join(out, "on-taskbar.png") });

  // 3. Compact floating widget: docked in the bottom-right corner over the desktop and taskbar.
  const compactCanvasHeight = compactHeight + 48 + 36;
  await page.setViewportSize({ width: 480, height: compactCanvasHeight });
  await page.setContent(compactPage(`${BASE_URL}/?demo=1&layout=compact&theme=reactor&motion=off`, compactHeight), {
    waitUntil: "networkidle",
  });
  await prepareFrame(page);
  await page.screenshot({ path: path.join(out, "compact.png") });

  await browser.close();
  console.log(`README screenshots written to ${out}`);
} finally {
  stopPreview();
}

function waitFor(url) {
  return new Promise((resolve, reject) => {
    const started = Date.now();
    const tick = async () => {
      try {
        const response = await fetch(url);
        if (response.ok) return resolve();
      } catch {
        /* preview still starting */
      }
      if (Date.now() - started > 20000) return reject(new Error("vite preview did not start"));
      setTimeout(tick, 200);
    };
    tick();
  });
}
