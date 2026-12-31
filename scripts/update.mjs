#!/usr/bin/env node
// Updates this folder to the newest commit of a GitHub branch. On main it then downloads
// the released Windows build (scripts/get-release.ps1); on any other branch it rebuilds the
// widget from source and copies it to bin\. Started by Update-Stable.cmd (main),
// Update-Dev.cmd (dev), Update-Test-Branch.cmd (pick any branch) and the widget's Update
// button. Works in a git clone and in a folder unpacked from a ZIP (it turns the folder
// into a clone on the first run).
//
// Usage: node scripts/update.mjs <branch> | --choose   [--no-pause] [--setup-offer]
//
// A branch other than main needs the build tools (Rust, C++ build tools). They are checked
// before anything in the folder changes. With --setup-offer (the .cmd files) a missing tool
// ends the script with NEEDS_TOOLS and the .cmd file starts "Setup.cmd tools": Setup asks
// its questions only after Node has exited, otherwise Node's console read takes the keys.
//
// Everything printed here also goes to update.log; the build output goes to build.log.
// Start.cmd runs bin\<exe>: the downloaded release on main, a copy of the last build elsewhere.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, copyFileSync, createWriteStream, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const DEFAULT_REPO = "https://github.com/kte-source/AI-Limits-Desktop-Counter.git";
const isWindows = process.platform === "win32";
export const EXE_NAME = isWindows ? "ai-limits-desktop-counter.exe" : "ai-limits-desktop-counter";
/** Written next to the executable after a successful build: the commit it was built from. */
export const BUILT_MARKER = ".built-commit";
/** Where Start.cmd and the Update button find the widget. */
export const INSTALL_DIR = "bin";
/** Written by get-release.ps1 next to a downloaded release: its tag. */
export const RELEASE_MARKER = "release.txt";

/** Written next to the installed source build: "<branch> <commit>". */
export const SOURCE_MARKER = "built.txt";

/** main runs the GitHub release; every other branch is built from source. */
export function usesRelease(branch) {
  return branch === "main";
}

/** A failure with a short, user-facing reason. Details are already in the log. */
export class UpdateError extends Error {}

/** The branch needs tools this PC does not have. Thrown before the folder changes. */
export class MissingToolsError extends UpdateError {}

/** Exit code that tells Update-Dev.cmd and Update-Test-Branch.cmd to run "Setup.cmd tools". */
export const NEEDS_TOOLS = 10;

/** Build tools that are missing for a build from source. Node.js is running this script. */
export function missingTools(run, { windows = isWindows, env = process.env } = {}) {
  const missing = [];
  if (run("cargo", ["--version"], { allowFail: true }) === null) missing.push("Rust");
  if (windows) {
    const vswhere = join(env["ProgramFiles(x86)"] || "C:\\Program Files (x86)", "Microsoft Visual Studio", "Installer", "vswhere.exe");
    const found = run(
      vswhere,
      ["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"],
      { allowFail: true },
    );
    if (!found) missing.push("Microsoft C++ build tools");
  }
  return missing;
}

/**
 * What the widget in bin\ really is, which can differ from the code checked out in the folder
 * (a failed build leaves the old program). `null` when nothing is installed or it is unknown.
 */
export function readInstalled(root) {
  const bin = join(root, INSTALL_DIR);
  if (!existsSync(join(bin, EXE_NAME))) return null;
  const read = (name) => {
    try {
      return readFileSync(join(bin, name), "utf8").trim();
    } catch {
      return "";
    }
  };
  const tag = read(RELEASE_MARKER);
  if (tag) return { branch: "main", commit: null, label: tag };
  const [branch, commit] = read(SOURCE_MARKER).split(/\s+/);
  return branch && commit ? { branch, commit, label: `${branch} (${commit.slice(0, 7)})` } : null;
}

/** The label the owner knows from AgenticOS: build-… on main, dev-… on dev, the branch name elsewhere. */
export function buildLabel(branch, build) {
  const number = build || "?";
  if (branch === "main") return `build-${number}`;
  if (branch === "dev") return `dev-${number}`;
  if (!branch) return number;
  return `${branch.replace(/[^A-Za-z0-9._-]+/g, "-")}-${number}`;
}

/** Branch name -> commit hash from `git ls-remote --heads` output. */
export function parseHeads(output) {
  const heads = new Map();
  for (const line of String(output || "").split(/\r?\n/)) {
    const [sha, ref = ""] = line.trim().split(/\s+/);
    if (sha && ref.startsWith("refs/heads/")) heads.set(ref.slice("refs/heads/".length), sha);
  }
  return heads;
}

/** `sha256` when the remote's hashes are 64 characters long, otherwise `sha1`. */
export function objectFormat(heads) {
  const first = heads.values().next().value;
  return first && first.length === 64 ? "sha256" : "sha1";
}

/** main and dev first, then the rest alphabetically; branches in `hidden` are left out. */
export function branchChoices(heads, hidden = new Set()) {
  const rank = (b) => (b === "main" ? 0 : b === "dev" ? 1 : 2);
  return [...heads.keys()]
    .filter((b) => b === "main" || b === "dev" || !hidden.has(b))
    .sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}

export function readBuild(root) {
  try {
    return JSON.parse(readFileSync(join(root, "config", "version.json"), "utf8")).build || null;
  } catch {
    return null;
  }
}

function fileHash(file) {
  try {
    return createHash("sha256").update(readFileSync(file)).digest("hex");
  } catch {
    return null;
  }
}

/** Console + update.log. `detail` goes only to the log. */
export function createLog(file, { quiet = false } = {}) {
  writeFileSync(file, `Update started ${new Date().toISOString()}\n`);
  return {
    file,
    say(text = "") {
      if (!quiet) console.log(text);
      appendFileSync(file, `${text}\n`);
    },
    detail(text) {
      if (text) appendFileSync(file, `${String(text).replace(/\s+$/, "")}\n`);
    },
  };
}

/** Runs a program hidden (no console window), logs its output, throws with its last error line. */
export function makeRunner(log) {
  return function run(cmd, args, { cwd, allowFail = false } = {}) {
    log.detail(`> ${cmd} ${args.join(" ")}`);
    const res = spawnSync(cmd, args, { cwd, encoding: "utf8", windowsHide: true });
    log.detail(res.stdout);
    log.detail(res.stderr);
    if (res.error) {
      if (allowFail) return null;
      throw new UpdateError(`${cmd} could not be started (${res.error.code || res.error.message}).`);
    }
    if (res.status !== 0) {
      if (allowFail) return null;
      const last = String(res.stderr || res.stdout || "").trim().split(/\r?\n/).pop() || `exit code ${res.status}`;
      const sub = args.find((a, i) => !a.startsWith("-") && args[i - 1] !== "-c") || "";
      throw new UpdateError(`${cmd} ${sub} failed: ${last}`.replace("  ", " "));
    }
    return String(res.stdout || "").trim();
  };
}

/** Runs a shell command, shows its output live and copies it to `logFile`. Resolves with the exit code. */
export function runLive(command, { cwd, logFile }) {
  return new Promise((resolve) => {
    const out = logFile ? createWriteStream(logFile) : { write() {}, end: (done) => done() };
    const child = spawn(command, { cwd, shell: true, windowsHide: true });
    const pass = (chunk) => {
      process.stdout.write(chunk);
      out.write(chunk);
    };
    child.stdout.on("data", pass);
    child.stderr.on("data", pass);
    child.on("error", (err) => {
      out.write(`\n${err.message}\n`);
      out.end(() => resolve(1));
    });
    child.on("close", (code) => out.end(() => resolve(code ?? 1)));
  });
}

/** Stops the widget started from any of `paths` and starts `paths[0]`. Only on Windows. */
export function windowsWidget(paths, run) {
  const exe = paths[0];
  const list = paths.map((path) => `'${path.replace(/'/g, "''")}'`).join(",");
  const ps = (script) =>
    run("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script], { allowFail: true });
  return {
    stop() {
      if (!isWindows) return false;
      const name = EXE_NAME.replace(/\.exe$/, "");
      const count = ps(
        `@(Get-Process -Name '${name}' -ErrorAction SilentlyContinue | Where-Object { @(${list}) -contains $_.Path } | Stop-Process -Force -PassThru).Count`,
      );
      return Number(count) > 0;
    },
    start() {
      if (!isWindows || !existsSync(exe)) return false;
      // Not hidden: it is the widget's own window.
      spawn(exe, [], { detached: true, stdio: "ignore" }).unref();
      return true;
    },
  };
}

/**
 * Updates `root` to the newest commit of `branch` (or a branch picked by `choose`) and rebuilds.
 * Dependencies (git runner, build, widget control, prompt) can be replaced in tests.
 */
export async function update({
  root,
  branch,
  choose,
  log,
  run = makeRunner(log),
  install,
  build,
  fetchRelease,
  widget,
  repoUrl,
  checkTools,
} = {}) {
  const git = (...args) => run("git", args, { cwd: root });
  const exe = join(root, "target", "release", EXE_NAME);
  const marker = join(root, "target", "release", BUILT_MARKER);
  const installed = join(root, INSTALL_DIR, EXE_NAME);
  install ??= async () => {
    log.say("Installing dependencies (npm ci)…");
    const code = await runLive("npm ci --no-fund --no-audit", { cwd: root, logFile: join(root, "npm.log") });
    if (code !== 0) throw new UpdateError(`npm ci failed (exit code ${code}). Details: ${join(root, "npm.log")}`);
  };
  build ??= async () => {
    log.say("Building the widget. Usually about a minute, longer after big changes. Output also goes to build.log.");
    const logFile = join(root, "build.log");
    const code = await runLive("npm run tauri -- build --no-bundle", { cwd: root, logFile });
    if (code !== 0) throw new UpdateError(`The build failed (exit code ${code}). Details: ${logFile}`);
  };
  fetchRelease ??= async () => {
    if (!isWindows) throw new UpdateError("The released build is for Windows. Build from source: Setup.cmd build.");
    const script = join(root, "scripts", "get-release.ps1");
    const code = await runLive(`powershell -NoProfile -ExecutionPolicy Bypass -File "${script}"`, { cwd: root });
    if (code !== 0) throw new UpdateError(`Downloading the release failed. Details: ${log.file}`);
  };
  widget ??= windowsWidget([installed, exe], run);
  checkTools ??= () => missingTools(run);

  // 1. Git and the repository address.
  if (run("git", ["--version"], { cwd: root, allowFail: true }) === null) {
    throw new UpdateError(
      "Git is not installed. Install Git for Windows (winget install -e --id Git.Git or https://git-scm.com), then run this file again.",
    );
  }
  const isClone = existsSync(join(root, ".git"));
  const origin = isClone ? run("git", ["remote", "get-url", "origin"], { cwd: root, allowFail: true }) : null;
  const url = repoUrl || origin || DEFAULT_REPO;
  log.say(`Repository: ${url}`);

  let heads;
  try {
    heads = parseHeads(git("ls-remote", "--heads", url));
  } catch (err) {
    throw new UpdateError(`Could not reach the repository. Check the internet connection. (${err.message})`);
  }
  if (!heads.size) throw new UpdateError("The repository has no branches.");

  // 2. A folder unpacked from a ZIP becomes a clone (the files are replaced by the branch's).
  if (!isClone) {
    const format = objectFormat(heads);
    log.say("This folder is not a git clone yet (unpacked from a ZIP). Setting it up as one.");
    try {
      git("init", "-q", `--object-format=${format}`);
    } catch (err) {
      throw new UpdateError(`git init failed. An older Git may not support this repository; update Git for Windows. (${err.message})`);
    }
  }
  if (!origin) git("remote", "add", "origin", url);

  // 3. Which branch.
  if (!branch) {
    const hidden = mergedBranches({ git, heads });
    const choices = branchChoices(heads, hidden);
    const current = isClone ? run("git", ["branch", "--show-current"], { cwd: root, allowFail: true }) : null;
    if (hidden.size) log.say(`${hidden.size} branch${hidden.size === 1 ? " is" : "es are"} already merged into main or dev and not listed.`);
    const missing = checkTools();
    log.say("main is downloaded ready-made. Any other branch (dev too) is built on this PC,");
    log.say("which needs Rust and the Microsoft C++ build tools.");
    log.say(missing.length ? `Missing on this PC: ${missing.join(", ")}.` : "This PC has them.");
    branch = await choose(choices, readInstalled(root)?.branch ?? null, current);
    if (!branch) {
      log.say("Nothing changed.");
      return { changed: false, cancelled: true };
    }
  }
  if (!heads.has(branch)) throw new UpdateError(`The branch "${branch}" does not exist on GitHub.`);

  // 4. Fetch.
  log.say(`Fetching ${branch}…`);
  git("fetch", "-q", "--no-tags", "origin", `+refs/heads/${branch}:refs/remotes/origin/${branch}`);
  const target = git("rev-parse", `refs/remotes/origin/${branch}`);
  const current = isClone ? run("git", ["rev-parse", "-q", "--verify", "HEAD"], { cwd: root, allowFail: true }) : null;
  const currentBranch = isClone ? run("git", ["branch", "--show-current"], { cwd: root, allowFail: true }) : null;
  const fromLabel = isClone ? buildLabel(currentBranch, readBuild(root)) : `${buildLabel(null, readBuild(root))} (from a ZIP)`;
  const built = existsSync(marker) ? readFileSync(marker, "utf8").trim() : null;

  const release = usesRelease(branch);
  const before = readInstalled(root);
  const stillInstalled = before
    ? `The widget in this folder is still the old one: ${before.label}.`
    : existsSync(installed)
      ? "The widget in this folder was not replaced."
      : "No widget is installed in this folder.";
  const upToDate = built === target && existsSync(installed) && (!before || before.commit === target);
  if (!release && current === target && currentBranch === branch && upToDate) {
    log.say(`Already at ${fromLabel} (${target.slice(0, 7)}). Nothing to do.`);
    return { changed: false, from: fromLabel, to: fromLabel };
  }

  // A source build needs tools: check before touching the folder.
  if (!release) {
    const missing = checkTools();
    if (missing.length) {
      throw new MissingToolsError(
        `${branch} is built on this PC, and it is missing: ${missing.join(", ")}. Nothing was changed. ${stillInstalled}`,
      );
    }
  }

  // 5. Local edits to tracked files are put aside, not lost.
  let stashed = 0;
  if (isClone && current) {
    const dirty = git("status", "--porcelain", "--untracked-files=no");
    if (dirty) {
      stashed = dirty.split(/\r?\n/).length;
      // A ZIP user may have no git identity; the stash commit needs one. `stash create` + `store`
      // instead of `stash push`, which fails in SHA-256 repositories with some Git versions.
      // The checkout below then discards the edits from the working tree.
      const id = ["-c", "user.name=AI Limits updater", "-c", "user.email=updater@localhost"];
      const message = `Saved by the updater before switching to ${branch}`;
      const saved = git(...id, "stash", "create", message);
      git(...id, "stash", "store", "-m", message, saved);
      log.say(`You had changes in ${stashed} file${stashed === 1 ? "" : "s"}. They are saved: git stash list / git stash pop.`);
    }
  }

  // 6. Source step: switch the folder to the fetched commit.
  const lockBefore = fileHash(join(root, "package-lock.json"));
  git("checkout", "-q", "-f", "-B", branch, `refs/remotes/origin/${branch}`);
  git("branch", "-q", `--set-upstream-to=origin/${branch}`);
  const toLabel = buildLabel(branch, readBuild(root));
  log.say(`${fromLabel} -> ${toLabel} (${target.slice(0, 7)})`);

  // 7a. main: the released build (get-release.ps1 says "already at" when it is current,
  // and closes and restarts a running widget itself).
  if (release) {
    await fetchRelease();
    log.say("Done. Start the widget with Start.cmd.");
    return { changed: current !== target || currentBranch !== branch, from: fromLabel, to: toLabel, commit: target, stashed, release: true };
  }

  // 7b. Any other branch: build. The widget is closed first because Windows locks a running executable.
  const failed = (err) =>
    new UpdateError(`${err.message || err}\n${toLabel} was NOT installed. ${stillInstalled}`, { cause: err });
  if (!existsSync(join(root, "node_modules")) || fileHash(join(root, "package-lock.json")) !== lockBefore) {
    try {
      await install();
    } catch (err) {
      throw failed(err);
    }
  }
  const wasRunning = widget.stop();
  if (wasRunning) log.say("Closed the running widget for the build.");
  try {
    await build();
    writeFileSync(marker, `${target}\n`);
    // Start.cmd and the Update button use bin\; a release tag there would be stale now.
    mkdirSync(dirname(installed), { recursive: true });
    copyFileSync(exe, installed);
    rmSync(join(dirname(installed), RELEASE_MARKER), { force: true });
    writeFileSync(join(dirname(installed), SOURCE_MARKER), `${branch} ${target}\n`);
  } catch (err) {
    throw failed(err);
  } finally {
    // Also after a failed build: the previous executable, if any, is still usable.
    if (wasRunning && widget.start()) log.say("Started the widget again.");
  }
  log.say(`Updated to ${toLabel}. Start it with Start.cmd.`);
  return { changed: true, from: fromLabel, to: toLabel, commit: target, stashed };
}

/** Branches whose tip is already in main or dev. On any git error nothing is hidden. */
function mergedBranches({ git, heads }) {
  const merged = new Set();
  const bases = ["main", "dev"].filter((b) => heads.has(b));
  try {
    git("fetch", "-q", "--no-tags", "origin", ...bases.map((b) => `+refs/heads/${b}:refs/remotes/origin/${b}`));
  } catch {
    return merged;
  }
  for (const [name, sha] of heads) {
    if (bases.includes(name)) continue;
    for (const base of bases) {
      try {
        // Exit code 0 = ancestor; a commit that was never fetched here is not merged either.
        git("merge-base", "--is-ancestor", sha, `refs/remotes/origin/${base}`);
        merged.add(name);
        break;
      } catch {
        /* not merged into this base */
      }
    }
  }
  return merged;
}

async function ask(question) {
  if (!process.stdin.isTTY) return "";
  const { createInterface } = await import("node:readline/promises");
  const rl = createInterface({ input: process.stdin, output: process.stdout });
  try {
    return (await rl.question(question)).trim();
  } finally {
    rl.close();
  }
}

/** Waits for one key press, like `pause` in a .cmd file. Without a console it returns at once. */
function waitForAnyKey(message) {
  if (!process.stdin.isTTY) return Promise.resolve();
  process.stdout.write(message);
  return new Promise((resolve) => {
    process.stdin.setRawMode(true);
    process.stdin.resume();
    process.stdin.once("data", () => {
      process.stdin.setRawMode(false);
      process.stdin.pause();
      process.stdout.write("\n");
      resolve();
    });
  });
}

async function chooseInConsole(branches, installed, checkedOut) {
  console.log("\nWhich branch should this folder run?\n");
  const note = (b) =>
    b === installed ? "   (installed now)" : b === checkedOut ? "   (code is in the folder, but not installed)" : "";
  branches.forEach((b, i) => console.log(`  ${i + 1}  ${b}${note(b)}`));
  console.log("");
  const answer = await ask("Type a number and press Enter (empty = cancel): ");
  const n = Number(answer);
  return answer && Number.isInteger(n) && n >= 1 && n <= branches.length ? branches[n - 1] : null;
}

async function main(argv) {
  const root = dirname(dirname(fileURLToPath(import.meta.url)));
  const pause = !argv.includes("--no-pause");
  const setupOffer = argv.includes("--setup-offer");
  const arg = argv.find((a) => a !== "--no-pause" && a !== "--setup-offer");
  const log = createLog(join(root, "update.log"));
  // Rust installed a moment ago may not be on PATH of this window yet.
  const pathKey = Object.keys(process.env).find((k) => k.toUpperCase() === "PATH") || "PATH";
  process.env[pathKey] = `${join(homedir(), ".cargo", "bin")}${delimiter}${process.env[pathKey] || ""}`;
  let code = 0;
  try {
    if (!arg) throw new UpdateError("Usage: node scripts/update.mjs <branch> | --choose");
    log.say(`AI Limits Desktop Counter - update`);
    log.say(`Folder: ${root}`);
    await update({ root, log, branch: arg === "--choose" ? null : arg, choose: chooseInConsole });
  } catch (err) {
    code = 1;
    log.detail(err.stack || String(err));
    log.say("");
    log.say(`Update failed: ${err instanceof UpdateError ? err.message : err.message || err}`);
    log.say(`Full log: ${log.file}`);
    if (!(err instanceof UpdateError)) console.error(err);
    if (err instanceof MissingToolsError) {
      log.say("");
      if (setupOffer) {
        log.say("Starting the setup of the build tools. It asks before installing anything.");
        log.say("When the tools are installed, run the update again.");
        // No key press here: a console read left open would take the keys meant for Setup.
        return NEEDS_TOOLS;
      }
      log.say("To set up the build tools, double-click Update-Dev.cmd in this folder.");
    }
  }
  if (pause) await waitForAnyKey("\nPress any key to close.");
  return code;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main(process.argv.slice(2)).then((code) => process.exit(code));
}
