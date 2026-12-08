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

  await open("?demo=1&layout=compact&theme=reactor");
  await page.getByText("38%", { exact: false }).first().waitFor();
  await page.getByText("Running out").first().waitFor();
  await page.getByText("Demo · 11:00").waitFor();
  await page.screenshot({ path: `${out}/compact-reactor.png` });

  await page.getByRole("button", { name: "Refresh" }).click();
  await page.locator('.panel[data-refreshing="true"]').waitFor({ timeout: 2000 });
  await page.locator('.panel[data-refreshing="false"]').waitFor({ timeout: 2000 });

  await page.setViewportSize({ width: 400, height: 920 });
  await open("?demo=1&layout=cards&theme=reactor");
  await page.getByText("Max plan").waitFor();
  await page.getByText("62% used").waitFor();
  await page.getByText("resets in 2 h 14 min").waitFor();
  await page.getByText("Running out").waitFor();
  await page.screenshot({ path: `${out}/cards-reactor.png` });

  await page.setViewportSize({ width: 360, height: 320 });
  await open("?demo=1&layout=minimal&theme=reactor");
  await page.locator(".plasma").waitFor({ state: "detached" });
  await page.screenshot({ path: `${out}/minimal-reactor.png` });

  await page.setViewportSize({ width: 360, height: 460 });
  for (const theme of ["amber", "aurora", "crimson", "graphite"]) {
    await open(`?demo=1&layout=compact&theme=${theme}`);
    await page.locator("html").getAttribute("data-theme").then((value) => {
      if (value !== theme) throw new Error(`theme ${value}`);
    });
    await page.screenshot({ path: `${out}/${theme}.png` });
  }

  await page.setViewportSize({ width: 400, height: 720 });
  await open("?demo=1&fixture=money&layout=cards");
  await page.getByText("$12.40").first().waitFor();
  await page.getByText("$42.00").first().waitFor();
  await page.getByText("spent $7.60 of $20.00").waitFor();
  const credits = page.locator('[data-money="credits"]');
  if ((await credits.getAttribute("data-meter")) !== "no") throw new Error("credits should have no meter");
  if ((await page.locator('[data-money="extra"] .plasma').count()) !== 1) throw new Error("extra usage needs a meter");
  await page.screenshot({ path: `${out}/money.png` });

  await open("?demo=1&fixture=error&layout=cards");
  for (const text of ["timeout", "not logged in", "no subscription", "exit 1: usage failed"]) {
    await page.getByText(text).first().waitFor();
  }
  await page.getByText("38%", { exact: false }).first().waitFor();
  await page.screenshot({ path: `${out}/error.png` });

  await open("?demo=1&fixture=nodata&layout=compact");
  await page.getByText("no data yet").first().waitFor();
  await page.screenshot({ path: `${out}/nodata.png` });

  await open("?demo=1&motion=off&layout=cards");
  const animation = await page.locator(".plasma span").first().evaluate((el) => getComputedStyle(el).animationName);
  if (animation !== "none") throw new Error(`motion off still animates: ${animation}`);

  await page.setViewportSize({ width: 200, height: 640 });
  await open("?demo=1&layout=compact");
  const narrow = await page.locator(".panel").getAttribute("data-layout");
  if (narrow !== "minimal") throw new Error(`narrow layout is ${narrow}`);
  await page.screenshot({ path: `${out}/narrow.png` });

  await page.setViewportSize({ width: 900, height: 1100 });
  await open("?view=settings&demo=1");
  await page.getByRole("button", { name: "Amber" }).click();
  if ((await page.locator("html").getAttribute("data-theme")) !== "amber") throw new Error("theme click failed");
  await page.getByRole("button", { name: "Cards" }).click();
  if ((await page.locator(".panel").getAttribute("data-layout")) !== "cards") throw new Error("layout click failed");
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({ path: `${out}/settings.png` });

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
