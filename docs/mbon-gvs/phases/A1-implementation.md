# A1 implementation — extract the three archives from the session

Status: implementation exit. Audit is a later package and was not run.

Date: 2026-10-18.

## Exit

- Tests added:
  - `extracts the character id table when units reports it missing`
  - `extracts chara, effect, and sound when packages are empty, then opens the chara workspace`
  - The existing filled-packages test now also asserts `gvs_units` with `sourceRoot: null` and that the open path does not call `gvs_extract` or `gvs_repack`.
- Command: `npx vitest run src/page/UnitModelEdit/gvsMode.test.tsx --config vitest.all.config.ts` from `E:\TAURI_PROJECT`.
- Pass count: 4 passed, 0 failed. `cargo test -p exvs_gvs` was not run. This package does not change Rust, and the task forbids `cargo test -p app` and rebuilding `target/debug/app.exe`.
- Behavior:
  - The picker has a game folder and a workspace. Load calls `gvsApi.units(workspace, sourceRoot)`. An empty game folder still loads an already extracted row and does not extract.
  - When `units()` fails with the character-id table error, the picker calls `gvsApi.locate(workspace, sourceRoot, [0x036b9e67])`. A source is extracted with `overwrite: false` and `name` omitted, then `units()` runs once more. A null source shows the `units()` error and stops.
  - Choosing a unit whose chara, effect, or sound `packages` are empty extracts every empty archive in that order, `overwrite: false`, `name` omitted. A null source shows an error and does not extract or open.
  - After a successful extract, `units()` reloads, the same `unitId` is opened, and `workspacePackage` is `chara.packages[0]`. Effect and sound stay `data-saved="false"`. Model, param, motion, and other saves still call `gvsWritePackage` only.
  - An extract error is shown and the session stays closed. The picker reloads `units()` so a package that already landed is not extracted again. The successful directory is not deleted.
  - Re-extract is a separate session button. It calls `gvsApi.extract` with `overwrite: true` and `name` omitted for the three archive sources. It does not run on the first extract and does not call `gvs_repack`.
- Files changed:
  - `docs/mbon-gvs/phases/A1-research.md`
  - `docs/mbon-gvs/phases/A1-implementation.md`
  - `src/games/gvs/modelEditor/GvsUnitModelEditor.tsx`
  - `src/games/gvs/modelEditor/session.ts`
  - `src/page/UnitModelEdit/gvsMode.test.tsx`
  - `src/games/gvs/i18n/en-US.json`
  - `src/games/gvs/i18n/zh-CN.json`
- Untouched, as required: `src-tauri/crates/gvs/src/bin/gvs_tool.rs`, `src-tauri/crates/gvs/src/model_bundle.rs`, and every other Rust file. A2, A3, A4, and B10 were not implemented.
- Deviations: none that change the research exit. One detail the note did not spell out: after an extract error, `units()` is called again and the session is still not opened. If that reload also fails, the alert shows the extract error and the reload error. A failed re-extract does not refresh the open model bundle and does not delete a directory that `overwrite: true` already replaced. `session.ts` stores `source` and `workspaceRoot` so that button can call `gvs_extract` without a second extractor. `gvsSessionFromUnit` still throws when `chara.packages[0]` is missing.
