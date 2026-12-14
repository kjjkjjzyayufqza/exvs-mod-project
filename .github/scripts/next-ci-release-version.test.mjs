import assert from "node:assert/strict";
import test from "node:test";
import { nextCiReleaseVersion } from "./next-ci-release-version.mjs";

test("takes the next patch after the highest published tag", () => {
  assert.equal(nextCiReleaseVersion("0.1.18", ["v0.1.18", "v0.1.17", "v0.1.9"]), "0.1.19");
  assert.equal(nextCiReleaseVersion("0.1.18", ["v0.1.18", "v0.1.21"]), "0.1.22");
});

test("uses the file version when it is newer than every tag", () => {
  assert.equal(nextCiReleaseVersion("0.2.0", ["v0.1.25"]), "0.2.0");
  assert.equal(nextCiReleaseVersion("0.1.18", []), "0.1.18");
});

test("ignores tags that are not plain versions", () => {
  assert.equal(nextCiReleaseVersion("0.1.18", ["v0.1.18", "nightly", "v0.1.99-beta"]), "0.1.19");
});

test("rejects a malformed file version", () => {
  assert.throws(() => nextCiReleaseVersion("0.1", []));
});
