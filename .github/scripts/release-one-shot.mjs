import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { stampReleaseVersion } from "./stamp-release-version.mjs";

const defaultRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

/** Tracked paths touched by stampReleaseVersion; never use git add -A from this script. */
export const RELEASE_VERSION_PATHS = [
  "package.json",
  "src-tauri/tauri.conf.json",
  "src-tauri/Cargo.toml",
  "src-tauri/Cargo.lock",
];

const bumpKinds = new Set(["patch", "minor", "major"]);

export function buildReleaseCommitMessage(version) {
  return `chore: release v${version}`;
}

export function parseReleaseLazyArgs(argv) {
  const args = argv.slice(2);
  let bump = null;
  let skipUpload = false;
  for (const token of args) {
    if (token === "--help" || token === "-h") {
      return { help: true, bump: bump ?? "patch", skipUpload };
    }
    if (token === "--skip-upload") {
      skipUpload = true;
      continue;
    }
    if (token.startsWith("-")) {
      throw new Error(`Unknown option ${token}`);
    }
    if (!bumpKinds.has(token)) {
      throw new Error(`Expected patch, minor, or major, got ${token}`);
    }
    if (bump) {
      throw new Error("Expected at most one bump kind (patch, minor, major)");
    }
    bump = token;
  }
  return { help: false, bump: bump ?? "patch", skipUpload };
}

function runCommand(binary, args, root, label) {
  const result = spawnSync(binary, args, {
    cwd: root,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });
  if (result.status !== 0) {
    const detail = (result.stderr || result.stdout || "").trim();
    const suffix = detail ? `: ${detail}` : "";
    throw new Error(`${label} failed (exit ${result.status})${suffix}`);
  }
  return (result.stdout || "").trim();
}

export function assertCleanTrackedWorktree(root, run = runCommand) {
  const status = run("git", ["status", "--porcelain", "--untracked-files=no"], root, "git status");
  if (status) {
    throw new Error(
      "Commit all tracked changes before release:lazy (only version files are committed by this command).",
    );
  }
}

export function assertCommandAvailable(name, root, run = runCommand) {
  run(name, ["--version"], root, `${name} --version`);
}

function emptyNotesPath(root) {
  const dir = join(root, "tmp", "release-one-shot");
  mkdirSync(dir, { recursive: true });
  const path = join(dir, "empty-notes.md");
  writeFileSync(path, "", "utf8");
  return path;
}

export function runReleaseOneShot(options, root = defaultRoot) {
  const { bump, skipUpload } = options;
  assertCommandAvailable("git", root);
  assertCommandAvailable("gh", root);
  assertCleanTrackedWorktree(root);

  const version = stampReleaseVersion(bump, root);
  const message = buildReleaseCommitMessage(version);
  runCommand("git", ["add", "--", ...RELEASE_VERSION_PATHS], root, "git add version files");
  runCommand("git", ["commit", "-m", message], root, "git commit release version");

  const notesFile = emptyNotesPath(root);
  const publishScript = join(root, ".github", "scripts", "publish-windows-release.ps1");
  const publishArgs = [
    "-NoProfile",
    "-File",
    publishScript,
    "-NotesFile",
    notesFile,
  ];
  if (skipUpload) {
    publishArgs.push("-SkipUpload");
  }

  const publish = spawnSync("pwsh", publishArgs, {
    cwd: root,
    stdio: "inherit",
    windowsHide: true,
  });
  if (publish.status !== 0) {
    throw new Error(`publish-windows-release.ps1 failed (exit ${publish.status})`);
  }
  return version;
}

function printHelp() {
  console.log(
    [
      "Usage: pnpm release:lazy [patch|minor|major] [--skip-upload]",
      "",
      "One-shot release by kjjkjjzyayufqza: bump version (four files only), commit that bump,",
      "then build, sign, and upload via publish-windows-release.ps1.",
      "Release notes are empty. Requires a clean tracked worktree before bump.",
      "Signing keys stay in publish-windows-release.ps1 (.local/ or env); this script",
      "never reads or prints secrets.",
    ].join("\n"),
  );
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const parsed = parseReleaseLazyArgs(process.argv);
    if (parsed.help) {
      printHelp();
    } else {
      const version = runReleaseOneShot(parsed);
      console.log(`release:lazy finished for v${version}.`);
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
