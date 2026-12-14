// Pick the version for an automatic main-branch release.
// The version files on main stay as committed; CI stamps the result into the
// build workspace only. A version newer than every published tag is used as-is
// (so `pnpm version:bump minor` still starts a new line); otherwise CI takes
// the next patch after the highest published tag.
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { checkReleaseVersion } from "./stamp-release-version.mjs";

const semverTag = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

function parse(value) {
  const match = semverTag.exec(value);
  return match ? match.slice(1, 4).map(Number) : null;
}

function compare(a, b) {
  for (let i = 0; i < 3; i += 1) if (a[i] !== b[i]) return a[i] - b[i];
  return 0;
}

export function nextCiReleaseVersion(fileVersion, tags) {
  const base = parse(fileVersion);
  if (!base) throw new Error(`Expected a version such as 0.1.18, got ${fileVersion}`);
  const published = tags.map(parse).filter(Boolean);
  const highest = published.reduce((max, v) => (compare(v, max) > 0 ? v : max), [-1, 0, 0]);
  if (compare(base, highest) > 0) return base.join(".");
  return [highest[0], highest[1], highest[2] + 1].join(".");
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    // Tags arrive one per line on stdin (gh api ... --jq '.[].tag_name').
    const chunks = [];
    for await (const chunk of process.stdin) chunks.push(chunk);
    const tags = Buffer.concat(chunks).toString("utf8").split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
    console.log(nextCiReleaseVersion(checkReleaseVersion(), tags));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
