# Windows releases

Agent guidance: [AGENTS.md](../AGENTS.md). Releases target OB and earlier.

## Update version files

```powershell
pnpm version:bump          # Next patch from tauri.conf.json
pnpm version:bump minor    # Next minor, patch becomes zero
pnpm version:bump major    # Next major, minor and patch become zero
pnpm version:bump 0.1.6    # Set an exact version
pnpm version:bump --check  # Check consistency without writing
```

The command runs `.github/scripts/stamp-release-version.mjs`. It updates only
`package.json`, `src-tauri/tauri.conf.json`, `[package].version` in
`src-tauri/Cargo.toml`, and the local `app` entry in `src-tauri/Cargo.lock`.
It does not build, create commits/tags, access GitHub, or change dependency
versions. Setting the same version again succeeds without rewriting files.
All inputs are checked before the first write.

## One-shot lazy release (kjjkjjzyayufqza)

When release code is already committed and the tracked worktree is clean:

```powershell
pnpm release:lazy              # patch bump, empty release notes, build, upload
pnpm release:lazy minor        # minor bump
pnpm release:lazy --skip-upload  # bump, commit, build and sign only
```

`release:lazy` updates only the four version files, commits that bump alone (never
`git add -A`), writes empty notes under `tmp/release-one-shot/`, then runs the
same publisher as `release:publish`. It does not read signing keys or print
secrets; keys stay in `publish-windows-release.ps1` (`.local/` or env).

## Build and publish

Review and commit the version change and the code intended for release, then:

```powershell
pnpm release:publish
# Short custom release notes (preferred — ask kjjkjjzyayufqza what changed first):
pnpm release:publish -NotesFile tmp/release-notes.md
# Build and sign locally without uploading:
pnpm release:publish -SkipUpload
```

Agents: do not auto-write long release bodies from `git log`. Ask kjjkjjzyayufqza
what changed; default to a one-line `chore:` note unless they want more.
Rule: `.cursor/rules/release-notes-english.mdc`.

`pnpm release:windows` remains an alias. The publisher uses the synchronized
version already present in the files; it never bumps or reverts them. Tracked
changes must be committed. A clean worktree can be used when other work is
pending in the main checkout.

Release notes are English only: the GitHub Release body, updater `latest.json`
notes, and any `-NotesFile`. Chat with the user may stay Chinese; translate
before publishing. The publisher rejects CJK. Rule:
`.cursor/rules/release-notes-english.mdc`.

Requirements: Windows, pnpm, the Rust/Tauri build tools, authenticated `gh`
with release write access, and the existing updater signing key in
`TAURI_SIGNING_PRIVATE_KEY` or gitignored `.local/tauri-updater.key`.
An optional password comes from `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` or
`.local/tauri-updater.key.password`. An absent password means an empty one.
The public application does not require an embedded GitHub access token.

The command builds the Release profile, checks the EXE version, creates and
signs the portable ZIP, pushes a tag for the exact build commit, and uploads
the ZIP, signature, and `latest.json` to a draft release. It marks the release
published/latest only after all three assets are uploaded. Failures leave a
draft for inspection and never publish an incomplete updater manifest.
Artifacts and notes are under `tmp/release-local/<version>/`.

## Automatic release on every push to main

`.github/workflows/release.yml` runs on every push to `main` (direct pushes and
merged pull requests) and can also be started by hand. It does the same steps as
the local publisher on `windows-latest`: build, check the EXE version, pack and
sign the portable ZIP, tag the pushed commit, upload ZIP + `.sig` +
`latest.json` to a draft, then publish it as latest.

- **Version:** the next patch after the highest published tag, or the version in
  the files when that is newer (`.github/scripts/next-ci-release-version.mjs`).
  CI stamps the version in its own workspace only; the files on `main` keep
  their committed value. Use `pnpm version:bump minor` (or a higher exact
  version) to start a new line. A local `pnpm release:lazy` patch bump can
  collide with a version CI already published.
- **Notes:** the full message of the pushed commit. The English-only gate runs
  before the build, so a commit message with CJK text stops that release.
- **Secrets:** `CARGO_GIT_TOKEN` (read access to the private Cargo git
  dependencies), `TAURI_SIGNING_PRIVATE_KEY`, and optional
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The workflow's own `GITHUB_TOKEN`
  creates the tag and the release.
- Installed copies auto-update to each new release.
