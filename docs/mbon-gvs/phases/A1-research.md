# A1 research — extract the three archives from the session

Status: exit checked. Decision below is closed. Do not reopen it in implementation.

Date: 2026-10-18.

Surface: `/UnitModelEdit` → `GvsCharacterPicker` / `GvsUnitModelEditor`. This package does not add a parser and does not change Rust.

## Questions

### 1. Character-id table: hash and `gvs_extract` arguments

`content::CHARACTER_ID_TABLE` is `0x036B9E67` (`src-tauri/crates/gvs/src/content.rs`, `units`). The name table maps that hash to `800etcetera/characteridtable` (`src-tauri/crates/gvs/src/names.rs` test `table_names_global_tables_and_unit_packs`; `data/gvs_names.tsv`). `schema::SCHEMAS` uses the same archive for `character_id_table`.

`content::units` returns an error when that package is not in the workspace:

```text
extract the Character ID table (800etcetera/characteridtable) to resolve units
```

The workspace already extracts it without a custom folder. `UnitsError` in `src/games/gvs/editors/unitArchive.tsx` calls `gvsApi.locate(workspace, sourceRoot, [0x036b9e67])`. `useExtractArchive` in `src/games/gvs/editors/ArchiveGate.tsx` then calls `gvsApi.extract(archive.source, workspace, false)` and omits `name`.

`gvsApi.extract` (`src/games/gvs/api.ts`) invokes `gvs_extract`. `gvs_extract` (`src-tauri/src/gvs/commands.rs`) calls `package::extract_into_workspace`. A missing or blank `name` becomes `relative = None`.

The session must use that same call. Pass `name` as null by omitting it. Do not pass a custom relative folder.

### 2. Unit `1001001`: `source` versus `packages`

`ArchiveLocation` (`content.rs`) has `packages` (extracted workspace directories for the hash) and `source` (the game file from `locate_archive` when `source_root` is set). `source` is not derived from `packages`. Extracting a package does not clear `source`. A set `source_root` with no `archives/XX/HASH.bin` leaves `source` null.

`gvsApi.units` sends `sourceRoot: sourceRoot || null`. The picker currently calls `gvsApi.units(workspace, "")`, so `source_root` is null and every `source` is null even when the game files exist. The picker must gain a game-folder field and pass it as `sourceRoot`. An empty game folder stays legal for a row whose `packages` are already filled.

Name-table folders for this unit (`gvs_names.tsv`):

| Role | Hash | Folder when `relative = None` |
| --- | --- | --- |
| Character id table | `0x036B9E67` | `800etcetera/characteridtable` |
| Chara | `0x7C45E54C` | `002chara/001gundam_001gundam_001` |
| Effect | `0x871E708B` | `006effect/001gundam_001gundam_001` |
| Sound | `0xBC0158D5` | `090sound/001gundam_001gundam_001` |

Inspected extracted chara package: `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001` (source sha256 `b3b761cf8b3e4ceedb7d6466e98b302eef056ecb5db26a2c16d4c514a48f1a8c`). This question is about locator fields, not member byte counts.

| Extracted archives | `packages` | `source` when the game folder is set |
| --- | --- | --- |
| Zero, and the character-id table is also missing | `units()` errors. No row. | Locate can still return the table file. |
| Zero unit archives, table present | All three `packages` are `[]`. | Each `source` is that hash's game file, or null if the file is absent. |
| One | That role's `packages` has its directory. The other two stay `[]`. | Unchanged. Still null when the picker passes `""`. |
| Three | Chara, effect, and sound each have their own directory. | Unchanged, and still independent of `packages`. |

### 3. Passing a folder name would duplicate the name table

`extract_into_workspace` (`package.rs`) uses `names::book().default_relative_dir` when `relative` is `None` (`NameBook::default_relative_dir` in `ps4_common`). `gvs_extract` sets `explicit` from a non-empty `name`, and `choose_package_dir` then treats that string as the workspace folder.

A session call that passed `002chara/001gundam_001gundam_001`, `006effect/...`, `090sound/...`, or `800etcetera/characteridtable` would be a second copy of the name table. Do not invent a second extractor or a second folder name. Omit `name`.

### 4. `overwrite: true` replaces. It does not back up.

`extract_package` (`package.rs`): if `gvs_package.json` exists and `overwrite` is false, it returns `"{dir} already holds a package; enable overwrite to replace it"`. If `overwrite` is true and the directory exists, it `remove_dir_all`s that directory and extracts again. There is no backup copy.

First extract uses `overwrite: false`. A separate re-extract control may pass `true`. That control must not run on the first extract. Do not claim a backup exists.

### 5. Effect extract fails after chara extract succeeds

`extract_into_workspace` writes only its own package directory. It does not roll back a previous call. After chara succeeds and effect fails:

- The chara directory remains, including `gvs_package.json` when the chara call finished.
- The effect directory is absent, unless a failed call had already created it. This package must not delete the chara directory to compensate.
- The failure string is the `Err` from `extract_into_workspace` / `extract_package`, returned by `gvs_extract` as `String`.

Show that string. Do not open the session. Do not call `gvsSessionFromUnit` on the pre-extract row. Do not delete the successful extract.

A missing `source` is not an extract error. Check it before any `gvs_extract`. Show an error and do not open. Do not start the other extracts once a missing source is known.

## Exit

- Decision: build.
- Reuse: `gvsApi.locate` → `gvs_locate`; `gvsApi.units` → `gvs_units`; `gvsApi.extract` → `gvs_extract` → `package::extract_into_workspace`. No new parser. No Rust change. `gvs_extract` already takes `overwrite` and optional `name`.
- Character-id recovery, only when `units()` fails with the string in question 1: `gvsApi.locate(workspace, sourceRoot, [0x036b9e67])`. If `source` is null, show the `units()` error and stop. If `source` is set: `gvsApi.extract(source, workspace, false)` with `name` omitted, then `gvsApi.units(workspace, sourceRoot)` once.
- Three first-extract argument sets for unit `1001001`, used only for roles whose `packages` are empty. If any of the three is empty, extract every empty one (chara, then effect, then sound) so the row is complete. Do not skip effect or sound. Do not pass `overwrite: true` here.

```text
gvsApi.extract(chara.source,  workspace, false)  // 0x7C45E54C, name omitted
gvsApi.extract(effect.source, workspace, false)  // 0x871E708B, name omitted
gvsApi.extract(sound.source,  workspace, false)  // 0xBC0158D5, name omitted
```

`chara.source` / `effect.source` / `sound.source` are the `ArchiveLocation.source` values for those hashes (game files under the typed game folder, typically `archives/7C/7C45E54C.bin`, `archives/87/871E708B.bin`, and `archives/BC/BC0158D5.bin` when `locate_archive` finds them). `workspace` is the typed workspace, not a package directory.

- Re-extract control, separate from the calls above: the same three sources with `overwrite: true` and `name` omitted. That replaces each package directory. It does not back up.
- On success of a first extract: `gvsApi.units` again, find the same `unitId`, then `gvsSessionFromUnit`. `gvsSessionFromUnit` still throws when `chara.packages[0]` is missing. `workspacePackage` stays `chara.packages[0]`. Effect and sound rows stay `data-saved="false"`. Model, param, motion, and other saves still call `gvsWritePackage` and must not call `gvs_extract` or `gvs_repack`.
- Files to change: `src/games/gvs/modelEditor/GvsUnitModelEditor.tsx`, `src/games/gvs/modelEditor/session.ts` only to carry `source` and the typed workspace for the re-extract control, `src/page/UnitModelEdit/gvsMode.test.tsx`, `modelEditor` strings in `src/games/gvs/i18n/en-US.json` and `zh-CN.json`, plus this note and `A1-implementation.md`.
- Files that stay untouched: `src-tauri/crates/gvs/src/bin/gvs_tool.rs`, `src-tauri/crates/gvs/src/model_bundle.rs`, every other Rust file, and A2 / A3 / A4 / B10.
- Invariants: no second extractor; no custom relative folder; no backup claim; no silent fallback; empty game folder still opens an already extracted row and must not call `gvs_extract`; a failed later extract does not delete an earlier success and does not open the session; EXVS2 Structure / Textures / Icons stay on the EXVS2 path.
- First failing test: `npx vitest run src/page/UnitModelEdit/gvsMode.test.tsx --config vitest.all.config.ts` from `E:\TAURI_PROJECT`. Cases: empty `packages` and three sources produce three `gvs_extract` calls (`overwrite: false`, `name: null`) then a chara workspace session; the first `gvs_units` rejection with the character-id error, a locate hit for `0x036b9e67`, one `gvs_extract`, then `gvs_units` success. The existing filled-packages test must not call `gvs_extract`.
