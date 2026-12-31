import { spawn } from "node:child_process";
import { mkdir } from "node:fs/promises";
import { chromium } from "playwright";

const out = process.env.SHOTS_DIR || "/opt/cursor/artifacts/screenshots";
await mkdir(out, { recursive: true });

const preview = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "preview", "--host", "127.0.0.1", "--port", "4173", "--strictPort"], {
  stdio: "inherit",
  detached: true,
});

function stopPreview() {
  try {
    process.kill(-preview.pid, "SIGTERM");
  } catch {
    preview.kill("SIGTERM");
  }
}

try {
  await waitFor("http://127.0.0.1:4173/");
  const browser = await chromium.launch();
  const page = await browser.newPage({
    viewport: { width: 360, height: 460 },
    locale: "en-US",
    timezoneId: "Europe/Warsaw",
  });
  const errors = [];
  page.on("pageerror", (err) => errors.push(String(err)));

  async function open(query) {
    await page.goto(`http://127.0.0.1:4173/${query}`, { waitUntil: "networkidle" });
    await page.locator(".panel").waitFor();
  }

  await open("?demo=1&layout=compact&theme=reactor&autoHeight=0");
  await page.getByText("38%", { exact: false }).first().waitFor();
  await page.getByText("Running out").first().waitFor();
  await page.getByText("Demo · 11:00").waitFor();
  // Every percentage says which window it is.
  const labels = await page.locator('[data-provider="claude-code"] .compact-window .window-label').allTextContents();
  if (labels.join(",") !== "5h,Week") throw new Error(`compact labels are ${labels}`);
  // Each meter says when its window resets; a near reset (week under a day) is marked.
  const resets = await page.locator('[data-provider="claude-code"] .meter-reset').allTextContents();
  if (resets.join(",") !== "↻ 2h 14m,↻ 3d 6h") throw new Error(`compact resets are ${resets}`);
  if ((await page.locator('[data-provider="codex"] [data-window="seven_day"] .meter-reset').getAttribute("data-soon")) !== "true") {
    throw new Error("a weekly reset under a day is not marked");
  }
  await page.screenshot({ path: `${out}/compact-reactor.png` });

  // The resize handles carry real resize cursors.
  const cursors = await page.locator(".resize-handle").evaluateAll((nodes) => nodes.map((node) => getComputedStyle(node).cursor));
  for (const cursor of ["ns-resize", "ew-resize", "nwse-resize", "nesw-resize"]) {
    if (!cursors.includes(cursor)) throw new Error(`no ${cursor} handle: ${cursors}`);
  }
  const corner = await page.locator(".resize-handle.se").boundingBox();
  if (!corner || corner.width < 18 || corner.height < 18) throw new Error("the corner handle is too small");

  // Fit height (default): only the side edges resize, and the page asks for its content's height.
  await open("?demo=1&layout=compact&theme=reactor");
  const autoCursors = await page.locator(".resize-handle").evaluateAll((nodes) => nodes.map((node) => getComputedStyle(node).cursor));
  if (autoCursors.join(",") !== "ew-resize,ew-resize") throw new Error(`fit height handles: ${autoCursors}`);
  for (const [layout, width] of [["compact", 360], ["minimal", 360], ["minimal", 260]]) {
    await page.setViewportSize({ width, height: 900 });
    await open(`?demo=1&layout=${layout}&theme=reactor`);
    await page.waitForFunction(() => document.documentElement.dataset.fitHeight);
    const fit = Number(await page.evaluate(() => document.documentElement.dataset.fitHeight));
    if (!(fit > 150 && fit < 600)) throw new Error(`${layout} fit height is ${fit}`);
    await page.setViewportSize({ width, height: fit });
    await page.waitForTimeout(100);
    const box = await page.locator(".panel").evaluate((el) => ({ over: el.scrollHeight - el.clientHeight, wide: el.scrollWidth - el.clientWidth }));
    if (box.over > 1) throw new Error(`${layout} at its fit height still scrolls by ${box.over}`);
    if (box.wide > 0) throw new Error(`${layout} at ${width} px overflows sideways by ${box.wide}`);
    // A model group's name is one line high, with no gap under it.
    const name = await page.locator('[data-provider="antigravity"] .group-name').boundingBox();
    if (!name || name.height > 24) throw new Error(`${layout} group name is ${name?.height} px high`);
    await page.screenshot({ path: `${out}/fit-${layout}-${width}.png` });
  }
  // The minimize button is next to Refresh and the dock button.
  await page.getByRole("button", { name: "Minimize to tray" }).waitFor();
  // Antigravity's extra model group gets a line of its own with short window names.
  const group = page.locator('[data-provider="antigravity"] .minimal-group');
  if ((await group.locator(".group-name").textContent()) !== "Claude and GPT models") throw new Error("no model group line");
  const groupLabels = await group.locator(".window-label").allTextContents();
  if (groupLabels.join(",") !== "5h,Week") throw new Error(`group labels are ${groupLabels}`);
  await page.setViewportSize({ width: 360, height: 460 });

  await page.getByRole("button", { name: "Refresh" }).click();
  await page.locator('.panel[data-refreshing="true"]').waitFor({ timeout: 2000 });
  await page.locator('.panel[data-refreshing="false"]').waitFor({ timeout: 2000 });

  // A short window scrolls; the scrollbar uses the theme's accent, not the system grey.
  await page.setViewportSize({ width: 360, height: 300 });
  await open("?demo=1&layout=compact&theme=reactor");
  const scroll = await page.locator(".panel").evaluate((el) => ({ over: el.scrollHeight > el.clientHeight, color: getComputedStyle(el).scrollbarColor }));
  if (!scroll.over) throw new Error("expected the panel to scroll at 300 px");
  if (!scroll.color.startsWith("rgba(")) throw new Error(`scrollbar color is ${scroll.color}`);
  await page.screenshot({ path: `${out}/scroll.png` });

  await page.setViewportSize({ width: 360, height: 320 });
  await open("?demo=1&layout=minimal&theme=reactor");
  await page.locator(".plasma").waitFor({ state: "detached" });
  const minimalLabels = await page.locator('[data-provider="codex"] .minimal-window .window-label').allTextContents();
  if (minimalLabels.join(",") !== "5h,Week") throw new Error(`minimal labels are ${minimalLabels}`);
  await page.screenshot({ path: `${out}/minimal-reactor.png` });

  await page.setViewportSize({ width: 360, height: 460 });
  const themeBackgrounds = new Set();
  for (const theme of ["reactor", "amber", "aurora", "crimson", "graphite", "forest", "gold"]) {
    await open(`?demo=1&layout=compact&theme=${theme}`);
    await page.locator("html").getAttribute("data-theme").then((value) => {
      if (value !== theme) throw new Error(`theme ${value}`);
    });
    const bg = await page.locator(".panel").evaluate((el) => getComputedStyle(el).backgroundImage);
    themeBackgrounds.add(bg);
    if (theme !== "reactor") await page.screenshot({ path: `${out}/${theme}.png` });
  }
  if (themeBackgrounds.size !== 7) throw new Error(`expected 7 distinct theme backgrounds, got ${themeBackgrounds.size}`);

  await page.setViewportSize({ width: 400, height: 720 });
  await open("?demo=1&fixture=money&layout=compact");
  await page.getByText("$12.40").first().waitFor();
  await page.getByText("$42.00").first().waitFor();
  const credits = page.locator('[data-money="credits"]');
  if ((await credits.getAttribute("data-meter")) !== "no") throw new Error("credits should have no meter");
  await page.screenshot({ path: `${out}/money.png` });

  await open("?demo=1&fixture=error&layout=compact");
  for (const text of ["timeout", "not logged in", "no subscription", "exit 1: usage failed"]) {
    await page.getByText(text).first().waitFor();
  }
  await page.getByText("38%", { exact: false }).first().waitFor();
  await page.screenshot({ path: `${out}/error.png` });

  await open("?demo=1&fixture=nodata&layout=compact");
  await page.getByText("no data yet").first().waitFor();
  await page.screenshot({ path: `${out}/nodata.png` });

  await open("?demo=1&motion=off&layout=compact");
  const animation = await page.locator(".plasma span").first().evaluate((el) => getComputedStyle(el).animationName);
  if (animation !== "none") throw new Error(`motion off still animates: ${animation}`);

  await page.setViewportSize({ width: 200, height: 640 });
  await open("?demo=1&layout=compact");
  const narrow = await page.locator(".panel").getAttribute("data-layout");
  if (narrow !== "minimal") throw new Error(`narrow layout is ${narrow}`);
  await page.screenshot({ path: `${out}/narrow.png` });

  await page.setViewportSize({ width: 900, height: 1100 });
  await open("?view=settings&demo=1");
  for (const name of ["Reactor", "Amber", "Aurora", "Crimson", "Graphite", "Forest", "Gold"]) {
    await page.getByRole("button", { name, exact: true }).waitFor();
  }
  // Opacity slider updates --glass on .shell, which must lower .panel's glass gradient alpha.
  const panelAlpha = () =>
    page.locator(".preview .panel").evaluate((el) => {
      const bg = getComputedStyle(el).backgroundImage;
      const matches = [...bg.matchAll(/rgba\(\s*13,\s*22,\s*33,\s*([0-9.]+)\)/g)];
      return matches.map((m) => Number(m[1]));
    });
  const alphaBefore = await panelAlpha();
  await page.getByLabel("Opacity").fill("0.4");
  const alphaLow = await panelAlpha();
  if (alphaBefore.length < 2 || alphaLow.length < 2 || !(alphaLow[0] < 0.4 && alphaBefore[0] > 0.65)) {
    throw new Error(`opacity slider did not lower panel glass alpha: before=${alphaBefore} low=${alphaLow}`);
  }
  await page.getByLabel("Opacity").fill("0.9");
  await page.getByRole("button", { name: "Amber" }).click();
  if ((await page.locator("html").getAttribute("data-theme")) !== "amber") throw new Error("theme click failed");
  if ((await page.getByRole("button", { name: "Cards" }).count()) !== 0) throw new Error("the Cards layout is still offered");
  await page.getByRole("button", { name: "Minimal" }).click();
  if ((await page.locator(".preview .panel").getAttribute("data-layout")) !== "minimal") throw new Error("layout click failed");
  await page.getByRole("button", { name: "Compact" }).click();
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({ path: `${out}/settings.png` });

  // The dock gap only applies to a docked widget, and settings says so.
  await page.getByLabel("Dock", { exact: true }).selectOption("free");
  if (!(await page.getByLabel("Gap from screen edge").isDisabled())) throw new Error("gap should be off when free");
  await page.getByText("Only used when the widget is docked to a corner.", { exact: false }).waitFor();
  await page.getByLabel("Dock", { exact: true }).selectOption("bottom-right");

  // Auto-start 5h counter: opt-in (default OFF), provider checkboxes unlock when enabled.
  const startCounterBox = page.locator("#start-counter");
  const startMaster = startCounterBox.getByLabel("Start 5h counter automatically", { exact: true });
  if (await startMaster.isChecked()) throw new Error("Start 5h counter should default to OFF");
  const startAnthropic = startCounterBox.getByLabel("Start 5h counter automatically for Anthropic", { exact: true });
  if (!(await startAnthropic.isDisabled())) throw new Error("provider checkboxes should be disabled while master switch is OFF");
  await startCounterBox.scrollIntoViewIfNeeded();
  await startCounterBox.screenshot({ path: `${out}/settings-start-counter-off.png` });
  await startMaster.check();
  if (!(await startAnthropic.isEnabled()) || !(await startAnthropic.isChecked())) {
    throw new Error("provider checkbox should be enabled and checked when master switch turns ON");
  }
  await startAnthropic.uncheck();
  if (await startAnthropic.isChecked()) throw new Error("could not uncheck provider in start-counter list");
  await startCounterBox.screenshot({ path: `${out}/settings-start-counter-on.png` });
  await startMaster.uncheck();

  // The desktop settings window has no browser background: it must still be dark.
  await page.evaluate(() => { document.documentElement.dataset.browser = "0"; });
  const settingsBg = await page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor);
  if (settingsBg === "rgba(0, 0, 0, 0)" || settingsBg === "transparent") {
    throw new Error(`settings window background is ${settingsBg}`);
  }
  await page.getByRole("button", { name: "Forest" }).click();
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({ path: `${out}/settings-desktop.png` });
  await page.getByRole("button", { name: "Open config folder" }).click();
  await page.getByText("Available in the desktop app.").waitFor();
  await page.screenshot({ path: `${out}/settings-about.png`, fullPage: true });

  // Clicking a provider's name in the widget opens settings at its setup steps.
  await page.setViewportSize({ width: 360, height: 460 });
  await open("?demo=1&layout=compact");
  await page.getByRole("button", { name: "How to connect OpenAI" }).click();
  await page.waitForURL(/view=settings/);
  await page.locator("#provider-setup-codex").waitFor();
  await page.getByText("Runs: codex login", { exact: true }).waitFor();
  await page.getByText("Runs: npm install -g @openai/codex", { exact: true }).waitFor();
  await page.getByText("runs the codex command itself", { exact: false }).waitFor();
  await page.setViewportSize({ width: 560, height: 900 });
  await page.locator("#provider-codex").scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${out}/provider-setup.png` });
  // The browser preview cannot open a terminal: the button says so instead of failing silently.
  await page.locator("#provider-setup-codex").getByRole("button", { name: "Log in" }).click();
  await page.locator("#provider-setup-codex .setup-status.error").waitFor();
  await page.screenshot({ path: `${out}/provider-setup-run.png` });
  // Check now always answers in the panel: here the demo row, on the desktop the new read.
  await page.locator("#provider-setup-codex").getByRole("button", { name: "Check now" }).click();
  await page.locator('#provider-setup-codex [data-check="ok"]').waitFor();
  await page.screenshot({ path: `${out}/provider-setup-check.png` });

  // A provider with a login variable offers a folder field; a bad path says why.
  const codexPanel = page.locator("#provider-setup-codex");
  const folderField = codexPanel.getByLabel("Login folder");
  if ((await folderField.getAttribute("placeholder")) !== "%USERPROFILE%\\.codex") throw new Error("the login folder field does not show the default");
  await codexPanel.getByText("set CODEX_HOME to it", { exact: false }).waitFor();
  await folderField.fill("D:\\Logins\\codex-work");
  await folderField.press("Enter");
  await codexPanel.getByRole("button", { name: "Use default" }).waitFor();
  await codexPanel.screenshot({ path: `${out}/provider-login-folder.png` });
  await folderField.fill("logins");
  await codexPanel.locator(".notice").waitFor();
  await codexPanel.getByRole("button", { name: "Use default" }).click();
  if ((await folderField.inputValue()) !== "") throw new Error("Use default did not clear the login folder");
  // agy has no documented login variable: no field, and the panel says why.
  await page.locator("#providers .provider-toggle", { hasText: "Google" }).click();
  await page.locator("#provider-setup-antigravity").getByText("no documented setting for its login folder", { exact: false }).waitFor();
  if ((await page.locator("#provider-setup-antigravity").getByLabel("Login folder").count()) !== 0) throw new Error("agy got a login folder field");
  // Help lists the console flash and its fix.
  await page.locator("#help").getByText("Windows Console Host", { exact: false }).waitFor();
  await page.locator("#help").screenshot({ path: `${out}/help.png` });

  // The dock button turns the widget into one line at the bottom of the screen.
  await page.setViewportSize({ width: 360, height: 460 });
  await open("?demo=1&layout=compact");
  await page.getByRole("button", { name: "Dock to the taskbar" }).click();
  await page.locator(".panel.bar").waitFor();
  await page.getByRole("button", { name: "Undock" }).click();
  await page.locator('.panel[data-layout="compact"]').waitFor();

  // On the taskbar: the window is the taskbar's empty part (48 px high at 100 %).
  const taskbarBg = () => page.evaluate(() => { document.documentElement.style.background = "#1c1c1c"; });
  for (const [place, width, height, fixture] of [
    ["on-taskbar", 620, 48, "demo"],
    ["above-taskbar", 1920, 32, "demo"],
    ["on-taskbar", 620, 48, "error"],
  ]) {
    await page.setViewportSize({ width, height });
    await open(`?fixture=${fixture}&bar=${place}`);
    await taskbarBg();
    const line = await page.locator(".bar-line").boundingBox();
    if (!line || line.height > height) throw new Error(`${place} bar wraps: ${JSON.stringify(line)}`);
    const rows = await page.locator(".bar-provider").evaluateAll((nodes) => new Set(nodes.map((node) => Math.round(node.getBoundingClientRect().top))).size);
    if (rows > 1) throw new Error(`${place} bar has ${rows} rows`);
    await page.getByRole("button", { name: "Undock" }).waitFor();
    if (fixture === "demo") {
      // The countdown sits above each meter; a 5h reset under an hour is marked.
      const reset = page.locator('[data-provider="antigravity"] [data-window="five_hour"]');
      if ((await reset.locator(".bar-reset").textContent()) !== "51m") throw new Error("no countdown above the bar's meter");
      if ((await reset.getAttribute("data-soon")) !== "true") throw new Error("a 5h reset under an hour is not marked");
      const text = await reset.locator(".bar-reset").boundingBox();
      const meter = await reset.locator(".plasma").boundingBox();
      if (!text || !meter || text.y + text.height > meter.y + 0.5) throw new Error("the countdown is not above the meter");
    }
    if (place === "above-taskbar") {
      // The strip's line is centered on the screen.
      const middle = (line.x + line.width / 2) - width / 2;
      if (Math.abs(middle) > 2) throw new Error(`the strip's line is ${middle}px off center`);
    }
    await page.screenshot({ path: `${out}/bar-${place}-${fixture}.png` });
  }
  await page.getByText("not logged in", { exact: false }).first().waitFor();

  // The Update button: only when a newer build exists, next to Refresh, softly glowing.
  await page.setViewportSize({ width: 1920, height: 32 });
  await open("?fixture=demo&bar=above-taskbar&update=1");
  await taskbarBg();
  await page.getByRole("button", { name: "Update to build-261211.0" }).waitFor();
  {
    const line = await page.locator(".bar-line").boundingBox();
    const middle = (line.x + line.width / 2) - 1920 / 2;
    if (Math.abs(middle) > 2) throw new Error(`with the Update button the strip's line is ${middle}px off center`);
  }
  await page.screenshot({ path: `${out}/bar-update.png` });
  await page.setViewportSize({ width: 360, height: 460 });
  await open("?demo=1&layout=compact&autoHeight=0");
  if (await page.locator(".update-button").count()) throw new Error("the Update button shows without an update");
  await open("?demo=1&layout=compact&autoHeight=0&update=1");
  const order = await page.locator(".header-actions button").evaluateAll((nodes) => nodes.map((node) => node.getAttribute("aria-label")));
  if (order[0] !== "Update to build-261211.0" || order[1] !== "Refresh") throw new Error(`header buttons are ${order}`);
  await page.screenshot({ path: `${out}/update.png` });
  await open("?demo=1&layout=compact&autoHeight=0&update=failed");
  await page.locator('.update-button[data-failed="true"]').waitFor();
  await page.screenshot({ path: `${out}/update-failed.png` });

  // Check now in Settings: every answer is visible, and tray → Check for updates lands on it.
  await page.setViewportSize({ width: 560, height: 780 });
  for (const [state, text] of [
    ["none", "is the newest build. Checked at 11:00."],
    ["1", "build-261211.0 is available."],
    ["check-failed", "The check failed: GitHub answered 403"],
  ]) {
    await open(`?view=settings&demo=1&section=updates&update=${state}`);
    const answer = page.locator("#updates").getByText(text, { exact: false });
    await answer.waitFor();
    const box = await answer.boundingBox();
    if (!box || box.y < 0 || box.y + box.height > 780) throw new Error(`the update answer (${state}) is off screen`);
    await page.screenshot({ path: `${out}/check-updates-${state === "1" ? "found" : state}.png` });
  }
  await open("?view=settings&demo=1&section=updates&update=checking");
  if (!(await page.getByRole("button", { name: "Checking…" }).isDisabled())) throw new Error("Check now can be clicked while checking");

  await page.setViewportSize({ width: 900, height: 1100 });
  await open("?view=settings&demo=1");
  await page.getByLabel("Docked bar").selectOption("above-taskbar");

  // Build / test-branch indicator: main shows in Settings only; dev and test branches show in Settings, bar corner, and every widget view.
  await page.locator("#about").getByText("Channel: main (release)", { exact: false }).waitFor();
  await page.locator(".settings-head").getByText("main · 261208.0", { exact: true }).waitFor();
  if ((await page.locator(".branch-tag").count()) !== 0) throw new Error("main release should not show a test-build badge");

  await open("?view=settings&demo=1&branch=main-source");
  await page.locator("#about").getByText("Channel: main (source · 918173d)", { exact: false }).waitFor();
  if ((await page.locator(".branch-tag").count()) !== 0) throw new Error("main source should not show a test-build badge");

  await page.setViewportSize({ width: 1920, height: 32 });
  await open("?fixture=demo&bar=above-taskbar");
  if ((await page.locator(".branch-tag").count()) !== 0) throw new Error("main bar should not show a test-build badge");

  for (const [branch, expected, kind, slug] of [
    ["dev", "dev-261208.0", "dev", "dev"],
    ["task/test-version-badge", "task/test-version-badge", "branch", "branch"],
  ]) {
    await page.setViewportSize({ width: 1920, height: 32 });
    await open(`?fixture=demo&bar=above-taskbar&branch=${encodeURIComponent(branch)}`);
    await taskbarBg();
    const badge = page.locator(".bar-branch");
    if ((await badge.textContent()) !== expected) throw new Error(`bar badge for ${branch} is ${await badge.textContent()}`);
    if ((await badge.getAttribute("data-kind")) !== kind) throw new Error(`bar badge kind for ${branch} is ${await badge.getAttribute("data-kind")}`);
    const badgeBox = await badge.boundingBox();
    if (!badgeBox || badgeBox.x > 40) throw new Error(`bar badge is not in the left corner: ${JSON.stringify(badgeBox)}`);
    const barLine = await page.locator(".bar-line").boundingBox();
    const middle = (barLine.x + barLine.width / 2) - 1920 / 2;
    if (Math.abs(middle) > 2) throw new Error(`with ${branch} badge the strip's line is ${middle}px off center`);
    await page.screenshot({ path: `${out}/bar-above-taskbar-${slug}.png` });

    await page.setViewportSize({ width: 620, height: 48 });
    await open(`?fixture=demo&bar=on-taskbar&branch=${encodeURIComponent(branch)}`);
    await taskbarBg();
    if ((await page.locator(".bar-branch").textContent()) !== expected) throw new Error(`on-taskbar badge missing for ${branch}`);
    const onBarBox = await page.locator(".bar-branch").boundingBox();
    if (!onBarBox || onBarBox.x > 40) throw new Error(`on-taskbar badge is not in the left corner: ${JSON.stringify(onBarBox)}`);
    await page.screenshot({ path: `${out}/bar-on-taskbar-${slug}.png` });

    // Every undocked widget view (compact, compact without header, minimal, narrow) shows the test badge cleanly.
    for (const [label, query, width] of [
      ["compact", `?demo=1&layout=compact&branch=${encodeURIComponent(branch)}`, 360],
      ["noheader", `?demo=1&layout=compact&header=0&branch=${encodeURIComponent(branch)}`, 360],
      ["minimal", `?demo=1&layout=minimal&branch=${encodeURIComponent(branch)}`, 300],
      ["narrow", `?demo=1&layout=compact&branch=${encodeURIComponent(branch)}`, 200],
    ]) {
      await page.setViewportSize({ width, height: 900 });
      await open(query);
      await page.waitForFunction(() => document.documentElement.dataset.fitHeight);
      const fit = Number(await page.evaluate(() => document.documentElement.dataset.fitHeight));
      await page.setViewportSize({ width, height: fit });
      await page.waitForTimeout(80);
      const widgetBadge = page.locator(".widget-branch .branch-tag");
      if ((await widgetBadge.textContent()) !== expected) throw new Error(`${label} widget badge missing for ${branch}`);
      const box = await page.locator(".panel").evaluate((el) => ({ over: el.scrollHeight - el.clientHeight, wide: el.scrollWidth - el.clientWidth }));
      if (box.over > 1 || box.wide > 0) throw new Error(`${label} (${branch}) overflows: ${JSON.stringify(box)}`);
      if (label === "compact" || (slug === "dev" && (label === "noheader" || label === "minimal"))) {
        await page.screenshot({ path: `${out}/widget-${label}-${slug}.png` });
      }
    }

    await page.setViewportSize({ width: 900, height: 1100 });
    await open(`?view=settings&demo=1&branch=${encodeURIComponent(branch)}`);
    if ((await page.locator(".settings-head .branch-tag").textContent()) !== expected) throw new Error(`settings header badge missing for ${branch}`);
    if ((await page.locator("#about .branch-tag").textContent()) !== expected) throw new Error(`settings about badge missing for ${branch}`);
    await page.screenshot({ path: `${out}/settings-${slug}.png`, fullPage: true });
  }

  await browser.close();
  if (errors.length) throw new Error(errors.join("\n"));
  console.log(`screenshots written to ${out}`);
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
