import assert from "node:assert/strict";
import test from "node:test";
import {
  RELEASE_VERSION_PATHS,
  buildReleaseCommitMessage,
  parseReleaseLazyArgs,
} from "./release-one-shot.mjs";

test("version paths match stamp-release-version targets", () => {
  assert.deepEqual(RELEASE_VERSION_PATHS, [
    "package.json",
    "src-tauri/tauri.conf.json",
    "src-tauri/Cargo.toml",
    "src-tauri/Cargo.lock",
  ]);
});

test("commit message is fixed English without user input", () => {
  assert.equal(buildReleaseCommitMessage("0.1.18"), "chore: release v0.1.18");
});

test("parseReleaseLazyArgs defaults and flags", () => {
  assert.deepEqual(parseReleaseLazyArgs(["node", "release-one-shot.mjs"]), {
    help: false,
    bump: "patch",
    skipUpload: false,
  });
  assert.deepEqual(parseReleaseLazyArgs(["node", "release-one-shot.mjs", "minor"]), {
    help: false,
    bump: "minor",
    skipUpload: false,
  });
  assert.deepEqual(parseReleaseLazyArgs(["node", "release-one-shot.mjs", "--skip-upload"]), {
    help: false,
    bump: "patch",
    skipUpload: true,
  });
  assert.deepEqual(parseReleaseLazyArgs(["node", "release-one-shot.mjs", "-h"]), {
    help: true,
    bump: "patch",
    skipUpload: false,
  });
});

test("parseReleaseLazyArgs rejects unknown tokens", () => {
  assert.throws(() => parseReleaseLazyArgs(["node", "x", "0.1.6"]), /patch, minor, or major/);
  assert.throws(() => parseReleaseLazyArgs(["node", "x", "--nope"]), /Unknown option/);
});
