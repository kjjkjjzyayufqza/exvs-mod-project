# Plan: Unimplemented GVS modding features

Status: inventory and phase plan. No package below is authorized until a task names its id (`A1`, `B4`, ...).

Date: 2026-10-18. This revision replaces the checklist-only inventory with a research, implementation, and audit phase on every package.

Scope: Gundam Versus (GVS, CUSA08379) in `E:\TAURI_PROJECT`.

| Surface | Entry | What it does today |
| --- | --- | --- |
| GVS workspace | Workspace page, `/GvsSingleFhm2d`, `gvs_tool` | Extract, repack, package tree, editor tabs |
| Unit Model Editor GVS session | `/UnitModelEdit` → `GvsUnitModelEditor` | Edits one already-extracted `002chara` folder |

A feature is unimplemented on the surface named in its package. Section A is missing from the session and already exists in the workspace. Section B is missing from both.

## Rules that bind every phase

- ADR `docs/adr/0010-mbon-gvs-isolated-workspaces.md`: Over Boost modules do not import GVS, and GVS does not import Over Boost, except at the composition root. Parsers and writes stay in `exvs_gvs`. Do not merge crates or formats.
- Do not invent game dumps. `tmp/mbon_gvs/gvs/samples` is absent. The inspected package is `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001` (source `7C45E54C`, unit `1001001`, effect `871E708B`, sound `BC0158D5`, source sha256 `b3b761cf8b3e4ceedb7d6466e98b302eef056ecb5db26a2c16d4c514a48f1a8c`).
- `cargo test` from `src-tauri` is `cargo test -p exvs_gvs` (debug). Do not rebuild `target/debug/app.exe` while the Tauri app is running. Do not start `npm dev` or `pnpm dev`.
- New `.rs`, `.ts`, and `.tsx` files under `crates/gvs` and `src/games/gvs` carry the provenance tokens `kjjkjjzyayufqza`, `EXVS Mod Project`, `https://github.com/kjjkjjzyayufqza/exvs-mod-project`, and `VS2`.
- Identifiers, comments, and this plan stay in English. Illegal or missing input throws. No placeholder body, no silent fallback.
- A research phase writes a note. It does not change product code. An implementation phase starts only after that note's exit is checked. An audit phase starts only after the implementation exit is checked. A failed audit returns to implementation. It does not mark the package done.
- Phase notes live in `docs/mbon-gvs/phases/<id>-<phase>.md` (`A1-research.md`, `A1-implementation.md`, `A1-audit.md`). Create the file when that phase starts. Do not create empty notes in advance.

## What each phase must contain

### Research

Answer every question listed for that package. Cite the file and the symbol. Record counts from `7C45E54C` when the question is about real bytes. End with an exit block:

- Decision: build, or move the item to section C because the bytes do not have that layout.
- Reuse: existing function or command to call. Name it. A new parser is allowed only when no shipped function reads the format.
- Files to change, and files that must stay untouched.
- Invariants the implementation is not allowed to break (write isolation, byte-identical untouched repack, landlong frame 39).
- The first failing test that will prove the behavior, including the command that runs it.

Research is unfinished while any question is unanswered or any reuse path is "a new parser" without a one-paragraph reason.

### Implementation

Write the test named in the research exit first. Make it fail for the missing behavior, then implement only the files the research note listed. Update the Tauri command and the TypeScript `gvsApi` wrapper in the same change when a command is added. Exit block:

- Tests added, command run, pass count.
- Behavior shipped, one sentence per user-visible action.
- Files changed.
- Deviations from the research note. A deviation the research note did not allow stops the phase.

### Audit

A second pass over the diff. Do not add features. Exit block:

- Research questions still true against the code that landed.
- Commands re-run, with log paths. A skip is not a pass.
- Isolation: a write in one group leaves the other groups and the other two archives unchanged.
- Untouched rebuild of the fixture matches the source bytes named in the research note.
- EXVS2 `/UnitModelEdit` still shows Structure, Textures, and Icons. GVS mode still does not.
- Provenance test still passes for any new GVS source file.
- Failures, each with the phase they return to.

Shared commands, used by every audit unless the package names a narrower one:

```text
cd E:\TAURI_PROJECT\src-tauri
cargo test -p exvs_gvs
cd E:\TAURI_PROJECT
npx vitest run src/page/UnitModelEdit/gvsMode.test.tsx --config vitest.all.config.ts
```

Landlong bar, when the package touches motion bytes: `001hito_001gundam_001gundam_001_landlong_stk_gnd_fr.nuanmb` stays 10846 bytes at end frame 39, and tracks that omit Translate or Scale keep `override_translation` / `override_scale` set.

## Order

| Wave | Packages | Why this order |
| --- | --- | --- |
| 1 | A1 research, then A1 implementation, then A1 audit | The session cannot pack or browse a unit that is not extracted. |
| 2 | A2 | Repack calls the package the session already extracted. |
| 3 | A3 | The tree selects the member later editors write. |
| 4 | A4, B10 | Both wrap commands that already exist once a member can be selected. |
| 5 | B1, B2, B5, B7, B9 | Each needs its own research note. They do not share parsers. |
| 6 | B3, B4, B6, B8 | Research may close these into section C. Implementation waits on that decision. |

Section C is not a work package. Research that discovers a section C layout records that decision and stops.

## Shipped baseline

Do not rebuild these.

Workspace: data init, known content, `gvs_extract` / `extract_into_workspace`, repack to `archives/XX/HASH.bin`, repack-changes, verify, mark clean, `gvs_package.json` baseline. Tree with kind filter, add file, add folder, remove node, replace file. Inspector: nutexb preview, PNG/DDS import and export, numshb viewport, OBJ export, SSBH summary. Tabs: Structure, Effect, Motion (list, replace, export), Camera, Character ID, Cost, Striker, character and related lists, Series, Navi, raw path, intro movies, voice slots, voice port, BGM, mix tables, banks, card icons, stage icons, stage list, triad and briefings, MSC workspace, typed param editor. CLI read and pack commands through `model-bundle` (read-only), `tex-export`, `tex-import`, `mesh-obj`. Name tokens `gvs_chara`, `gvs_effect`, `gvs_sound`, `gvs_motion`, `gvs_character_param`. `gvs_chate` rewrites to `gvs_chara`.

Session: three archives from `800etcetera/characteridtable` (12-byte rows, hash `0x036B9E67`). Writes use `chara.packages[0]` only. `gvsSessionFromUnit` throws when that package is missing. Partition: model (`numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb`), param (field magic `A9 B8 AB CD`), motion (`nuanmb`), other. Text preview of bound meshes. First model member replace, first numeric param cell, first motion end frame. Anim v1.2 end-frame writes patch the header (`unk2`, disk final frame stays 60). Other members replace as whole files; model, param, and motion indexes are refused. Inspected counts: model 15/15/30/15/29, param 10, motion 406, plus `jnttbl`, `nuhlpb`, `hkt`, `nudnbb`, MSC (`.bscex`, `.cscex`, `.dscex`), one `SHLL` (version `0x64`, 18 records, 592 bytes), `RGDL`, and `AF AC AC B4`.

## A1. Extract the three archives from the session

Outcome: from `/UnitModelEdit`, pick a unit, extract `002chara`, `006effect`, and `090sound` from `archives/XX/HASH.bin` into the workspace, then open the session on the chara folder.

### Research

Read:

- `src/games/gvs/modelEditor/session.ts` (`gvsSessionFromUnit`, `gvsWritePackage`)
- `src/games/gvs/modelEditor/GvsUnitModelEditor.tsx` (picker calls `gvsApi.units(workspace, "")`)
- `src-tauri/crates/gvs/src/content.rs` (`units`, `ArchiveLocation.source`, `ArchiveLocation.packages`)
- `src-tauri/crates/gvs/src/package.rs` (`extract_package`, `extract_into_workspace`)
- `src/games/gvs/editors/ArchiveGate.tsx` (`useExtractArchive`, `useOpenArchive`)
- `src/games/gvs/api.ts` (`extract`) and `src/games/gvs/pages/GvsSinglePage.test.tsx`

Answer:

1. `units()` fails when the character-id table is not extracted. Which hash and which `gvs_extract` arguments does the workspace use for `800etcetera/characteridtable`?
2. For unit `1001001`, what is `source` versus `packages` on chara, effect, and sound when zero, one, or three archives are extracted?
3. `extract_into_workspace` with `relative = None` already chooses `002chara/<unit>` from the name table. Which call would duplicate that if the session passed its own folder name?
4. What does `overwrite: true` do to an existing package directory (backup or replace)? Cite `extract_package`.
5. If effect extract fails after chara extract succeeds, which directories exist, and which error string reaches the picker?

Exit: reuse `gvs_extract` / `extract_into_workspace`. Do not add a second extractor. Name the three `gvsApi.extract` argument sets for unit `1001001`.

### Implementation

- Picker accepts a game folder and a workspace folder. Empty chara `packages` shows an extract action and does not call `gvsSessionFromUnit` yet.
- Extract the character-id table first when `units()` reports it missing, then extract the three archives of the chosen row through the existing command.
- On success, reload `units()` and open the session. `workspacePackage` stays `chara.packages[0]`.
- Files: `GvsUnitModelEditor.tsx`, `session.ts` only if the open-after-extract helper belongs there, `src/page/UnitModelEdit/gvsMode.test.tsx`, i18n keys under `modelEditor`. Rust changes only if research found a missing argument on `gvs_extract`.
- Test first: vitest fixture with empty `packages` and a `source` path. Assert three `gvs_extract` calls, then a session whose workspace is the chara package and whose effect and sound rows stay `data-saved="false"`.

### Audit

- Re-run the vitest. Assert the EXVS2 fixture still shows Structure, Textures, and Icons.
- Re-run `cargo test -p exvs_gvs`. Existing extract round-trip tests stay green.
- Manual trace on paper from the test mock: chara, effect, and sound each receive their own source path. A model save invoke still names only the chara package.
- Fail the audit if the session writes a folder layout other than the name-table route, or if extract of effect or sound is skipped silently.

## A2. Repack the chara package from the session

Outcome: after edits, one action writes `archives/XX/HASH.bin` under the mod folder. Saving a member and repacking stay two actions. Effect and sound are not repacked by model, param, or motion saves.

### Research

Read `repack_package`, `repack_targets`, `package_status`, `mark_clean` in `package.rs`; `gvsApi.repack`, `gvsApi.repackTargets`, `gvsApi.verify`, `gvsApi.markClean`; `GvsSinglePage.test.tsx` repack case; workspace repack-changes dialog (search `gvs_repack` under `src/games`).

Answer:

1. What arguments produce `<modRoot>/archives/7C/7C45E54C.bin` versus a file beside the package folder?
2. After `replace_model_member`, does `package_status` report the chara package dirty before any repack call? Which fields (`size`, mtime, manifest digest)?
3. Does repack refresh the baseline the way extract does? Cite the function.
4. Can `gvs_repack` be pointed at the effect package from the session without a new command? The session must not do that from model, param, or motion buttons. Where is that guard, in the UI or in Rust?

Exit: reuse `gvs_repack` and `gvs_repack_targets`. The session passes the chara package directory only.

### Implementation

- Add mod-folder field, Repack, Verify, and Mark clean on the session header. Repack is disabled when `package_status` is clean.
- Member save buttons keep calling `gvs_model_bundle_*` and do not call `gvs_repack`.
- Files: `GvsUnitModelEditor.tsx`, `api.ts` only if a wrapper is missing (the wrappers exist), `gvsMode.test.tsx`, i18n.
- Test first: after a mocked model replace, Repack invokes `gvs_repack` with the chara package and the mod root. Effect and sound paths are absent from that invoke. Verify invokes `gvs_verify` on the chara package only.

### Audit

- Vitest plus `cargo test -p exvs_gvs`.
- Confirm an unmodified `build_package_bytes` / repack test still expects the source sha256 above.
- Fail the audit if any `gvs_model_bundle_*` handler calls `repack_package`, or if the Repack button's package argument can be the effect or sound directory.

## A3. Structural UI in the session

Outcome: the session shows the chara package tree, selects any model, param, motion, or other member, and previews it with the workspace inspector. Effect and sound trees are visible and have no write button.

### Research

Read `GvsPackagePanel.tsx`, `GvsInspector.tsx`, `GvsModelPanel.tsx`, `src/games/gvs/store.ts` (`packageDir`, `selection`), `model_bundle.rs` (`partition`, `other_features`), and `GvsUnitModelEditor.tsx` (`members.find`).

Answer:

1. The session currently edits index 0 of each group. For `7C45E54C`, how many model, param, and motion members does `partition` return, and which index is the landlong clip?
2. `GvsPackagePanel` writes through `gvs_add_file`, `gvs_add_folder`, `gvs_remove_node`, `gvs_replace_file`. Which of those must be hidden when the tree root is effect or sound?
3. Does mounting `GvsPackagePanel` require the workspace Zustand store (`packageDir`)? If yes, what happens to an EXVS2 unit opened in the same page after the GVS session sets that store?
4. Inspector preview for `numshb` uses `gvs_model_mesh` and `gvs_find_textures`. Param tables and `nuanmb` use `gvs_ssbh_summary` or no preview. Which kind string does each extension get?
5. Add and remove already exist on the workspace tree. This package's session tree includes them or it only selects and replaces. Decide one. Record it in the exit. Do not leave both "maybe".

Exit: one tree component, three roots, writes only on the chara root. Selection state is local to the GVS session so the EXVS2 page state stays independent.

### Implementation

- Replace `members.find` with the selected index for replace-model, save-param, write-motion, and replace-other.
- File picker via the existing `pickPath` helper. Remove the typed path as the only input.
- Chara root: folders, expand, kind filter, search, preview (nutexb image, mesh viewport, OBJ export, SSBH summary).
- Effect and sound roots: list and preview. No add, remove, replace, or repack.
- Files: `GvsUnitModelEditor.tsx` split if it passes 800 lines, new session components under `src/games/gvs/modelEditor/`, `gvsMode.test.tsx`. Reuse `GvsPackagePanel` / `GvsInspector` only if research showed the store collision is handled. Otherwise compose the same commands in session-local state.
- Test first: fixture with two motion members, frames 39 and 10. Clicking the second and writing a frame invokes `gvs_model_bundle_write_motion` with that index. A click on an effect member shows no replace button.

### Audit

- Vitest covers chara select, effect read-only, and the EXVS2 tabs.
- `cargo test -p exvs_gvs` still has disjoint group writes.
- Fail the audit if the GVS session renders a tab named Structure, Textures, or Icons, or if effect/sound `gvs_replace_file` is reachable from this page.

## A4. Use the workspace editors on the selected member

Outcome: the selected chara member opens the editor the workspace already uses. The session does not grow a second param parser, MSC parser, or effect parser.

### Research

Read `gvsEditorTabs.tsx`, `GvsParamTab.tsx`, `GvsMembersTab.tsx`, `GvsMscTab.tsx`, `GvsCostTab.tsx`, `GvsImageListTab.tsx`, `unitArchive.tsx`.

Answer, one row per editor:

| Editor | Workspace entry | Needs `Ps4EditorContext`? | Needs extracted package? | Session can mount it with a path? |
| --- | --- | --- | --- | --- |
| Typed param | `GvsParamTab` | | | |
| Motion list / replace / export | `GvsMembersTab` kind `chara` | | | |
| MSC | `GvsMscTab` | | | |
| Effect members | `GvsMembersTab` kind `effect` | | | |
| Sound banks | `GvsMembersTab` kind `sound` plus `SYSTEM_SOUND_BANKS` | | | |
| Card icons | `GvsImageListTab` `CARD_IMAGE_COLUMNS` | | | |
| Cost / HP | `GvsCostTab` | | | |

Hashes already known: `unitCostValue` `0x7D1A0ACF`, `baseMaxDurability` `0xB7D5327E`. Card columns: `ms_ms_s` `0xE4E3753B`, `ms_ms_l` `0xC8CDB696`, `ms_vs_r` `0x11A659D4`, `ms_vs_l` `0x1CFE4C4F`, `ms_vs_s_r` `0x5EDC5633`, `ms_vs_s_l` `0xB903F9EC`.

Exit: for each row, either "mount this component" with the props, or "navigate to the workspace tab" with the route and the unit id to select. Do not copy the editor.

### Implementation

- Selected param member opens the chosen param path and can edit every row and cell the typed editor already saves.
- Selected `nuanmb` can replace and export. End-frame write stays on `gvs_model_bundle_write_motion` (header patch for v1.2).
- MSC members open the MSC workspace on `0.bscex` / `1.cscex` / `2.dscex`.
- Effect, bank, card-icon, and cost actions from the research table.
- Saves that hit the chara package still go through `gvsWritePackage`. Cost writes the param member inside chara. Card icons and effect and sound writes target their own archives and their own repack (A2's chara repack does not include them).
- Test first: vitest selects the param path from the fixture and invokes `gvs_model_bundle_save_param` or `gvs_table_write` / `parse_typed_param_file` as the research note specified, on that path, not on member 0 when member 0 is a different table.

### Audit

- Every new save invoke in the vitest names the package research allowed.
- Opening MSC does not change model, param, or motion bytes in the Rust isolation test (add a case if the session starts calling a new write).
- Fail the audit if a second param or MSC parser appears under `modelEditor/`.

## B1. MODEL / ANIME / AMMO folder round-trip

Outcome: optional export of one character-id row into the old folder split, and a pack back to the three archives. Untouched pack matches the source archive bytes. Opening a unit does not delete those folders.

Old layout from `E:\del\gundamv_All`:

| Archive | Folder | Contents |
| --- | --- | --- |
| `7C45E54C` | `MODEL` | `numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb`, helper and other bins |
| `7C45E54C` | `ANIME` | `nuanmb` |
| `7C45E54C` | `AMMO_HITBOX_INFO` | 9 bins, numeric names. `characterparam` is item index 3 |
| `7C45E54C` | `MSC`, `ms_ms_l`, `ms_vs_l`, `ms_vs_r` | scripts and card images that live in this archive |
| `871E708B` | `ALEO` | effect archive |
| `BC0158D5` | `NUS3BANK` | sound archive |

Known ammo sizes: `549.bin` 1376, `550` 3824, `551` 9412, `552` 3740, `553` 1098, `554` 2787, `555` 2832, `558` 68 (`AF AC AC B4`), `559` 592.

### Research

Read `E:\del\gundamv_All\folder_slice_test.js`, `GVS_UNIT_INFO_PLAN.md`, `GVS_UNIT_INFO_PROCESS.md`, and the extracted `7C45E54C` member paths (not the empty `OUT\1001001\ANIME`, which an old script deleted).

Answer:

1. Which path prefixes does the script treat as motion (`...\0\2`, and the checks for `...\0\6` and `...\0\7`)? List every `nuanmb` parent directory in the real package and say which rule matches it.
2. Which of the 9 ammo files are field tables (`A9 B8 AB CD`) and which are other magics? Item index 3 is which filename?
3. `ms_ms_l` and `ms_vs_*` in the old OUT folder: are those files inside `7C45E54C`, or separate archives the character list points at? Cite hashes.
4. Can this split be a view over `gvs_package.json` plus member bytes, with the FHM2D tree still the thing `repack_package` reads? If the split becomes the on-disk package, repack will break. Decide "export folder beside the package" or "replace the package directory". Only the first is compatible with the shipped repack unless research rewrites repack and proves byte identity.
5. Quote the old step that deleted `MODEL`, `ANIME`, and `AMMO`, so the implementation can name the function that must not be ported.

Exit: a path-to-folder table for every member of `7C45E54C`, `871E708B`, and `BC0158D5`. Members that match no rule stay listed as "unassigned" and block implementation until a rule exists.

### Implementation

- Add an export command that writes the split next to the workspace package and does not modify the package directory.
- Add a pack command that reads the split and calls the existing archive writer only when every exported file's bytes still match the manifest, or when research defined a replace path that preserves untouched bytes.
- Do not call this from the default open path.
- Test first: export then pack of an unmodified fixture equals the input archive bytes. A second test deletes nothing under `MODEL`, `ANIME`, or `AMMO_HITBOX_INFO` when the session opens.

### Audit

- Compare export file count to `partition` counts: every `nuanmb` is under `ANIME`, every model extension is under `MODEL`, the 9 ammo files are under `AMMO_HITBOX_INFO`, and no file is in two folders.
- Fail the audit if `repack_package` on the normal workspace package changes behavior, or if open/extract removes those folders.

## B2. Tree edits the workspace does not have

Outcome: rename a node, move it, reorder siblings, edit folder `nameHash` and `link`, edit a member type id. The three archives of one unit appear as three roots (A3 shows them; this package is the missing mutations).

### Research

Read `add_file`, `add_folder`, `remove_node`, `replace_file`, and the manifest structs in `package.rs`. Read the folder node rendered in `GvsInspector.tsx` (`nameHash`, `link`).

Answer:

1. Which manifest fields store the on-disk relative path, the folder name, `nameHash`, and `link`? Changing a name without changing the hash: does the game look up the hash? Cite the reader or say the reader is unknown.
2. `remove_node` plus `add_file` is not a move: what happens to file index and to other nodes' paths? A real move has to be one manifest edit. Sketch the edit on a two-file fixture.
3. Sibling order is the order of `children` in the manifest. Does `build_package_bytes` preserve that order? If yes, reorder is a permutation of `children`. If no, record the order the writer actually emits.
4. Type id comes from `type_for_extension`. When is an explicit type id legal for a `.bin` MSC file versus a `numshb`?
5. Which of these edits, if applied to effect or sound by mistake, would the session allow? A3 forbids those writes. This package adds the mutations on the chara root only unless research opens effect and sound on purpose.

Exit: one function per mutation, each with the manifest fields it changes. Any mutation whose hash rule is unknown stays unimplemented and is listed as blocked, not guessed.

### Implementation

- Implement only the mutations whose research exit gives a field list. Blocked rows stay in the note.
- Each mutation returns the new manifest and refuses a path that escapes the package directory.
- Test first: rename, move, and reorder on a four-member synthetic archive. Untouched `build_package_bytes` stays equal to the input. After reorder, a rebuild's member order matches the new `children` order. A type-id change on a `numshb` to a non-mesh id returns an error.

### Audit

- Diff the new functions against the research field list. Extra fields fail the audit.
- Run the synthetic round-trip and the existing package tests.
- Fail the audit if a mutation rewrites file bytes that the user did not replace.

## B3. Model and texture authoring

Outcome: change mesh, material, skeleton, helper, dynamics, or create a new nutexb, with a round-trip that the game container can store. Today the workspace views `numshb`, exports OBJ, replaces a whole file, and replaces pixels in an existing nutexb.

### Research

Read `ssbh_view.rs`, `nutexb.rs` (`replace_from_rgba`, `replace_from_dds`), `edit.rs` (`edit_model`), `GvsModelPanel.tsx`, and `docs/mbon-gvs/README.md` ("skinning, new NUT textures, model import").

Answer, per format `numshb`, `numdlb`, `numatb`, `nusktb`, `nuhlpb`, `nudnbb`, `nutexb`:

1. Which SSBH version does `7C45E54C` store? One example path and the version word.
2. Is there a writer in `exvs_gvs` or only a reader? Name it.
3. If the only writer is in an Over Boost module, say so and stop that format. Do not import it into `exvs_gvs`.
4. OBJ export drops skin weights. Which vertex attributes does `gvs_model_mesh` keep, and which does a legal `numshb` require?
5. Creating a nutexb: which formats `nutexb.rs` already encodes (`bc1` through `bc7`, `rgba8`)? A new file also needs a container type id `0x0B` and a name in the manifest. `add_file` already accepts a type id. Confirm that path is enough.

Exit: a table of formats that have a writer inside `exvs_gvs`, and a table of formats that stay view-only. Implementation may start only for rows with a writer.

### Implementation

- For each format the research table marks writable: a command that reads the member, applies one named edit, and writes the member through `replace_file` or the model-bundle replace path.
- Mesh import is in scope only when research listed every required attribute and a writer. Otherwise this phase ships the writable subset (for example new nutexb via `add_file` plus `Nutexb::to_bytes`) and leaves import blocked.
- Test first: identity write of one real `numshb` and one real `nutexb` from `7C45E54C` returns the same bytes. A new nutexb added to a synthetic package survives `build_package_bytes` and `classify` reports `Nutexb`.

### Audit

- Re-read the writer table against the code. A format marked view-only that gained a writer fails the audit.
- Grep the `exvs_gvs` crate for an Over Boost import. Any hit fails the audit.
- Run `cargo test -p exvs_gvs` and the provenance test.

## B4. Motion authoring

Outcome: edit curves, visibility, and CompensateScale, and change compression, without changing an untouched v1.2 clip. End-frame edits of existing v1.2 clips keep the header patch.

Shipped constraint: `write_motion_clip` for major 1 minor 2 calls `patch_v12_end_frame` and does not call `AnimData::to_anim()`. `to_anim` for v1.2 always emits Scale, Rotate, and Translate. The reader sets `override_translation = !has_translate` and `override_scale = !has_scale`. EXVS2-on-disk v1.2 stores final frame 60 and end frame in `unk2`. Landlong is the identity fixture (10846 bytes, frame 39).

### Research

Read `model_bundle.rs` (`patch_v12_end_frame`, `write_anim`, `omit_overridden_v12_channels`, `drop_unreferenced_v12_buffers`) and one real landlong track list (property names present on frame 0 of three tracks: one rotate-only, one with Translate, one with Scale if present).

Answer:

1. How many tracks in landlong omit Translate, how many omit Scale, how many include CompensateScale or Visibility?
2. Where are compression flags `0x3409` and `0x4409` stored (buffer header versus track header)? Quote the offset from one track.
3. Can a key be rewritten by patching the existing buffer, or does any key edit force `to_anim`? If it forces `to_anim`, the implementation must run `omit_overridden_v12_channels` and then prove the omitted channels stayed omitted on landlong. If that proof fails, key editing stays blocked.
4. Changing the end frame does not resample keys. Should a shorter end frame clamp, error, or leave keys past the end? Pick one. The header-only path stays the one used when the user changes only the end frame.
5. v2 clips already reencode through `write_anim`. Is any clip in `7C45E54C` v2? If none, v2 editing is out of this package.

Exit: either "key edits patch buffers" with the offsets, or "key edits blocked". The header-only end-frame path stays.

### Implementation

- Implement only the exit's allowed edit. End-frame-only writes of existing v1.2 files still call `patch_v12_end_frame`.
- Test first: landlong identity at 39.0 stays byte-equal. A rotate-only synthetic v1.2 write omits Translate and Scale. A new test that edits one Rotate key changes that key's bytes and no other track's channel set.

### Audit

- Re-run `landlong_identity_rewrite_keeps_rotate_only_channels` and `v12_rotate_only_write_omits_overridden_translate_and_scale`.
- Fail the audit if `write_motion_clip` for an existing v1.2 file calls `to_anim`, or if the file grows from 10846 on an identity write.

## B5. Ammo form and the Over Boost cost batch

Two different pipelines. Research splits them. Implementation may ship one and leave the other blocked.

### Research

Read `GvsParamTab.tsx`, `table.rs`, `schema.rs` field-table path, `E:\del\gundamv_All\gvsUnitTargets.js`, and the 9 ammo files inside `7C45E54C`.

Answer:

1. Map each of `549`, `550`, `551`, `552`, `553`, `554`, `555`, `558`, `559` to magic, row size, row count, and whether `read_table` accepts it. `558` (`AF AC AC B4`, 68 bytes) is not a field table. What reader, if any, accepts it?
2. Confirm item index 3 is `characterparam` and list `unitCostValue` and `baseMaxDurability` row ids in that file.
3. The Cost tab already edits those two fields for one unit. What would an ammo form show that the Cost tab and the typed param editor do not?
4. The 245-unit Over Boost batch uses `GVS_ID_OFFSET` `1000000000`, playable ids `[1001001001, 1052001001]`, boss ids `[1101002001, 1615001001]`, and the cost map 200→1500, 300→2000, 400→2500, 500→3000, boss→6000, other→1500. Which Over Boost file does it write? Writing it from `exvs_gvs` imports Over Boost or it shells out at the composition root. Which of those does ADR 0010 allow? If neither is clean, the batch stays blocked.

Exit: ammo form is a view over `read_table` / `write_table` for the files that parse, plus a separate blocked row for `558` and for the Over Boost batch if ADR blocks it.

### Implementation

- Session and workspace share one ammo reader in `exvs_gvs`. The form lists the 9 files, edits cells `write_table` supports, and errors on `558` until a reader exists.
- Do not add the Over Boost batch in this phase unless the research exit names a composition-root command and the target file.
- Test first: reading the 8 field tables from a fixture returns the research row counts. Writing one cell leaves the other 8 files byte-identical. `558` returns the research error.

### Audit

- No new dependency from `exvs_gvs` to Over Boost crates.
- Cost tab still edits one unit. The ammo form does not write effect or sound.
- Fail the audit if numeric filenames were replaced with guessed English names.

## B6. Structured editors for other members

Whole-file replace exists. A structured editor does not. Each row is its own research, implementation, and audit. Start the next row only after the previous row's audit exits or its research exit says "blocked".

| Id | Format | Known facts to verify | Research question that gates a writer |
| --- | --- | --- | --- |
| B6a | `SHLL` | Version `0x64`, 18 records, 592 bytes, EXVS2 record layout, no `_structure.json` | Which fields are safe to edit when `folder_index` has no structure-JSON target? |
| B6b | `jnttbl` (`JNTT`) | Extension assigned in `kinds.rs` | Record size, count, and whether a round-trip writer already exists in `exvs_gvs`. |
| B6c | `nuhlpb` | SSBH summary exists | Same writer question as B3. If B3 marked it view-only, this row stays view-only. |
| B6d | `nudnbb` | Type id `0x17` | Same as B6c. |
| B6e | Havok `.hkt` | Magic `TAG0`. Notes in `docs/havok-hkt-xml-conversion-analysis.md` | Can this package view records without a TAG0 writer? A writer stays blocked until that doc names offsets. |
| B6f | `RGDL` | Present as non-field `.bin` | Magic, record size, count. No writer until those three are known. |
| B6g | `AF AC AC B4` | 68 bytes, ammo file `558` | Same gate as B5's blocked row. One writer serves both. |
| B6h | Effect timeline | `efxbn`, `nuf`, `nufxlb`. Effect tab replaces files | Is there a timeline struct in `exvs_gvs`? If the only parser is Over Boost, this row stays replace-only. |
| B6i | `nus3bank` / `nus3audio` | Bank tab replaces the file. Voice port is a different pipeline | Clip count and codec of one bank in `BC0158D5`. An internal clip editor is blocked until the codec writer exists inside `exvs_gvs`. |

### Research

For the active row: dump the header of one real file from `7C45E54C` or `871E708B` or `BC0158D5`, cite `classify`, and fill the question in the table. Exit is "writer fields and a round-trip test" or "blocked, replace-only".

### Implementation

- One read model and, when the exit allows, one write that returns the original bytes on an identity edit.
- UI is a table of those fields on the selected other member (A3). No writer means the table is read-only and replace stays available.
- Test first: identity write equals input. A one-field edit changes only that field. `replace_other_member` still rejects model, param, and motion indexes.

### Audit

- The row's real file from the research note round-trips.
- Fail the audit if a blocked row gained a writer, or if SHLL edits invent a `_structure.json`.

## B7. Unnamed table words

Outcome: either a documented name for each word below, or an explicit "unknown" label with the hash or offset. The editor already shows hash or offset. This package does not rename a column from a guess.

Words:

- Stage list flags (`stage_list`).
- Title plate kinds (`title_plate_table`).
- Trial set columns (`trial_set_0` through `trial_set_3`).
- Raw path ID floats (`raw_path_id`).
- `090sound` mix tables (`sound_cue_mix`, `sound_mix_states`, `sound_table_8`).
- Four unnamed words in the voice resource record. Members 4–7 of version-2 `090sound` are the voice resource table and three category tables. The four words sit inside the resource record. See `docs/mbon-gvs/pilot-voice-port.md`.

### Research

For each bullet: schema id in `schema.rs`, column key (hash or offset), current label, and where a name could come from (IDA reader, a constant GVS string, or an EXVS2 field with the same hash). A matching EXVS2 hash is a candidate, not a rename, until the research note shows the GVS row width and the value range agree.

Exit: a table `column → name or still-unknown`. Still-unknown columns are a successful research result.

### Implementation

- Update `schema.rs` labels only for rows the exit marks named. Add the source (hash match plus row-width check) in the column's comment, in English.
- Test first: `schema-check` or the existing schema test fails if a still-unknown column lost its hash label, and passes when a named column shows the new name.

### Audit

- Diff `schema.rs` against the exit table. Every renamed column has a cited source. Guessed names fail the audit.
- Run `gvs_tool schema-check` on the workspace if it is present, and `cargo test -p exvs_gvs`.

## B8. Stage placement and stage port

Outcome: either a GVS placement editor and a port into an Over Boost stage folder, or a research note that GVS stages do not use the MBON layout and the work stops.

### Research

Read `docs/mbon-gvs/stage-port.md` and the GVS `stage_list` schema. The shipped port is `mbon_tool stage-port` and reads MBON archives named by `stage_list` hash `CE74091E` on the MBON side.

Answer:

1. Which archive hash does a GVS `stage_list` row store, and which container magics are inside one extracted GVS stage (models, collision, spawn)?
2. Which of those magics does `mbon_tool stage-port` already accept?
3. Placement editing: is there a placement file in the GVS stage at all?

Exit: "port these magics through a GVS-side adapter that does not link `exvs_gvs` into `exvs_mbon`" or "stop, layout differs". Composition root is the only place a port may call both crates.

### Implementation

- Only the magics in the exit. Placement editing only if a placement file was found.
- Test first: one fixture stage converts to the folder layout `stage-port.md` describes, or the test expects the research error for a magic that is out of scope.

### Audit

- `exvs_gvs` still has no MBON dependency. `exvs_mbon` still has no GVS dependency.
- Fail the audit if GVS stage bytes were forced through the MBON NUD/NTP3 path without the research note listing those magics in the GVS file.

## B9. Arbitrary `gvs_` filename prefix

Outcome: a decision. The shipped renamer accepts `gvs_chara`, `gvs_effect`, `gvs_sound`, `gvs_motion`, and `gvs_character_param`, and rewrites `gvs_chate` to `gvs_chara`. `E:\del\gundamv_All\rename_gvs_prefix.bat` prefixes any file whose first four characters are not `gvs_`.

### Research

Read `archive_label.rs` (`correct_gvs_name`, `parse_gvs_archive_label`) and `naming.rs`.

Answer:

1. Which callers use `suggest_gvs_name` (extract, auto-rename, CLI)?
2. If every file became `gvs_<name>`, which of those callers would treat the name as an unknown archive and fall back to the hash folder?
3. Is the bat file a user-facing requirement or a leftover of the old pipeline? The default decision is: do not prefix arbitrary names. Research may reverse that only with a caller that breaks without it.

Exit: "will not implement" (expected) or "implement for this caller only" with the caller named.

### Implementation

- If the exit is "will not implement", this phase is a one-line note in `A1-research`'s sibling file `B9-implementation.md` and no code change.
- If a caller was named: prefix only that caller's output. Do not change `correct_gvs_name`. Do not emit `chate`.
- Test first, only in the implement case: the named caller emits the prefix, and `parse_gvs_archive_label` still rejects an unknown prefixed token.

### Audit

- `auto_rename_rewrites_the_chate_misspelling` still expects `gvs_chara`.
- Fail the audit if a code change landed after a "will not implement" exit.

## B10. CLI writes for the model bundle

Outcome: `gvs_tool` can replace a model member, save one param cell, write one motion end frame, and replace one other member. Today `model-bundle` only prints counts and the first param field.

### Research

Read the `ModelBundle` arm in `src-tauri/crates/gvs/src/cli.rs` and the four functions in `model_bundle.rs` that the Tauri commands already call.

Answer:

1. The Tauri commands take a package directory and an index. The CLI should take the same arguments. Confirm the functions do not need the Tauri runtime.
2. Which stdout is stable for a script: one JSON object with `index`, `bytes`, and the group counts, matching the current `model-bundle` JSON?

Exit: four subcommands (`model-bundle-replace-model`, `model-bundle-save-param`, `model-bundle-write-motion`, `model-bundle-replace-other`) calling the existing functions. No new write logic in the binary.

### Implementation

- Add the four arms. Errors from a model index passed to replace-other print the Rust error and exit non-zero.
- Test first: on the synthetic package the library test already builds, replace-other changes one index, and replace-other on the model index fails. Prefer calling the library functions from a Rust test if invoking the binary rebuilds `app.exe`. A binary test is allowed only when `cargo test -p exvs_gvs --lib cli::tests` does not link `app.exe`.

### Audit

- Run the new test and the existing `model-bundle` double launch on an untouched synthetic package: both launches print the same counts.
- Fail the audit if the binary reimplements partition or the v1.2 header patch.

## C. Absent on purpose

Research that finds these layouts records "move to C" and stops. They are not unimplemented features waiting for a writer.

- `_structure.json` model groups. GVS models are archive members.
- An SHL `folder_index` editor tied to structure-JSON folder order.
- Weapon-icon folders. `nutexb` in `002chara` are model textures.
- A separate motion pack or param pack. Both live in `002chara`.

An EXVS2 unit opened from the folder path still uses Structure, Textures, Icons, and the EXVS2 extract / repack path.

## Non-goals

- MBON unit archives listed by `SCharacterList`.
- Merging GVS into the EXVS2 extractor.
- In-game playtesting.
- Rebuilding `app.exe` as part of any phase.
