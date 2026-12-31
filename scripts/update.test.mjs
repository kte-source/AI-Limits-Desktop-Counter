// Tests for scripts/update.mjs against real git repositories in a temp folder.
// Run: npm run test:scripts
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  BUILT_MARKER,
  EXE_NAME,
  INSTALL_DIR,
  MissingToolsError,
  NEEDS_TOOLS,
  RELEASE_MARKER,
  SOURCE_MARKER,
  UpdateError,
  branchChoices,
  buildLabel,
  createLog,
  missingTools,
  objectFormat,
  parseHeads,
  readInstalled,
  update,
} from "./update.mjs";

const git = (cwd, ...args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
const ident = ["-c", "user.name=Test", "-c", "user.email=test@example.invalid"];

let tmp;
let remote; // bare repository standing in for GitHub
let work; // a clone used to push commits to `remote`

function writeTree(dir, build, extra = {}) {
  mkdirSync(join(dir, "config"), { recursive: true });
  writeFileSync(join(dir, "config", "version.json"), JSON.stringify({ build }) + "\n");
  writeFileSync(join(dir, "package-lock.json"), extra.lock ?? "{}\n");
  writeFileSync(join(dir, "README.md"), extra.readme ?? "readme\n");
}

function commit(message) {
  git(work, "add", "-A");
  git(work, ...ident, "commit", "-q", "-m", message);
}

function push(branch) {
  git(work, "push", "-q", "origin", `HEAD:refs/heads/${branch}`);
}

/** A folder like the one a user has: unpacked from a ZIP of `main`. */
function zipFolder(name) {
  const dir = join(tmp, name);
  mkdirSync(dir);
  writeTree(dir, readJson(join(work, "config", "version.json")).build);
  return dir;
}

const readJson = (file) => JSON.parse(readFileSync(file, "utf8"));

function harness(root, overrides = {}) {
  const calls = { install: 0, build: 0, release: 0, stop: 0, start: 0 };
  const log = createLog(join(root, "update.log"), { quiet: true });
  const opts = {
    root,
    log,
    repoUrl: remote,
    checkTools: () => [],
    install: async () => {
      calls.install++;
      mkdirSync(join(root, "node_modules"), { recursive: true });
    },
    build: async () => {
      calls.build++;
      mkdirSync(join(root, "target", "release"), { recursive: true });
      writeFileSync(join(root, "target", "release", EXE_NAME), "exe");
    },
    fetchRelease: async () => {
      calls.release++;
      mkdirSync(join(root, INSTALL_DIR), { recursive: true });
      writeFileSync(join(root, INSTALL_DIR, EXE_NAME), "release exe");
      writeFileSync(join(root, INSTALL_DIR, RELEASE_MARKER), "build-x\n");
    },
    widget: {
      stop: () => (calls.stop++, overrides.running ?? false),
      start: () => (calls.start++, true),
    },
    ...overrides,
  };
  delete opts.running;
  return { calls, opts };
}

before(() => {
  tmp = mkdtempSync(join(tmpdir(), "update-test-"));
  remote = join(tmp, "remote.git");
  git(tmp, "init", "-q", "--bare", "--object-format=sha256", remote);
  work = join(tmp, "work");
  git(tmp, "clone", "-q", remote, work);
  writeTree(work, "261208.3");
  commit("first");
  push("main");
  push("dev");
  push("claude/merged-task"); // tip already in main: hidden from the list
  writeFileSync(join(work, "feature.txt"), "feature\n");
  commit("feature");
  push("claude/new-task");
  git(work, "reset", "-q", "--hard", "HEAD~1");
});

after(() => rmSync(tmp, { recursive: true, force: true }));

test("labels follow the AgenticOS convention", () => {
  assert.equal(buildLabel("main", "261208.3"), "build-261208.3");
  assert.equal(buildLabel("dev", "261208.0"), "dev-261208.0");
  assert.equal(buildLabel("claude/some-task", "261208.3"), "claude-some-task-261208.3");
  assert.equal(buildLabel(null, null), "?");
});

test("ls-remote output is parsed and the hash length gives the object format", () => {
  const sha256 = "a".repeat(64);
  const heads = parseHeads(`${sha256}\trefs/heads/main\n${sha256}\trefs/heads/x/y\nzzz\tHEAD\n`);
  assert.deepEqual([...heads.keys()], ["main", "x/y"]);
  assert.equal(objectFormat(heads), "sha256");
  assert.equal(objectFormat(parseHeads(`${"b".repeat(40)}\trefs/heads/main`)), "sha1");
});

test("branch list: main and dev first, merged branches hidden", () => {
  const heads = new Map([["zeta", "1"], ["dev", "2"], ["alpha", "3"], ["main", "4"], ["old", "5"]]);
  assert.deepEqual(branchChoices(heads, new Set(["old"])), ["main", "dev", "alpha", "zeta"]);
});

test("a ZIP folder becomes a clone of main and gets the release, not a build", async () => {
  const root = zipFolder("zip");
  const { calls, opts } = harness(root);
  const result = await update({ ...opts, branch: "main" });
  assert.equal(result.changed, true);
  assert.equal(result.release, true);
  assert.equal(result.to, "build-261208.3");
  assert.equal(git(root, "branch", "--show-current"), "main");
  assert.equal(git(root, "rev-parse", "--show-object-format"), "sha256");
  assert.equal(git(root, "rev-parse", "--abbrev-ref", "@{upstream}"), "origin/main");
  // No npm ci, no build: get-release.ps1 downloads and restarts the widget itself.
  assert.deepEqual(calls, { install: 0, build: 0, release: 1, stop: 0, start: 0 });
  assert.ok(existsSync(join(root, INSTALL_DIR, EXE_NAME)));
  assert.match(readFileSync(join(root, "update.log"), "utf8"), /from a ZIP\) -> build-261208\.3/);
});

test("dev is built from source and copied to bin; an up-to-date folder is left alone", async () => {
  const root = zipFolder("clone");
  await update({ ...harness(root).opts, branch: "main" });
  const first = harness(root);
  const built = await update({ ...first.opts, branch: "dev" });
  assert.equal(built.to, "dev-261208.3");
  assert.deepEqual(first.calls, { install: 1, build: 1, release: 0, stop: 1, start: 0 });
  assert.equal(readFileSync(join(root, "target", "release", BUILT_MARKER), "utf8").trim(), git(root, "rev-parse", "HEAD"));
  assert.equal(readFileSync(join(root, INSTALL_DIR, EXE_NAME), "utf8"), "exe");
  assert.equal(existsSync(join(root, INSTALL_DIR, RELEASE_MARKER)), false);

  const again = harness(root);
  const same = await update({ ...again.opts, branch: "dev" });
  assert.equal(same.changed, false);
  assert.equal(again.calls.build, 0);

  writeTree(work, "261209.0");
  commit("next dev build");
  push("dev");
  const next = harness(root, { running: true });
  const result = await update({ ...next.opts, branch: "dev" });
  assert.equal(result.from, "dev-261208.3");
  assert.equal(result.to, "dev-261209.0");
  // node_modules exists and the lock file did not change: no npm ci.
  assert.deepEqual(next.calls, { install: 0, build: 1, release: 0, stop: 1, start: 1 });
});

test("main asks for the release every time; the download script decides if it is current", async () => {
  const root = zipFolder("main-again");
  await update({ ...harness(root).opts, branch: "main" });
  const again = harness(root);
  const same = await update({ ...again.opts, branch: "main" });
  assert.equal(same.changed, false);
  assert.equal(again.calls.release, 1);
  assert.equal(again.calls.build, 0);
});

test("local edits are stashed, not lost", async () => {
  const root = zipFolder("edited");
  await update({ ...harness(root).opts, branch: "main" });
  writeFileSync(join(root, "README.md"), "my edit\n");
  const result = await update({ ...harness(root).opts, branch: "dev" });
  assert.equal(result.stashed, 1);
  // Git for Windows may check text out with CRLF (core.autocrlf).
  assert.equal(readFileSync(join(root, "README.md"), "utf8").replace(/\r\n/g, "\n"), "readme\n");
  assert.match(git(root, "stash", "list"), /Saved by the updater before switching to dev/);
});

test("Update-Test-Branch lists branches without merged ones and switches to the pick", async () => {
  const root = zipFolder("choose");
  await update({ ...harness(root).opts, branch: "main" });
  let offered;
  const result = await update({
    ...harness(root).opts,
    choose: async (branches, current) => {
      offered = { branches, current };
      return "claude/new-task";
    },
  });
  assert.deepEqual(offered, { branches: ["main", "dev", "claude/new-task"], current: "main" });
  assert.equal(result.to, "claude-new-task-261208.3");
  assert.ok(existsSync(join(root, "feature.txt")));
});

test("cancelling the branch pick changes nothing", async () => {
  const root = zipFolder("cancel");
  const { calls, opts } = harness(root);
  const result = await update({ ...opts, choose: async () => null });
  assert.equal(result.cancelled, true);
  assert.equal(calls.build, 0);
});

test("a missing branch or an unreachable repository is a short error", async () => {
  const root = zipFolder("missing");
  await assert.rejects(update({ ...harness(root).opts, branch: "nope" }), (err) => err instanceof UpdateError && /does not exist/.test(err.message));
  await assert.rejects(
    update({ ...harness(root).opts, branch: "main", repoUrl: join(tmp, "no-such-repo") }),
    (err) => err instanceof UpdateError && /Could not reach the repository/.test(err.message),
  );
});

test("a failed build restarts the old widget and is retried next time", async () => {
  const root = zipFolder("broken");
  const failing = harness(root, {
    running: true,
    build: async () => {
      throw new UpdateError("The build failed (exit code 1).");
    },
  });
  await assert.rejects(update({ ...failing.opts, branch: "dev" }), /build failed/);
  assert.equal(failing.calls.start, 1);
  assert.equal(existsSync(join(root, "target", "release", BUILT_MARKER)), false);

  const retry = harness(root);
  const result = await update({ ...retry.opts, branch: "dev" });
  assert.equal(result.changed, true);
  assert.equal(retry.calls.build, 1);
});

test("missing build tools leave the folder and the installed widget as they were", async () => {
  const root = zipFolder("no-tools");
  await update({ ...harness(root).opts, branch: "main" });
  const head = git(root, "rev-parse", "HEAD");
  writeFileSync(join(root, "README.md"), "my edit\n");
  const { calls, opts } = harness(root, { running: true, checkTools: () => ["Rust"] });
  await assert.rejects(
    update({ ...opts, branch: "claude/new-task" }),
    (err) => err instanceof MissingToolsError && /missing: Rust\. Nothing was changed\..*still the old one: build-x/.test(err.message),
  );
  assert.equal(git(root, "rev-parse", "HEAD"), head);
  assert.equal(git(root, "branch", "--show-current"), "main");
  assert.equal(readFileSync(join(root, "README.md"), "utf8"), "my edit\n");
  assert.deepEqual(calls, { install: 0, build: 0, release: 0, stop: 0, start: 0 });
});

test("main needs no build tools", async () => {
  const root = zipFolder("no-tools-main");
  const result = await update({ ...harness(root, { checkTools: () => ["Rust"] }).opts, branch: "main" });
  assert.equal(result.release, true);
});

test("after a failed build the menu still names the installed release, not the folder's code", async () => {
  const root = zipFolder("failed-marks");
  await update({ ...harness(root).opts, branch: "main" });
  const failing = harness(root, {
    build: async () => {
      throw new UpdateError("The build failed (exit code 1).");
    },
  });
  await assert.rejects(update({ ...failing.opts, branch: "claude/new-task" }), /was NOT installed\. The widget in this folder is still the old one: build-x/);
  let offered;
  await update({
    ...harness(root).opts,
    choose: async (branches, installed, checkedOut) => {
      offered = { installed, checkedOut };
      return null;
    },
  });
  assert.deepEqual(offered, { installed: "main", checkedOut: "claude/new-task" });
});

test("a source build records which branch is installed", async () => {
  const root = zipFolder("record");
  await update({ ...harness(root).opts, branch: "dev" });
  assert.ok(existsSync(join(root, INSTALL_DIR, SOURCE_MARKER)));
  assert.equal(readInstalled(root).branch, "dev");
  assert.equal(readInstalled(root).commit, git(root, "rev-parse", "HEAD"));
});

test("tool detection: cargo, and on Windows the C++ tools", () => {
  assert.deepEqual(missingTools(() => "ok", { windows: true, env: {} }), []);
  assert.deepEqual(missingTools(() => null, { windows: true, env: {} }), ["Rust", "Microsoft C++ build tools"]);
  assert.deepEqual(missingTools(() => null, { windows: false }), ["Rust"]);
});

// Cargo cannot be hidden on a Windows runner; the .cmd side is covered by the test below.
test("with --setup-offer a missing tool ends the script at once, without a prompt", { skip: process.platform === "win32" }, () => {
  const root = join(tmp, "exit-code");
  git(tmp, "clone", "-q", "-b", "main", remote, root);
  mkdirSync(join(root, "scripts"));
  copyFileSync(fileURLToPath(new URL("./update.mjs", import.meta.url)), join(root, "scripts", "update.mjs"));
  // A PATH with git only, and a home without .cargo.
  const bin = join(tmp, "git-only");
  mkdirSync(bin);
  symlinkSync(execFileSync("which", ["git"], { encoding: "utf8" }).trim(), join(bin, "git"));
  const script = join(root, "scripts", "update.mjs");
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { env: { PATH: bin, HOME: tmp }, encoding: "utf8" });

  const offered = run("dev", "--setup-offer");
  assert.equal(offered.status, NEEDS_TOOLS, offered.stdout);
  assert.doesNotMatch(offered.stdout, /\[y\/N\]|Press any key/);
  assert.equal(run("dev").status, 1);
});

test("the update .cmd files start Setup after Node has exited", () => {
  for (const name of ["Update-Dev.cmd", "Update-Test-Branch.cmd"]) {
    const text = readFileSync(new URL(`../${name}`, import.meta.url), "utf8");
    const line = text.split(/\r?\n/).find((l) => l.startsWith("node "));
    assert.ok(line.includes(`--setup-offer & (if errorlevel ${NEEDS_TOOLS} if not errorlevel ${NEEDS_TOOLS + 1} call "%~dp0Setup.cmd" tools) & exit /b`), name);
  }
});
