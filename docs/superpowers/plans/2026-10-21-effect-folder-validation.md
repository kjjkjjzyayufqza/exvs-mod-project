# Effect-folder validation: game faults, false failures, and the repair

**Goal:** Make the EXVS2 Workspace effect page refuse a load/save/repack that the OB
loader will crash on or bind wrong, without refusing a vanilla pack the game already
runs, and without "repairing" bytes the loader depends on.

**Scope:** `src/page/TestEditor` effect tab, `src/services/effectFolder`,
`src-tauri/src/format/effect_folder.rs`, and the workspace repack dialog that the
effect tab actually calls. Stage-pack conversion (`ale_port`, `fhm2d_stage_effect_folder`)
is evidence, not the thing being edited.

**Evidence used:**

- `docs/efxbn-current-analysis-summary.md` — texture-before-effect registration, FAUC `0x0D0EB440`.
- `docs/olea-effect-research/aleo-to-efxbn.md` §2a, §3, §8a, §9 — key arrays, element types, hashes, OB anchors.
- `docs/olea-effect-research/converter-design.md` — boot crash, `SetupNewFormat`, table sizes, delete-effect gate.
- `docs/olea-effect-research/research-log.md` session 8 — same crash, and which structures the Rust packer already saves.
- `docs/olea-effect-research/common-resources.md` §6 — shared pack must be registered first.
- `docs/agent-sessions/2026-08-15` inside `2026-08-08-efxbn-format-rederivation.md` — cross-pack census.
- `docs/agent-sessions/2026-08-04-efxbn-copy-closure.md` — the false `lookupIndex → fileIndex` bug.
- `docs/agent-sessions/2026-08-05-efxbn-magic-offline-render.md` — mislabeled `.nuanmb`, `fileType` must stay `.bin`.

OB only. Addresses below are `vsac27_Release.exe`. Do not re-derive them from a later image.

---

## 0. What is wrong, in one pass

The effect tab has two packers and only the unused one validates.

| User action | Call | What the game is protected from |
|---|---|---|
| Open a pack | `inspect_effect_folder` | Nothing. A bad `.efxbn` becomes a warning and the row still appears with `efxbn: null`. |
| Save one `.efxbn` | `prepareEfxbnDocumentForWrite` then `write_effect_efxbn_file` | Frontend throws on a legal size-0 curve. Rust writes if the three region counts match. No pack-level check. |
| Validate button | `validate_effect_folder_for_repack` | Missing files, empty `.nusktb`/`.numshb`/`.numdlb`, unparsable `EFXB`, unknown element type, child/texture/curve indexes past their arrays. Missing models are warnings, so `valid` stays true. |
| Repack button | `EffectFolderEditorView` → `requestFhm2dRepack` → `ListeningRepackDialog` → `repackFolderUsingStructureToModFolder` → `repack_fhm2d` | Nothing in this list. `repack_fhm2d` never calls `validate_effect_folder_for_repack`. |

`repack_effect_folder_fhm2d` (`stage_commands.rs`, `effect_folder::repack_effect_folder_from_structure`) does call the validator and refuses `valid == false`. `repackEffectFolderToModFolder` in `effectFolderService.ts` is the matching frontend wrapper. The effect tab does not call either. Grep confirms the only `repack_fhm2d` caller on this button is `src/utils/repackRunner.ts`.

`valid` is `errors.is_empty()` (`validation_result`). Every "the game will draw this wrong" finding is pushed to `warnings`. Turning those sentences red in the UI does nothing: Repack never reads them.

The Rust packer (`fhm2d_pack::build_sorted_type_groups`) regroups rows by type id before it writes the type table. The 2026-10-19 heap smash was `compression.js` numbering types by first-seen order while sorting the type table. The effect button does not use `compression.js`. Out-of-order `SubFileData` is not, by itself, a crash on this button. See pitfall P1 before anyone "fixes" that by rejecting those JSON files.

---

## 1. Two different type systems

People keep collapsing these. They are different fields, different crash sites, and a fix for one breaks the other.

### 1.1 FHM2D `fileType` — inflate buffer

`compression.js` and the Rust packer both assign a type id from the extension (`get_file_type_id`). `.nutexb` is `0x0B`. `.nusktb` `0x0C`, `.numatb` `0x0D`, `.numshb` `0x0E`, `.numdlb` `0x0F`, `.nuanmb` `0x11`. `.bin`, `.efxbn`, and every unknown extension are type `0`.

`DplLoader_ThreadLoad` (`sub_14011E5F0`) allocates one buffer per type-table record and inflates each file to `buffer + offset` with no bounds check. A file whose type id does not match the buffer it was given writes off the heap. The crash shows up in an unrelated thread (decode, compute dispatch, allocator). That is the 2026-10-19 boot failure of `0x1587139A`: 394 appended rows all landed in the type-0 buffer, and the file table placed data out to byte 10,957,584 of a buffer the type table had sized at 5,637,280. Details and the before/after counts are in `converter-design.md` "Boot crash of the first delivery".

The Rust packer avoids that class by grouping on the type id and remapping `fileIndex` in the packed tree (`remap_structure_file_indices`). It does not rewrite the on-disk structure JSON. The editor's `write_structure_file` separately calls `order_rows_for_packer`, which renumbers `fileIndex` and `originalFileIndex` to the row position and remaps tree items. That runs on import, delete, copy, and hash edit. It does not run on Validate or on a JSON the user edited by hand.

**Pitfall P1 — do not fail Rust repack because `fileIndex != position`.** `check_structure_for_packer` (`fhm2d_pack_order.rs`) is the gate for `compression.js`. The research log says kjjkjjzyayufqza's pre-fix unit folders pack correctly with the Rust packer and crash with `compression.js`. The effect button uses the Rust packer. Rejecting those JSON files blocks a repack the game can load. Keep `check_structure_for_packer` as a warning ("this JSON will crash if packed with compression.js"). Run `check_packed_layout` on the bytes just written, and delete the new file if it fails. Validate must not rewrite the JSON: renumbering `fileIndex` under an open editor desynchronises every selection keyed by `fileIndex`.

**Pitfall P2 — do not "fix" a MINA payload by setting `fileType` to `.nuanmb`.** Extracted effect motions are `HBSS` / `MINA` with `fileType` `.bin`, so they stay in the type-0 buffer, which is where the original pack put them (`2026-08-05` repack audit). `get_file_type_id(".nuanmb")` is `0x11`. Changing the JSON field moves the file into another buffer. The structure item tag (`unk2`), not `fileType`, is what the effect registrar reads. Repairing the extension in `SubFileData` to make the validator happy changes the packed type id. Leave `fileType` alone.

**Pitfall P3 — `.jnttbl` is stored as `fileType` `.bin`.** `file_type_for_ext` does this on purpose. A rule "joint table fileType must be `.jnttbl`" groups it with a named type the original packs do not use, and splits it out of the type-0 buffer it shares with `.efxbn`. Vanilla joint tables are 0 bytes. `is_nonempty_required_model_ext` correctly ignores `.jnttbl`. Do not start requiring a non-empty joint table.

### 1.2 Structure item tag — effect registry

`sub_1408EF9E0` walks the tree and registers each leaf by the item type at runtime `+0x18` (`2026-08-05`: only type 0 is handed to `sub_14016BBD0` as an EFXBN payload). `aleo-to-efxbn.md` §9 names the registries: kind 0 effect, 1 texture, 2 model, 3 animation, keyed by the entry hash.

The JSON spellings this crate already writes:

| Kind | Where | Tag |
|---|---|---|
| Effect (`.efxbn`) | item `unk2` | `00000000` |
| Texture (`.nutexb`) | item `unk2` | `01000000` |
| Model folder | folder `unk3` | `2`, hash in `unk5` |
| Skeleton / material / mesh / model / joint table | item `unk2` | `10000000` / `21000000` / `30000000` / `40000000` / `50000000` |

`registration_rank` treats `unk2 == "01000000"` as texture and `unk2 == "00000000"` as effect. A `.nutexb` whose `unk2` is `00000000` is registered as an effect. The texture table never receives the hash. Every `.efxbn` that samples it keeps the default white texture, and the effect parser then tries to read a nutexb as `EFXB`.

**Pitfall P4 — extension and `unk2` are both required, and they are not interchangeable.** Classifying "anything named `.nutexb`" as a texture passes a file the loader will not put in the texture table. Classifying "anything with `unk2` `01000000`" as a texture without checking the payload passes a mis-tagged `.efxbn`. The check is: magic (or extension, for nutexb), `unk2`, and hash, all three.

**Pitfall P5 — `content_aware_effect_ext` is an editor view, not a pack edit.** It reads 0x14 bytes and reports `EFXB` as `.efxbn` and `HBSS`+`MINA` as `.nuanmb` so copy-closure can see file 129 in `053gbftry_005tsient_001`. It does not rewrite the JSON. Validation must use that classification when deciding "is this the animation the `.efxbn` names", and must still pack the original `fileType` (P2). `HBSS`+`LDOM` is not a motion; the existing test locks that.

---

## 2. Registration order (white texture)

Confirmed in game on FAUC `0x0D0EB440` (`efxbn-current-analysis-summary.md`).

`sub_1408EF9E0` registers in tree order. When an `.efxbn` is registered, `sub_140174B30` resolves each bound colour map through `sub_14016BE10`. A miss stores the default texture on the drawer and does not try again. A nutexb that exists, has the right hash, and sits later in the tree still draws white.

Shipped packs list textures, then model folders, then `.efxbn` files. `insert_in_registration_order` places new nodes that way inside the primary container. It does not reorder a tree that was already wrong. Validate does not walk the tree for this.

### The check

Flatten the structure in the order the registrar walks it: the `SubFileStructure` sequence, depth-first, folders entered before their later siblings. End markers are not entries. For each `.efxbn` (magic `EFXB`, item tag kind 0), every colour map it actually samples (section 6) that is present in this pack must appear earlier in that sequence, with texture tag `01000000`.

### Pitfalls

**P6 — "textures, then models, then effects" is stronger than the loader, and it is the right pack shape, but a later texture can still be legal for an earlier effect that does not sample it.** The fault is per sampled hash, not "any texture after any effect". An effect that only samples `000common_001` may legally sit before a texture that belongs to a different effect, as long as that other effect is later still. Rejecting every inversion will fail converted packs that interleave independent effects. Reject the inversion that strands a sampled hash.

**P7 — the primary container is not the whole pack.** `find_primary_container_mut` returns the first folder that already holds an `.efxbn`, a `.nutexb`, or a model group. Unit packs are nested (`0/0/<n>/...`), not one flat list. A texture inserted into the primary container is visible only to effects registered after that insertion point in the full walk. A texture that lives in a later folder is invisible to an effect in an earlier folder. Run the check on the full flattened walk. Do not only scan `find_primary_container`.

**P8 — a nutexb inside a model folder is not automatically a colour map.** Material items use `unk2` `21000000` and live under folder `unk3` 2. `colorMapId` is looked up in the effect texture registry (kind 1), not in the model's material set. A file that is "in the pack" under the model does not satisfy `sub_14016BE10`. Counting it as registered produces a false pass and the game still draws white.

**P9 — the shared pack is a different registration, earlier in time.** A hash that exists only in sibling `000common_001` is legal even when this pack's own tree has no such texture, provided the game registered the shared pack first (`common-resources.md` §6, kjjkjjzyayufqza's decision 3). The editor cannot see the game's pack load order. It can see whether the sibling folder is next to this one. If the sibling is missing, do not convert "texture not in this pack" into an error (section 7). The white-texture check in section 2 applies only to hashes this pack itself contains.

**P10 — import currently inserts by rank, then `write_structure_file` reorders rows for the packer.** Row reorder remaps `fileIndex`. It does not reorder siblings. A later hand-edit or a paste (`repackClipboard.ts` appends children at the end of the folder) bypasses `insert_in_registration_order`. Paste of a texture onto a folder whose last child is an `.efxbn` recreates the FAUC bug. The validator has to catch that path; fixing only `import_effect_file` does not.

---

## 3. Model folders and `SetupNewFormat`

`ModelDataSet::SetupNewFormat` (`sub_1402EE420`) walks each model folder in item order. The mesh binds the skeleton already loaded. The model throws unless a mesh came first. The `default` arm throws `LocalException` on an item type it does not load, and the load then dies on a null read (`fhm2d_stage_model_folder.rs` header).

Legal item types: `0x10` skeleton, `0x21` material, `0x30` mesh, `0x40` model, `0x50` joint table, `0x60` / `0x61` animations, and a subfolder whose type is `0x20` (material texture container). Load order among skeleton, mesh, and model must be non-decreasing. `structure_model_folder_type_error` already implements this. `validate_effect_folder_for_repack` does not call it. It only checks that the extensions `.nusktb`, `.numshb`, `.numdlb`, `.jnttbl` occur somewhere inside the folder, via a `HashSet` of extensions. A set has no order. Joint-table, model, mesh, skeleton satisfies the set and throws in game. That was the second fault in the 2026-10-19 delivery: the importer name-sorted the folder.

`import_effect_model_folder` sorts with `model_part_rank` (skeleton, material, mesh, model, joint table) and `validate_model_ext_set` requires exactly one of the four required extensions. Copy clones the source node, so a bad source stays bad. A folder that was imported before that sort, or pasted, is not repaired.

Empty `.nusktb` / `.numshb` / `.numdlb` are already errors. Empty `.jnttbl` is what vanilla ships (P3).

### Pitfalls

**P11 — call `structure_model_folder_type_error`; do not reimplement it on extensions.** The throw is on the `unk2` byte, not on the file extension. A `.numshb` tagged `00000000` is type 0, which is the `default` arm. An extension check passes and the game throws.

**P12 — do not require a `.numatb`.** It is optional in `missing_required_exts`. `validate_model_ext_set` requires one only for the placeholder importer, which is creating a new folder. Applying "exactly one numatb" to existing folders rejects vanilla models that have none and vanilla models that have two material containers. The stage survey expected zero or more `0x21` items, not exactly one.

**P13 — `nuhlpb` is in `is_model_file_ext` and is not in `SETUP_NEW_FORMAT_ITEM_TYPES`.** `item_unk2_for_ext` maps it to `00000000`. Packed inside a model folder, that is the throwing default arm. Do not invent a helper-bone tag. Before turning the stage checker on for every effect pack, scan effect-pack model folders. The 4,447-folder survey (research log session 8) found no load-order violation and the stage checker describes what `SetupNewFormat` accepts. If an effect folder contains a file the checker rejects, that file is a crash, not an exemption — unless the scan shows `SetupNewFormat`'s effect-pack caller accepts an extra type the stage note missed. Do not add the exemption first.

**P14 — `is_model_group` treats folder `unk3 == 2` as a model even when the children are not a model, and also treats any folder that contains a `.numdlb` as a model.** A content folder that happens to hold a loose `.numdlb` becomes subject to the load-order rule. That is what we want for the crash. It also means a badly filed `.numdlb` fails validate instead of being packed as a stray file. Say so in the error. Do not silently skip folders whose `unk3` is not 2: the loader keys off the item types inside, and a `.numdlb` tagged `40000000` still goes through `SetupNewFormat`.

**P15 — new-model import writes empty skeleton, mesh, and model files.** Those already fail the non-empty check, so Repack of a placeholder model is blocked once the effect validator actually runs. Do not special-case "empty but newly imported" as success. The joint table placeholder is empty and must remain legal (P3).

---

## 4. Hashes

The game keys every registry by CRC-32 of the lowercase stem (`sub_140177BE0` for effect ids; `fhm2d_stage_effect_folder::effect_hash` for files and model folders). Texture and effect may share a stem. They live in different registries. Two entries in one registry may not.

`EffectFolderHash` carries `signed` (i32), `unsigned` (the same bits), and `hex`. JSON `unk3` / folder `unk5` are i32. `0xAD0769F6` (the common colour map in the 2026-08-15 note) is negative as i32. The frontend `destEfxbnHashSetFromItems` inserts both `unsigned >>> 0` and `signed >>> 0`, which is the same 32 bits twice. A comparison of the signed decimal to the unsigned decimal is a different number and will miss.

### The check

Within one pack, one registry: duplicate i32 hash is an error. Cross-registry duplicates are legal.

Stem check, only when the stem is a name:

- Take the filename stem, or the model folder name.
- If the stem is empty or all digits, it is an index name (`864.bin`, `167.efxbn`). The hash is `unk3` / `unk5` alone. Do not CRC the digits.
- Otherwise CRC-32 the lowercased stem and compare to the stored i32. Mismatch is an error: the name the user is editing is not the key the game looks up.

`effect_hash` in `fhm2d_stage_effect_folder.rs` already refuses all-digit stems. Reuse that rule. Do not copy a second CRC.

### Pitfalls

**P16 — index-named extracts are the common case, not a corner.** `fhm2d_stage_effect_folder` documents that an extracted vanilla `0/1` keeps `864.bin` and the hash lives only in the structure. Unit extracts do the same (`167.efxbn`, file 129). `crc32("167")` will not equal the real effect id. A gate that always recomputes from the filename marks every extracted pack broken and blocks Repack of files the game loads. The 2026-10-19 note "forced rebuild drops hashes of index-named files" is this bug on the stage side. Do not reintroduce it as a validator.

**P17 — lowercase before CRC, or do not compare.** `sub_140177BE0` lowercases. `effect_hash` lowercases. `collect_model_material_texture_ids` does not: it hashes `stem(reference)` as the numatb stored it. A material string `Smoke_001.nutexb` will not match a texture registered as `crc32("smoke_001")`. For effect/texture/model registry keys, lowercase. For material strings, do not silently lowercase until the material loader is shown to do the same; a false mismatch becomes a false error (section 7).

**P18 — `update_effect_folder_item_hash` writes `unk3` and nothing else.** It does not rename the file, does not rewrite `colorMapId` / `nudHandle` / `delete_effect_id` inside any `.efxbn`, and does not rewrite numatb texture names. After a hash edit, the structure key and the bytes that point at the old key disagree. That is a real fault the validator must report ("structure hash changed, N blocks still sample the old id"). Do not make the hash command rewrite those bytes as a side effect. The user may be correcting `unk3` to match the bytes, or changing the id on purpose. Report both directions and let the save/repack gate fail the one they did not update.

**P19 — clone identity changes the registry key only.** `createEfxbnCloneIdentityDrafts` recomputes a dest hash from the dest filename when cloning in place. The copied bytes still contain the source's model, texture, animation, and delete-effect ids. That is correct when the closure also copied those files under their original hashes. It is a dangling id when the user typed a new texture name and expected the `.efxbn` to follow. The validator reports the dangling id. It does not rewrite the `.efxbn` to "help".

**P20 — a unit pack that repeats a shared-pack hash is an override, not a collision error.** The 2026-08-15 note: the opened pack wins in the preview, because the editor is showing the file the user is editing. In game the shared pack is registered first and a later unit pack replaces that key. Authors use this to override a common texture. Erroring on "hash also exists in `000common_001`" forbids that. Warn: "this entry replaces the shared-pack entry of the same hash". Error only on two entries of the same kind inside the pack being packed.

**P21 — duplicate detection today is a warning, and only for `.efxbn` and `.nutexb` item hashes, inside `validate_effect_folder_for_repack`.** Model folder `unk5` is not in `seen_hash_by_kind`. Two model folders with the same `unk5` pack, and the second replaces the first. Include models and animations. Do not include a texture hash in the effect set.

**P22 — never treat `controlReferences[].lookupIndex` as a `fileIndex`.** The 2026-08-04 copy closure did that. Selectors are curve lengths, indexes are into the float-key table (`aleo-to-efxbn.md` §2a). The comment above `absorb_efxbn_summary_refs` exists because the bad expansion produced huge file lists. A validator that "resolves" lookup indexes against `SubFileData` will flag every real effect as corrupt.

**P23 — stale offsets.** `2026-08-04-efxbn-copy-closure.md` says the model id is at `meta+0x138` and the animation id at `meta+0x288`, and that the header is `0x20`. That note is the off-by-8 era (`control lookup starts at 0x20 + count * 0x370 - 8`). Current parser and `aleo-to-efxbn.md` agree: header `0x18`, block stride `0x370`, `nudHandle` at block `0x140`, `animationHash` at block `0x290`, colour map at model-control `0x04`. `parses_model_and_animation_ids_from_effect_meta` locks `0x140` / `0x290`. Do not "correct" the parser back to the August 4 numbers. There is a second test further down that still writes an animation id at `0x20 + 0x288` for a copy-closure fixture; that fixture is not the on-disk layout. Do not copy it into the validator.

---

## 5. `.efxbn` bytes

Parser (`parse_efxbn_bytes`): magic `EFXB`, header `fileSize` equals the byte length, block region `count * 0x370` stays inside the file, key region `count * 8` stays inside, model-control region `count * 0xB8` stays inside. Trailing bytes after that are accepted and ignored. `build_efxbn_bytes` does not write them back.

`validate_efxbn_summary` then checks:

- `effectType` is in `{1, 3, 5, 6, 8, 9, 10, 11}`.
- `childIndexSize` is not larger than the 8-slot array, and used slots that are `>= 0` are in range. Any negative value skips the range check. Unused slots are not required to be `-1`.
- Colour and UV parameter indexes that are `>= 0` are inside the model-control array. `-1` means unbound.
- A control reference with `selector == 0` is skipped. Otherwise `lookupIndex + selector` must not pass `curveKeyCount`. Overflow is a plain `usize` add.

`write_efxbn_file` does not call `validate_efxbn_summary`. It checks the path is an existing `.efxbn` under the effect root, then `build_efxbn_bytes` checks the three counts, 18 references, and the two reserve tails. A block with `childIndex` 999 writes.

`prepareEfxbnDocumentForWrite` is stricter and, on one point, wrong:

- It throws when `selector < 1` (`normalizeEfxbnSummaryForWrite`).
- It requires used child slots in range, unused slots equal to `-1`, no self-child, level equal to depth, and no cycle (`computeLevels` walks parents and throws).
- It requires curve ranges not to alias (`assertEfxbnCurvesAreExclusive`). The cited corpus is 0 of 130,842 references in `E:/XB/mod/006effect`.

### Key arrays, exactly

`aleo-to-efxbn.md` §2a, `sub_1401466E0`:

| `size` (`selector`) | `curveIndex` (`lookupIndex`) | Runtime |
|---|---|---|
| 0 | ignored | `curveIndex = -1`. The shader reads 0. This is the normal unused slot. |
| 1 | index of one lookup entry | Replaced by that entry's value. Not registered as a curve. |
| n > 1 | index of the first of n entries | Registered as one curve (`sub_14016C9D0`), resampled to 16 texels. Keys are life percent, 0..100. |

Size 0 is legal and is most of the 18 slots on a shipped block. The save path rejects it. Opening a real effect, editing one curve, and saving throws `has 0 keys` on every untouched slot. Repack of the unedited file does not, because Rust skips `selector == 0`. The two gates disagree, and the one the user hits on Save is the wrong one.

### The check, one function, three callers

`validate_efxbn_summary` becomes the predicate. `write_efxbn_file` calls it before writing and leaves the file untouched on failure. `validate_effect_folder_for_repack` already calls it. `prepareEfxbnDocumentForWrite` calls the same rule for size 0 instead of throwing.

Size 0: legal, no key read.

Size 1: that one entry exists. Do not require the key to be a curve.

Size > 1: the range exists, `checked_add` (a `u32::MAX` selector panics in debug and wraps in release today), keys use `total_cmp` so a NaN does not slip through `<=`, keys are non-decreasing, each key is in 0..=100.

`blendState` outside 0..=4: error. Those five are the presets `sub_1401774B0` maps (`aleo-to-efxbn.md` §7). Corpus mass is 0, 1, and 2. Do not coerce an unknown value to additive.

Type 5 with `stripSegmentInterval == 0`: error. The strip path divides by the interval (`min(32, life / interval)` in the kinetic strip). Do not rewrite the interval.

Type 9 with `childIndexSize == 0`, or whose first used child is not type 1, 3, 5, or 6: warning, not error. `normalize_efxbn_block` only rewrites the runtime type when the child is one of those four; otherwise the authored type stays 9. The draw-scheme gate (`EFXBN_DRAW_SCHEME_ENABLED_TYPES`) ignores type 9, so the block does not draw. That is a bad effect, not the `SetupNewFormat` throw. Do not delete the block.

Child slot rules of the frontend (unused slot must be `-1`, no self-child, no cycle, level equals depth): copy into Rust only after a corpus scan of shipped `.efxbn` shows zero violations. If the scan finds any, the frontend save check is already a false failure and must be relaxed to the vanilla pattern. Do not "fix" vanilla files on the way.

Curve-range exclusivity stays a Save rule of the editor. The game deduplicates curves. An aliased range in a file that already shipped must still repack. Do not put exclusivity in the repack gate.

### Pitfalls

**P24 — trailing bytes.** Parser allows `trailing_offset < len`. Writer emits `len == trailing_offset` and drops the tail. Current corpus trailing length is 0, except the placeholder from `write_placeholder_file`, which is 0x20 bytes with 8 trailing zeros (header claims size 0x20, regions end at 0x18). Saving that placeholder shrinks it and rewrites `fileSize`. If a real file ever has a non-zero tail, Save destroys it with no error. Rule: if `actual_size != trailing_offset`, refuse the write and name the extra length. Do not strip. A zero-filled placeholder may be rewritten only when the user is editing it and the tail is all zeros; still report the shrink in the save dialog. Do not pretend the round-trip was byte-identical.

**P25 — `version_or_flags` is not a version enum yet.** The placeholder writes `2`. Do not reject other values until a corpus count says shipped files are a single value. Rejecting "version != 2" bricks every file we have not counted.

**P26 — reserve tails and the 18 references are load-bearing.** `SEfxElementData.reserve_area[31]` and the model-control `reserve_area[12]` are in the reflected struct. Writer already requires those lengths. A validator that "drops unknown dwords" changes the stride and the next block starts at the wrong offset. `sub_140145DF0` copies `0x370` into a `0x410` slot. A short block shifts every later block. Keep the tails verbatim.

**P27 — `runtime` is derived.** `EfxbnRuntimeNormalization` (`zWriteEnable` forced when `blendState == 0`, cleared when soft particles are on, type 9 mapped to 0/2/4/7, strip defaults) must not be written back over the authored fields. The parser comment says the authored fields stay so a pack round-trips. A save that writes the normalised type in place turns a type-9 emitter into a type-0 block the loader does not branch on.

**P28 — `parentOf` keeps the last parent.** `computeLevels` overwrites when two blocks list the same child. The cycle walk then sees one parent. A double-parented child can save. Report "block N is a child of both A and B" as an error once the corpus scan shows vanilla has no double parents. Until that scan, report it as a warning on Repack and an error on Save (the editor produced it). Do not silently keep the last parent and recompute levels over the other edge; that deletes a link the file contained.

**P29 — NaN and negative zero.** `write_f32_le` uses `to_bits`. A comparison that uses `as f64` and back, or JSON `serde_json` default float, can collapse `-0.0` and quiet a NaN. The in-memory summary already stores `key_f32_bits`. Compare and write the bits. Do not run keys through `JSON.stringify` and back as the source of truth.

**P30 — placeholder `.efxbn` parses as success.** 0x20 bytes, magic, version 2, zero counts. `validate_efxbn_summary` returns no problems. Once Repack is gated, an imported empty effect still packs and registers an effect that draws nothing. Warn on zero blocks. Do not error: a legal effect could theoretically be empty, and the placeholder is how "new effect" starts. The user has to fill it before they care. An empty file with a non-`EFXB` magic is the error (section 8).

---

## 6. Which ids are actually sampled

`model_ids` is every `nudHandle`, including 0. `animation_ids` is every `animationHash`, including 0. `model_control_texture_ids` is every `colorMapId`, including 0, with no test of `inputSourceType`. `classify_resource_reference` treats 0 as unbound. Good. It does not know whether a non-zero colour map is bound.

A model control contributes its colour-map bit only when `input_source_type == 1` (`EFXBN_MODEL_CONTROL_INPUT_SOURCE_BOUND`), and only when a block's `colorTextureParameterIndex` points at it (`efxbn_draw_scheme`). UV slots set the UV-offset bit when the index is not `-1`, which is a different binding.

`delete_effect_id` (`+0x1AC`) and `normal_map_hash` (`+0x1C8`) are on the block. They are not in the three id vectors. The delivery gate required every delete-effect id of 493 `.efxbn` files to be registered. Inspect never looks.

`material_texture_ids` are collected from `.numatb` and stored on the model. Inspect does not pass them to `classify_resource_reference`. Copy treats a miss as silent because "EXVS2 may use global pools".

### Census that forbids a blanket error

From the 11 non-common packs, resolved against the pack itself and `000common_001` (2026-08-15):

| Id | In own pack | Shared pack only | Nowhere |
|---|---|---|---|
| Model `nudHandle` | 484 (42.1%) | 664 (57.8%) | 1 (0.1%) |
| Texture `colorMapId` | 518 (30.2%) | 1,191 (69.5%) | 5 (0.3%) |
| Animation | 8 (80%) | 0 | 2 (20%) |

`000common_001` has 122 models and no `.nuanmb`. The whole corpus has 10 animation bindings. Two of them resolve nowhere. Those two are the proof that "animation id not in this pack and not in the shared pack" is not automatically a broken file. Copy already ignores globally resolved animations on purpose.

Models and colour maps that are "nowhere" are six ids across the whole scanned corpus. An error on "nowhere" fails those vanilla files. Re-scan before shipping the error, write the six (or however many remain) into the test by hash, and keep them as warnings with the file that contains them. New ids that are nowhere, once the shared pack was indexed, are errors. Do not hard-code the six as a permanent allowlist that hides a future typo of the same hash; the test lists them so a change in the census is visible.

### Resolution rules

| Id | Unbound | In this pack | In sibling `000common_001` | In neither, and the sibling was indexed | Sibling folder absent |
|---|---|---|---|---|---|
| `nudHandle` | 0, ignore | ok | ok, name it in the shared-pack summary | error, after the census pretest | warning, never error |
| Bound `colorMapId` (`inputSourceType == 1` and a block slot points here) | 0 or unbound control, ignore | ok, and section 2 if the texture is in this pack | ok | error, after the census pretest | warning |
| `normalMapHash` | 0, ignore | same as a bound colour map | same | warning until a corpus pass says vanilla always resolves it | warning |
| `deleteEffectId` | 0, ignore | the hash is some kind-0 item in this pack | the hash is some kind-0 item in the sibling, from structure `unk3` only | warning until that index exists and a corpus pass is clean | warning |
| `animationHash` | 0, ignore | a `HBSS`/`MINA` item with that `unk3` | shared pack has no motions; do not expect one | warning, not error (2 of 10) | warning |
| numatb texture stem | empty stem, ignore | warning if missing | warning if missing | warning | warning |

### Pitfalls

**P31 — indexing the shared pack by parsing every `.efxbn` body is what the inventory deliberately does not do.** The comment on `EffectFolderCommonPack` says the shared pack's ~1,000 files would dominate every inspect. Delete-effect and effect-id checks need the structure item hash and the extension, not the 0x370 blocks. Read `SubFileStructure` `unk3` for kind-0 items. Do not call `parse_efxbn_file` on the shared pack during inspect.

**P32 — sibling folder is not the game's load set.** The editor looks for `000common_001` next to the opened folder (`common_pack_root`). The game loads the boot effect package (`0x1587139A` in the delivery notes), which contains that shared pack plus the rest of the boot effects. A unit folder copied alone has no sibling. Every one of the ~58% model refs and ~70% texture refs then looks unresolved. Promoting that to an error makes a lone unit pack unrepackable even though the installed game still has the stock common pack. Absent sibling: keep today's warning, list the ids, `valid` stays true for those ids. Present sibling that fails to parse: error, as today (`collect_common_pack`), because a half-read index would mark real refs as missing or, worse, mark missing refs as found.

**P33 — do not require the shared pack to be packed first from this dialog.** The dialog packs the packs the user ticked, in list order. The game's load order is the boot set, then mods. Warning "shared pack is not in this repack batch" is noise when the user is repacking one unit over a stock boot pack. The registration-order check inside one pack (section 2) is the part this dialog can actually guarantee.

**P34 — `colorMapId` on an unbound control.** Flagging every non-zero `colorMapId` marks controls the shader never samples. That is a false error on files that leave a stale id in an unused slot. Sample only controls that a block slot references and whose `inputSourceType` is 1. A stale id on an unused control is a warning ("control N holds texture X and no block binds it"), not a repack failure.

**P35 — material textures stay warnings.** Copy's comment and the missing census are the reason. Treating them like `colorMapId` false-fails models whose numatb names a texture from a global/character pool. Also apply P17: do not lowercase those stems until the loader is shown to.

**P36 — this pack wins over the sibling on the same hash (P20).** Classify as "resolved here" first, which `classify_resource_reference` already does. Do not report a shared-pack hit for a hash this pack also defines.

**P37 — `delete_effect_id` is an effect-registry hash, not a block index.** It is not a `childIndex`. Do not range-check it against `effectCount`.

---

## 7. Why some misses must stay warnings

This is the hole in a plan that says "unresolved reference is an error".

The game draws white or skips a model when a hash is missing. That is a real defect when the editor created it (deleted the texture, typed a bad hash, pasted an `.efxbn` without its nutexb). It is not a defect when:

- the id lives in `000common_001` and that folder is not next to the file being packed (P32);
- the id is one of the corpus "nowhere" leftovers (section 6 table);
- the id is an animation the 10-binding census already found outside every effect pack;
- the id is a numatb texture from a global pool.

`valid == false` blocks Repack once the button is wired to the gate. A false `valid == false` means the user cannot ship a vanilla pack. That is worse than today's warning, which at least packs.

Editor-caused misses are still errors:

- structure item points at a path that is not a file (already an error);
- a hash that matched a file in this pack before a delete, and the `.efxbn` still names it — the delete path does not scan `.efxbn` bodies, so this is the validator's job after the fact, and it is an error when the sibling index is available and the hash is in neither pack;
- section 2 inversion, which vanilla does not do;
- section 3 order, which the 4,447-folder survey does not do;
- section 4 duplicate inside one registry, which shipped packs do not do;
- section 4 name/hash mismatch on a non-index stem, which is the user renaming a file and forgetting `unk3`.

Inspect keeps showing warnings for the non-blocking class. The UI already splits them (`partitionEffectFolderWarnings`). Extend the split with a stable `code` on each finding. Do not keep matching English sentences. The current split keys off `"from the shared pack 000common_001"`, `"Shared effect pack 000common_001 is not next to"`, and `"that exists in neither this pack nor"`. Any reword of those sentences silently moves a fault into `other` and the panel lies. A `code` field (`shared-pack-hit`, `shared-pack-absent`, `unresolved-model`, `registration-order`, ...) is the fix. Keep the sentence for humans.

---

## 8. Textures, meshes, and other payloads

**Empty or unreadable `.nutexb`:** error when the file is in the pack. Import's placeholder for a texture is `Vec::new()` (`write_placeholder_file`). That packs today. The texture loader then faults. Parse with the existing nutexb reader. Do not require a particular codec beyond "the reader accepts it", or a legal codec we have not listed becomes an error.

**`textureWidth` / `textureHeight` on a bound control** must match the nutexb footer of the texture that `colorMapId` resolved to. `readEffectFolderTextureSize` exists because the editor already mirrors those fields. A mismatch is a warning on first implementation, an error only after a corpus pass shows vanilla always matches. A false error here blocks every effect whose control was authored against a scaled texture we do not know about. UV animation `frameWidth` / `frameHeight` of 0 with `frameNum > 1` is the same class: warning, suspected divide, not yet a counted crash.

**Effect `.numshb` attribute set** from the delivery check: v1.8, Position0, Normal0, Binormal0, Tangent0, TextureCoordinate0, HalfFloat2_0. A placeholder or a homemade mesh that skips one of those faults the effect drawer. Error when the mesh is inside an effect model folder and the attribute is missing. Do not apply the character-model attribute set. Do not require a second UV set; `mesh_multi_uv_flag` is optional and the parser already refuses to guess it (`EfxbnDrawScheme` comment: the parser has no mesh).

**`.nuanmb` magic:** if the editor classified it as motion (`HBSS`/`MINA`), the bytes must stay that. A file tagged as animation in the editor and starting with `EFXB` is a classification bug; trust magic over the filename (P5). Do not change `fileType` (P2).

**Table budgets.** `sub_140145DF0` / `CEfxEffectManager3rd`: 16,384 element slots (past the end is `_wassert`), 16,384 float-key slots and 4,096 parent slots (not bounds-checked — the same heap class as the type-buffer bug), 2,048 effect ids. The rebuilt boot pack alone is 4,814 elements, 1,369 multi-key curves, 3,098 texture parameters. A unit pack will not reach 16,384 by itself.

**P38 — a per-folder `count > 16384` check never fires on a unit pack and must not be described as covering the boot total.** Summing this folder plus the sibling shared pack double-counts once the boot package already contains the shared pack, and still misses the rest of the boot package. Implement a report: this pack's element count, multi-key curve count (`selector > 1` only; size-1 constants do not take a curve row), and texture-parameter count, read from headers (`0x0C`, `0x10`, `0x14`) without a full block parse where that is enough. Error only when this pack alone exceeds a table. Print the boot figures from the research note in the warning text so nobody adds the unit count to 4,814 by hand and blocks the pack. Parent-instance slots (4,096) are live particles, not a file property. Leave them out.

---

## 9. Save, load, copy, paste, delete

**Load.** `inspect_effect_folder` records parse failures as warnings and still returns the row. The page looks ready. After this work, inspect fills the same finding list the validator uses. It does not refuse to open. The user has to be able to open a broken pack in order to fix it. Repack is what refuses.

**Save.** `EffectFolder3dPreview` calls `prepareEfxbnDocumentForWrite` before the confirm dialog. That must accept size 0 (section 5). Then `write_efxbn_file` runs the same predicate and refuses a trailing tail (P24). Save does not repack. A successful save of one file can still leave the pack illegal (registration order, missing texture). The save result says that, and does not start a repack on its own.

**Copy.** Closure is source-local on purpose. Shared-pack resources are not copied (`2026-08-15` "Copy is deliberately unchanged"). Do not "fix" copy by embedding `000common_001` into the destination. Destination validate uses the destination's sibling shared pack. Control references are not file indexes (P22).

**Paste.** `pasteClipboardItems` appends. It does not apply `RegistrationRank` or model load order (P10). The validator is the backstop. Optionally teach paste to insert by rank later; that is not a substitute for the check, because the JSON can still be hand-edited.

**Delete.** Removes the structure node and optionally the file. It does not clear `nudHandle` / `colorMapId` / `deleteEffectId` in survivors. The next validate reports those ids. Do not scan-and-rewrite every `.efxbn` on delete.

**Hash edit.** P18.

**Import.** Placeholder `.efxbn` is a warning (P30). Placeholder `.nutexb` is an error once nutexb parse is required (section 8), which means "import empty texture" cannot succeed and then pack. Change import to refuse an empty texture instead of writing one and failing later, so the user sees the error at import. Placeholder model parts stay as they are: empty mesh fails validate, empty joint table is legal.

---

## 10. Wiring the button

`ListeningRepackDialog.handleConfirm` loops selected packs and calls `repackFolderUsingStructureToModFolder`, which always invokes `repack_fhm2d`. One pack's failure toasts and the loop continues. The dialog then closes.

Change:

- If the structure contains at least one file whose magic is `EFXB` or whose `actual_ext` is `.efxbn`, call `repack_effect_folder_fhm2d` (or `repackEffectFolderToModFolder`). Character, stage, MSC, GUI packs keep `repack_fhm2d`. Detect by content, not by the tab the user had focused: the dialog can hold a mixed selection, and the file tree can repack an effect folder without the effect tab open.
- The effect command already refuses when `valid` is false. After sections 2–6, `valid` means the blocking class only.
- On failure, leave the output untouched (`atomic_write` is already true; a `check_packed_layout` failure must remove a partial output the same way).
- The effect tab's Repack button stays enabled. Disabling it until Validate is clicked just creates a second path users will bypass from the file tree. The command is the gate.
- `validate_effect_folder_for_repack` stays available for the Validate button, and it must be the same function the repack command calls. Do not grow a second list of checks in the React page.

**P39 — do not run the effect validator on every pack.** A character pack has no `.efxbn` and will fail "effect root" / model-folder rules that are about effect models. Gate on the magic/extension test above. A stage pack that contains `0/1` with `.efxbn` is an effect-bearing pack; the stage workspace has its own checker (`structure_model_folder_type_error` is already in the stage path). Calling the effect validator on a stage pack from this dialog is correct only for the effect folder inside it, not for the stage models. If the structure is a stage (content folder plus effect folder, as `converted_effect_folder` describes), leave it on the stage repack path. The effect command assumes the structure root is an effect pack (`infer_root_from_structure_path`). Pointing it at a stage JSON checks the wrong tree.

**P40 — `repack_effect_folder_from_structure` infers the effect root by stripping `_structure.json`.** A structure that does not sit next to its folder fails closed. Do not fall back to `repack_fhm2d` on that error. Falling back is how a broken path skips the gate.

---

## 11. Order of work

Each step is independently shippable. Do not start step 3 by turning warnings into errors.

1. **Route effect repacks through `repack_effect_folder_fhm2d` and add `code` on findings.** No new severity. The existing errors start blocking the button that currently ignores them. Add a dialog test: an effect structure invokes the effect command; a character structure still invokes `repack_fhm2d`.

2. **Stop Save from rejecting size 0.** `normalizeEfxbnSummaryForWrite` must pass `selector == 0` through without reading keys. Add a fixture whose 18 references are all size 0 and whose save payload still has `selector == 0`. Call `validate_efxbn_summary` from `write_efxbn_file` before the temp file is created. Refuse a non-empty trailing tail (P24).

3. **Blocking structural checks that vanilla already satisfies:** model-folder `structure_model_folder_type_error` (after the effect-pack scan in P13), registration-order inversions (section 2), kind-tag versus magic (sections 1.2 and P4), in-pack duplicate hash per registry (P21), non-index stem versus `unk3` (P16). Corpus pretest for these is the existing 4,447-folder result plus one effect-pack scan recorded in the test output. A pretest failure means the check is wrong, not that the pack should be auto-edited.

4. **Reference resolution with the severity table in section 6.** Re-run the 11-pack census first. Commit the "nowhere" hashes as warning fixtures. Absent sibling stays a warning (P32). Shared-pack effect ids for `deleteEffectId` come from structure hashes only (P31).

5. **`check_packed_layout` on the bytes the effect command just wrote.** Failure deletes the output and returns the layout error. Do not reject unordered JSON on this path (P1).

6. **Header budget report (P38), nutexb parse, mesh attribute set.** Width/height mismatch stays a warning until its own census says otherwise.

Validate stays read-only through all six steps (P1). No command rewrites a `.efxbn` to satisfy the checker.

---

## 12. Tests

Debug tests, `src-tauri/` default target dir. Do not add `--release`. One fixture, one assertion.

Already specified by the failures above:

| Fixture | Expect |
|---|---|
| Texture hash sampled by an `.efxbn`, file present, tree position after that `.efxbn`, `unk2` `01000000` | error `registration-order`, repack writes nothing |
| Same texture only in a sibling `000common_001`, absent from this tree | no registration error |
| Same texture present, but `unk2` `00000000` | error `kind-tag` |
| Model children ordered joint table, model, mesh, skeleton | error from `structure_model_folder_type_error`, names both file indexes |
| Same folder ordered skeleton, mesh, model, joint table, joint table 0 bytes, `fileType` `.bin` | pass, and packed type of the joint table stays 0 |
| `.nuanmb` magic with `fileType` `.bin` | pass, packed type stays 0 |
| Two kind-0 items, same `unk3` | error `duplicate-hash` |
| A `.nutexb` and an `.efxbn` with the same `unk3` | pass |
| File `167.efxbn` whose `unk3` is not `crc32("167")` | pass (P16) |
| File `smoke_001.nutexb` whose `unk3` is `crc32("Smoke_001")` without lowercasing, stored hash is `crc32("smoke_001")` | pass; the inverse mismatch errors |
| Size-0 selectors, save | payload still size 0, file magic `EFXB` |
| `selector` huge enough that `lookup + selector` wraps | error, original file bytes unchanged |
| Trailing 16 non-zero bytes | `write_efxbn_file` errors, original bytes unchanged |
| Sibling shared pack absent, model id that the census says lives only in the shared pack | warning `shared-pack-absent`, `valid` true |
| Sibling present, model id in neither | error, unless the id is one of the recorded nowhere fixtures, which warn |
| Animation id not in the pack | warning, `valid` true |
| `lookupIndex` equal to some `fileIndex` | not reported as a missing file (P22) |
| Effect structure through the dialog runner | command `repack_effect_folder_fhm2d` |
| Character structure through the same runner | command `repack_fhm2d` |
| Packed bytes whose type table is short | `check_packed_layout` fails, output path absent |

Frontend: `normalizeEfxbnSummaryForWrite` on a block with seventeen size-0 references and one size-2 curve returns the seventeen still at 0. `partitionEffectFolderWarnings` keys off `code`, and a reworded sentence does not change the bucket.

---

## 13. What this plan does not do

- It does not make the preview match the game. Draw-scheme bits, the view-angle ramp, and ALE conversion loss are other plans.
- It does not pack with `compression.js`.
- It does not auto-rewrite trees into "textures, models, effects" during Validate. Authors can still do that in a later edit command. The gate only refuses the inversion that strands a sampled texture.
- It does not embed `000common_001` into unit packs.
- It does not treat a later-than-OB executable as a source.
