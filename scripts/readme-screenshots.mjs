/**
 * Generates the README screenshots (`docs/screenshots/*.png`) using the real built widget
 * rendered by Playwright against `vite preview` (demo fixture only, no personal data).
 *
 * GitHub shows README images about 840 px wide, so the bar scenes stay under 950 px and
 * hide one demo provider (as if it were turned off in Settings) to keep the numbers readable.
 * The desktop, browser edge and taskbar around the widget are drawn here, not captured:
 *   1. `above-taskbar.png` — default full-width strip between the browser bottom edge and
 *                            the Windows taskbar / Start menu
 *   2. `on-taskbar.png`    — docked bar sitting directly on the taskbar next to Start and
 *                            the browser icon
 *   3. `compact.png`       — compact floating widget docked in the bottom-right corner
 *                            above the taskbar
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
      radial-gradient(520px 320px at 78% 72%, rgba(32, 92, 160, 0.28), transparent 72%),
      radial-gradient(380px 260px at 18% 18%, rgba(56, 134, 196, 0.14), transparent 70%),
      linear-gradient(155deg, #080f1a 0%, #0c1524 55%, #070c14 100%);
  }

  /* Slim bottom slice of a dark browser window so the widget strip stays the star. */
  .browser-edge {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    background: #0d1117;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .browser-content {
    position: absolute;
    inset: 0 14px 0 0;
    padding: 12px 32px 0;
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    color: #6e7681;
    font-size: 12.5px;
  }
  .browser-page-fade {
    position: absolute;
    inset: 0 14px auto 0;
    height: 22px;
    background: linear-gradient(180deg, rgba(13, 17, 23, 0.72), transparent);
    pointer-events: none;
  }
  .browser-scrollbar {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 14px;
    background: #161b22;
    border-left: 1px solid rgba(255, 255, 255, 0.05);
    display: flex;
    justify-content: center;
    padding: 6px 0;
  }
  .browser-scrollbar-thumb {
    width: 6px;
    height: 24px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.2);
  }
  .browser-url-pill {
    position: absolute;
    left: 0;
    bottom: 0;
    padding: 3px 10px 3px 8px;
    border-radius: 0 4px 0 0;
    background: #1c2128;
    border-top: 1px solid rgba(255, 255, 255, 0.09);
    border-right: 1px solid rgba(255, 255, 255, 0.09);
    font-size: 11px;
    color: #9ba7b4;
    letter-spacing: 0.01em;
  }

  /* Windows 11 dark taskbar */
  .taskbar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 48px;
    background: linear-gradient(180deg, rgba(28, 31, 38, 0.95), rgba(20, 22, 28, 0.98));
    border-top: 1px solid rgba(255, 255, 255, 0.09);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 10px;
    z-index: 2;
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
    gap: 2px;
  }
  .tb-icon {
    position: relative;
    width: 38px;
    height: 38px;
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
    height: 30px;
    padding: 0 12px 0 10px;
    margin: 0 2px;
    border-radius: 15px;
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.08);
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: #c5ced9;
  }
  .tb-tray {
    display: flex;
    align-items: center;
    gap: 9px;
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
    padding-left: 3px;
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
  start: `<svg width="21" height="21" viewBox="0 0 24 24" fill="none">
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
  explorer: `<svg width="21" height="21" viewBox="0 0 24 24" fill="none">
    <path d="M2.5 6.5C2.5 5.4 3.4 4.5 4.5 4.5H9.2L11 6.5H19.5C20.6 6.5 21.5 7.4 21.5 8.5V17.5C21.5 18.6 20.6 19.5 19.5 19.5H4.5C3.4 19.5 2.5 18.6 2.5 17.5V6.5Z" fill="#f0b429"/>
    <rect x="2.5" y="9" width="19" height="10.5" rx="2" fill="#f7c948"/>
    <rect x="8.5" y="13" width="7" height="2.2" rx="1.1" fill="#2563eb"/>
  </svg>`,
  browser: `<svg width="21" height="21" viewBox="0 0 24 24" fill="none">
    <circle cx="12" cy="12" r="9.5" fill="#1d4ed8"/>
    <path d="M12 2.5A9.5 9.5 0 0 1 21 15.2C18.8 17.6 14.8 17.4 12.6 14.8C10.9 12.8 11.4 9.7 13.7 8.4C11.2 7.8 8.3 9.2 7.6 11.9C6.9 14.5 8.4 17.3 11 18.2A9.5 9.5 0 0 1 12 2.5Z" fill="#38bdf8"/>
    <circle cx="12" cy="12" r="3.8" fill="#0ea5e9" stroke="#e0f2fe" stroke-width="1.3"/>
  </svg>`,
  terminal: `<svg width="21" height="21" viewBox="0 0 24 24" fill="none">
    <rect x="2.5" y="4" width="19" height="16" rx="3" fill="#1f2937" stroke="#64748b" stroke-width="1.2"/>
    <path d="M7 9.5L10.5 12.5L7 15.5" stroke="#e2e8f0" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
    <line x1="12.5" y1="15.5" x2="17" y2="15.5" stroke="#60cdff" stroke-width="1.8" stroke-linecap="round"/>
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
};

function browserEdgeHtml(bottomPx) {
  return `
    <div class="browser-edge" style="bottom: ${bottomPx}px;">
      <div class="browser-page-fade"></div>
      <div class="browser-url-pill">github.com/kte-source/AI-Limits-Desktop-Counter</div>
      <div class="browser-scrollbar"><div class="browser-scrollbar-thumb"></div></div>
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

function aboveTaskbarPage(appUrl, width) {
  return `<!doctype html>
  <html><head><meta charset="utf-8"><style>${SHARED_CSS}</style></head>
  <body>
    <div class="desktop">
      ${browserEdgeHtml(80)}
      <iframe
        id="widget-frame"
        class="app-frame"
        allowtransparency="true"
        src="${appUrl}"
        style="left: 0; bottom: 48px; width: ${width}px; height: 32px;"
      ></iframe>
      <div class="taskbar">
        <div></div>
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
      ${browserEdgeHtml(48)}
      <div class="taskbar">
        <div class="tb-left-apps">
          <div class="tb-icon">${ICONS.start}</div>
          <div class="tb-icon active">${ICONS.browser}</div>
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
  <html><head><meta charset="utf-8"><style>${SHARED_CSS}</style></head>
  <body>
    <div class="desktop">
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

/** The widest demo provider (two model groups) is left out of the bar scenes. */
const BAR_HIDDEN_PROVIDER = "antigravity";

async function prepareFrame(page, hiddenProvider) {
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
  if (hiddenProvider) {
    const provider = frame.locator(`.bar-provider[data-provider="${hiddenProvider}"]`);
    if ((await provider.count()) !== 1) throw new Error(`missing demo provider ${hiddenProvider}`);
    await provider.evaluate((node) => node.remove());
    // The bar checks its overflow only when it changes size: nudge it so the fade at its end goes.
    const width = await frameEl.evaluate((el) => el.clientWidth);
    for (const next of [width - 40, width]) {
      await frameEl.evaluate((el, px) => { el.style.width = `${px}px`; }, next);
      await page.waitForTimeout(100);
    }
  }
  await frame.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(150);
  return frame;
}

function overflows(frame) {
  return frame.locator(".bar-line").evaluate((node) => node.scrollWidth > node.clientWidth + 1);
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

  // 1. Strip above the taskbar (default): slim browser bottom edge + real 32px strip + Windows taskbar.
  const aboveWidth = 940;
  await page.setViewportSize({ width: aboveWidth, height: 132 });
  await page.setContent(aboveTaskbarPage(`${BASE_URL}/?fixture=demo&bar=above-taskbar&motion=off`, aboveWidth), {
    waitUntil: "networkidle",
  });
  const aboveFrame = await prepareFrame(page, BAR_HIDDEN_PROVIDER);
  if (await overflows(aboveFrame)) throw new Error("above-taskbar README shot overflows");
  await page.screenshot({ path: path.join(out, "above-taskbar.png") });

  // 2. Bar on the taskbar: slim browser bottom edge + Windows taskbar with real 48px bar next to Start/browser.
  await page.setViewportSize({ width: 880, height: 100 });
  await page.setContent(onTaskbarPage(`${BASE_URL}/?fixture=demo&bar=on-taskbar&motion=off`, 100, 590), {
    waitUntil: "networkidle",
  });
  const onFrame = await prepareFrame(page, BAR_HIDDEN_PROVIDER);
  if (await overflows(onFrame)) throw new Error("on-taskbar README shot overflows");
  await page.screenshot({ path: path.join(out, "on-taskbar.png") });

  // 3. Compact floating widget: clean bottom-right corner above the taskbar (no distracting fake window).
  const compactCanvasHeight = compactHeight + 48 + 20;
  await page.setViewportSize({ width: 392, height: compactCanvasHeight });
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
