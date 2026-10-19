# A2 research — repack the chara package from the session

Status: exit checked. Decision below is closed. Do not reopen it in implementation.

Date: 2026-10-18.

Surface: `/UnitModelEdit` → `GvsUnitModelEditor`. No new parser. No Rust change. `gvsApi.repack`, `gvsApi.repackTargets`, `gvsApi.verify`, and `gvsApi.markClean` already wrap the commands.

## Questions

### 1. Mod-folder archive versus a file beside the package

`package::repack_targets` (`src-tauri/crates/gvs/src/package.rs`) loads the manifest and calls `kit::repack_targets(package_dir, source_name, "bin", true, mod_root)`.

- With a mod root, GVS `mod_path` is `<modRoot>/XX/HASH.bin` (no `archives` directory). The crate test `named_extraction_tracks_changes_until_the_next_repack` expects `mod/DF/DFD38C70.bin`. For unit `1001001` that is `<modRoot>/7C/7C45E54C.bin`. MBON still writes `<modRoot>/archives/XX/HASH.bin`.
- `RepackTargets.beside` (`src/games/ps4-common/types.ts`) is `<parent>/<HASH>.bin` next to the package folder, not under `archives/XX/`.

`GvsSinglePage.test.tsx` does not pass the mod root into `gvs_repack`. It calls `gvs_repack_targets` with `{ package, modRoot }`, then `gvs_repack` with `{ package, output: modPath, modRoot: null }`. The session uses that pair and the chara package only. A null `modPath` is an error. The session does not switch to `beside`.

### 2. Does `replace_model_member` leave the package dirty?

`replace_model_member` (`model_bundle.rs`) checks the model group and `fs::write`s that member. It does not rewrite `gvs_package.json`.

`package_status` (`ps4_common::packages`) copies `PackageChanges`. `diff_baseline` (`ps4_common::workspace`) marks a tracked file changed when `FileStamp.size` or `FileStamp.modified_ns` differs. The manifest digest is `Baseline.manifest_sha256` and sets `manifest_changed` only. Member bytes are not hashed.

After a normal extract, `extract_package` has already called `refresh_baseline(..., "extract")`, so a baseline exists. The next `package_status` has `dirty: true` and `manifestChanged: false` when the write changes the size or the mtime. The same length still counts: `fs::write` updates the mtime. The TypeScript field is `PackageStatus.dirty` (`src/games/ps4-common/types.ts`). There is no other dirty flag.

No baseline (`PackageChanges::default`) reports not dirty. That is an old folder, not the extract path this session uses.

### 3. Does repack refresh the baseline the way extract does?

Yes. `extract_package` calls `kit::refresh_baseline(&GvsFormat, package_dir, "extract")`. `repack_package` writes the archive, then calls `kit::refresh_baseline(&GvsFormat, package_dir, "repack")`. Same function, reason string `repack`. `mark_clean` uses reason `"clean"`. The crate test asserts `package_changes` is not dirty after `repack_package`.

### 4. Can `gvs_repack` target the effect package?

Yes. `gvs_repack` (`src-tauri/src/gvs/commands.rs`) takes whatever directory the caller passes. It does not read chara, effect, or sound. The guard is the session UI: repack, verify, and mark clean receive `gvsWritePackage(session)`, which throws unless the directory is `chara.packages[0]`. Model, param, motion, and other buttons call `gvs_model_bundle_*` only. They do not call `gvs_repack`.

## Exit

- Decision: build.
- Reuse: `gvsApi.packageStatus` (`dirty`), `gvsApi.repackTargets`, `gvsApi.repack`, `gvsApi.verify`, `gvsApi.markClean`. No new command. No Rust edit.
- Call, after a non-empty mod folder: `repackTargets(charaPackage, modRoot)` then `repack(charaPackage, targets.modPath, undefined)`. `undefined` is what the wrapper sends as `modRoot: null`. Targets failure or a null `modPath` is shown and `repack` is not called. Effect and sound directories are not passed.
- Repack stays disabled while `PackageStatus.dirty` is false, including while status is still absent.
- Files to change: `src/games/gvs/modelEditor/**`, `src/page/UnitModelEdit/gvsMode.test.tsx`, `modelEditor` in `src/games/gvs/i18n/en-US.json` and `zh-CN.json`, this note, `A2-implementation.md`.
- Files that stay untouched: `api.ts`, `commands.rs`, `package.rs`, `gvs_tool.rs`, `schema.rs`, `gvsEditorTabs.tsx`, `GvsPackagePanel.tsx`, and the other agents' files.
- Invariants: member saves do not call `gvs_repack`. Effect and sound rows stay `data-saved="false"`. `gvsWritePackage` still returns only the chara package. Re-extract stays on `gvs-reextract`. EXVS2 Structure, Textures, and Icons stay on the EXVS2 path.
- First failing test: `npx vitest run src/page/UnitModelEdit/gvsMode.test.tsx --config vitest.all.config.ts` from `E:\TAURI_PROJECT`. After a mocked model replace, Repack invokes `gvs_repack` with `package === CHARA`, the mod-folder output, and `modRoot: null`. Effect and sound paths are absent. No `gvs_model_bundle_*` call uses effect or sound. The filled-package test still sees no `gvs_repack`.
