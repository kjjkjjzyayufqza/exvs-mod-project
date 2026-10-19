# A3 research — structural UI in the session

Status: exit checked. Decision below is closed. Do not reopen it in implementation.

Date: 2026-10-18.

Surface: the GVS session tree. No new parser. No Rust change. `gvsApi.packageView`, `addFile`, `addFolder`, `removeNode`, `replaceFile`, `texturePreview`, `modelMesh`, and `ssbhSummary` already exist.

## Questions

### 1. What does `partition` return for `7C45E54C`, and where is landlong?

`model_bundle::partition` groups by extension and, for `.bin`, field magic `A9 B8 AB CD`. The current session uses `members.find` and therefore the first member of each group.

Counts read from `E:\TAURI_PROJECT\tmp\gvs-ws\ws\002chara\001gundam_001gundam_001\gvs_package.json` (560 files) and the field-magic check on the `.bin` members:

| Group | Count | How |
| --- | --- | --- |
| Model | 104 | `numshb` 15, `numdlb` 15, `numatb` 30, `nusktb` 15, `nutexb` 29 |
| Param | 10 | 13 `.bin` files, 10 of them start with the field-table magic |
| Motion | 406 | `nuanmb` |

`001hito_001gundam_001gundam_001_landlong_stk_gnd_fr.nuanmb` is file index **104** (`02/00/...`). It is not group index 0. The shield clip is 105. `..._landlong_sht_gnd_fr.nuanmb` is 474. The header frame on the stk clip is the known 39 (`gvs_character_bundle_test.rs`). This package does not rewrite that file.

### 2. Which tree writes must disappear on effect and sound?

`GvsPackagePanel` writes through `gvs_add_file`, `gvs_add_folder`, `gvs_remove_node`, and `gvs_replace_file`. All four stay hidden on the effect root and the sound root. Repack stays off those roots as well. A3 does not add a read-only subset of them.

### 3. Does mounting `GvsPackagePanel` touch the workspace store?

Yes. `GvsPackagePanel`, `GvsInspector`, and `GvsModelPanel` all call `useGvsStore` (`packageDir`, `selection`, `packageRevision`). That store is the EXVS2-shaped GVS workspace page, not this session. Writing `packageDir` from the session would retarget a workspace page kept in the same window. The EXVS2 unit page does not read the store, but the store is process-global. Do not mount those panels and do not call `useGvsStore`. Selection stays in component state. `flattenTree`, `defaultExpanded`, and `targetFolder` in `src/games/gvs/tree.ts` are pure and are safe to call.

### 4. Which kind string does each extension get?

`gvs_package_view` classifies with `kinds::classify` (`src-tauri/crates/gvs/src/kinds.rs`). The strings are the serde names on `GvsKind`:

| Extension | Kind | Preview command |
| --- | --- | --- |
| `nutexb` | `nutexb` | `gvs_texture_preview` |
| `numshb` | `mesh` (`HSEM`) | `gvs_model_mesh` |
| `numdlb` | `model` | `gvs_ssbh_summary` |
| `numatb` | `material` | `gvs_ssbh_summary` |
| `nusktb` | `skeleton` | `gvs_ssbh_summary` |
| `nuanmb` | `animation` | `gvs_ssbh_summary` |
| field-table `.bin` | `binary` | none |
| `nuhlpb` | `helper` | none |

`SSBH_SUMMARY_KINDS` in `src/games/gvs/kinds.ts` is skeleton, mesh, model, material, and animation. Mesh is previewed with `modelMesh` first, not the summary. Param tables are not SSBH, so they get no summary. The session shows an image or a text list. It does not mount `GvsModelPanel`.

### 5. Add and remove, or select and replace only?

Include them, on the chara root only: `addFile`, `addFolder`, `removeNode`, and `replaceFile`. Effect and sound list members and can preview. They render no add, remove, replace, or repack control. This is not optional.

File pick uses `pickPath` (`src/lib/dialogPathMemory.ts`). The existing vitest types a path into a text field and the dialog mock returns an EXVS2 wing folder, so the text field stays beside the picker. The click still passes the selected file index.

## Exit

- Decision: build. One session tree, three roots, writes only on the chara root. Selection is component state.
- Reuse: `packageView`, `flattenTree` / `defaultExpanded` / `targetFolder`, `addFile`, `addFolder`, `removeNode`, `replaceFile`, `texturePreview`, `modelMesh`, `ssbhSummary`, `meshExportObj`, `pickPath`. No `useGvsStore`.
- Replace-model, save-param, write-motion, and replace-other use the selected chara index. The first member of each of those three groups is the selection until the user picks another, so the existing buttons still fire without a click. That initial pass is not a click-time `members.find`. Other stays unset until a click, matching the current `0.bscex` test.
- Files to change: `src/games/gvs/modelEditor/**`, `gvsMode.test.tsx`, `modelEditor` i18n, this note, `A3-implementation.md`.
- Files that stay untouched: `GvsPackagePanel.tsx`, `GvsInspector.tsx`, `GvsModelPanel.tsx`, `store.ts`, Rust, `api.ts`.
- Invariants: effect and sound are not arguments of `gvs_replace_file`, `gvs_add_file`, `gvs_add_folder`, `gvs_remove_node`, or `gvs_repack`. Model bundle writes stay on the chara package. The session does not render a tab named Structure, Textures, or Icons. Landlong index 104 is selectable by index and is not rewritten here.
- First failing test: the same vitest file. The fixture gains a second motion. Choosing it and writing a frame calls `gvs_model_bundle_write_motion` with that index. Clicking an effect member shows no replace button inside the effect root. Motion input still seeds 39. `0.bscex` replace and the EXVS2 tabs still pass.
