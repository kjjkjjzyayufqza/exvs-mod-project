# A4 research — use the workspace editors on the selected member

Status: exit checked. Decision below is closed. Do not reopen it in implementation.

Date: 2026-10-18.

Surface: the selected chara member in the GVS session. No second param parser, MSC parser, or effect parser. No Rust change.

## Questions

`Ps4EditorContext` is required by every tab below, and each one also calls `useGvsStore` or `useUnitArchive` (which calls the store). A3 forbids mounting that store inside the session. None of these components can be mounted. The session calls the commands they already call.

| Editor | Workspace entry | Needs `Ps4EditorContext`? | Needs extracted package? | Session can mount it with a path? |
| --- | --- | --- | --- | --- |
| Typed param | `GvsParamTab` in `gvsEditorTabs.tsx` (`param-editor`) | Yes. `onUnsavedChanges`. Also `useGvsStore` and `useUnitArchive("chara")`. | Yes. `gvsApi.paramTables(packageDir)`, then `parse_typed_param_file` / `build_typed_param_file` on `table.path`. | No. Call those three on the selected table. Do not mount `GvsParamTab` or copy `TypedParamDataPanel`'s parser. |
| Motion list / replace / export | `GvsMembersTab` kind `chara`, kinds `animation` | Yes. Also `useGvsStore`. Replace and export live in `GvsMemberDetail` `MemberActions` (`replaceFile`, `pickPath`, `copyFile`). | Yes. `packageView` of the chara package. | No. `replaceFile` and a save dialog on the selected `nuanmb`. End frame stays `gvsApi.modelBundleWriteMotion`. |
| MSC | `GvsMscTab` | Yes. Also `useGvsStore` and `useUnitArchive`. It mounts `MscWorkspaceView` and its repack calls `gvsApi.repack` with the workspace mod root. | Yes. `0.bscex`, `1.cscex`, `2.dscex` at the chara root. | No. `gvsApi.inspectMsc` shows `entryCount`. Replace uses `replaceFile`. Do not mount `MscWorkspaceView` and do not repack from this control. |
| Effect members | `GvsMembersTab` kind `effect` | Yes. Also `useGvsStore`. | Yes, when `effect.packages[0]` exists. | No. A button calls `gvsApi.locate` and `gvsApi.packageView` for the effect hash. No write and no repack. |
| Sound banks | `GvsMembersTab` kind `sound` plus `SYSTEM_SOUND_BANKS` in `gvsEditorTabs.tsx` | Yes. Also `useGvsStore`. | The unit sound package, plus the ten system-bank hashes when they are extracted. | No. Locate those hashes and `packageView` a package that is already extracted. No write and no repack. |
| Card icons | `GvsImageListTab` with `CARD_IMAGE_COLUMNS` | Yes. Also `useGvsStore`. | The six image archives named by those field hashes, when extracted. | No. Locate `0xE4E3753B`, `0xC8CDB696`, `0x11A659D4`, `0x1CFE4C4F`, `0x5EDC5633`, `0xB903F9EC`. `packageView` only if a package exists. No write and no repack. |
| Cost / HP | `GvsCostTab` | Yes. Also `useGvsStore`, `useGvsUnits`, and `GvsTableTab` for the battle tables. | Yes. `paramTables` kind `characterparam` on each extracted unit. | No. Show `unitCostValue` `0x7D1A0ACF` and `baseMaxDurability` `0xB7D5327E` as labels. Edit them only when the selected chara table is `characterparam`, through `gvsApi.tableRead` / `gvsApi.tableWrite` (the same pair `GvsCostTab` uses). One file. No Over Boost batch. |

`GvsCostTab` passes the workspace game folder as `sourceRoot`. The session stores the picker game folder on `GvsUnitModelSession.sourceRoot` (empty when the picker left it blank) and passes that string through. It does not substitute the workspace directory.

Hashes copied from `gvsEditorTabs.tsx` and `GvsCostTab.tsx`, not re-derived.

## Exit

- Decision: build. Do not mount `GvsParamTab`, `GvsMembersTab`, `GvsMscTab`, `GvsCostTab`, or `GvsImageListTab`.
- Reuse: `gvsApi.paramTables`, `invoke("parse_typed_param_file")`, `invoke("build_typed_param_file")`, `gvsApi.modelBundleWriteMotion`, `gvsApi.replaceFile`, `gvsApi.inspectMsc`, `gvsApi.locate`, `gvsApi.packageView`, `gvsApi.tableRead`, `gvsApi.tableWrite`, `parseCell` from `editors/tableModel.ts`. No new parser under `modelEditor/`.
- Saves that hit the chara package still use `gvsWritePackage` or a path inside that package. A2's repack is not invoked by param, motion, MSC, effect, sound, card, or cost actions.
- Files to change: `src/games/gvs/modelEditor/**` (including `sourceRoot` on the session object), `gvsMode.test.tsx`, `modelEditor` i18n, this note, `A4-implementation.md`.
- Files that stay untouched: the workspace tab components, `api.ts`, Rust, `gvsEditorTabs.tsx`.
- Invariants: two param members save the selected index and the selected table path, not member 0 and not `tables[0]` when that is a different file. Effect, sound, banks, and card icons are not repacked. No second MSC or param parser. EXVS2 tabs stay. `gvsSessionFromUnit` still throws when `chara.packages[0]` is missing.
- First failing test: the same vitest file. Two param members. Saving uses the selected index. `build_typed_param_file` uses that table's path.
