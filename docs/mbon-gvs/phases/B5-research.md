# B5 research — ammo form, with the Over Boost cost batch blocked

Date: 2026-10-18. Package: B5. No product code in this note.

Two pipelines. This note splits them. Only the ammo form is eligible to build. The 245-unit Over Boost cost batch stays blocked.

## Questions

### 1. Magic, shape, and `read_table` for the nine ammo files

Unit `1001001`, chara archive `7C45E54C`. Two copies of the same nine members were read:

- Extracted package `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001`. `name_archive` names a typeless member `{index:04}.bin`, so these files are `0549.bin` … `0559.bin` at the package root.
- Old folder `E:\del\gundamv_All\OUT\1001001\AMMO_HITBOX_INFO`, unpadded `549.bin` … `559.bin`, in the order recorded by `7C45E54C_AMMO_HITBOX_INFO.json`.

Byte compare: every file matches except `552` / `0552`. The eight matches include `558`. Sizes match the plan.

| Order | Stem | Package file | Bytes | Magic | Rows | Row size | Fields | `read_table` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `549` | `0549.bin` | 1376 | `A9 B8 AB CD` (`0xCDABB8A9`) | 16 | 64 | 16 | accepts, field table |
| 1 | `550` | `0550.bin` | 3824 | `A9 B8 AB CD` | 30 | 108 | 27 | accepts, field table |
| 2 | `551` | `0551.bin` | 9412 | `A9 B8 AB CD` | 25 | 320 | 80 | accepts, field table |
| 3 | `552` | `0552.bin` | 3740 | `A9 B8 AB CD` | 1 | 740 | 183 | accepts, field table |
| 4 | `553` | `0553.bin` | 1098 | `A9 B8 AB CD` | 2 | 160 | 38 | accepts, field table |
| 5 | `554` | `0554.bin` | 2787 | `A9 B8 AB CD` | 5 | 284 | 69 | accepts, field table |
| 6 | `555` | `0555.bin` | 2832 | `A9 B8 AB CD` | 40 | 60 | 15 | accepts, field table |
| 7 | `558` | `0558.bin` | 68 | `AF AC AC B4` (`0xB4ACACAF`) | — | — | — | rejects |
| 8 | `559` | `0559.bin` | 592 | `A9 B8 AB CD` | 5 | 60 | 15 | accepts, field table |

Field-table magic is `table::FIELD_TABLE_MAGIC` (`A9 B8 AB CD`). On these eight files every descriptor kind is 1, 2, 5, or 7, which is the set `ValueKind::from_field_kind` accepts, and the header size word equals the file length. `read_table` therefore accepts them. `schema.rs` has no ammo-file column list; the field hashes travel in the file.

`558` is not a field table and not a record table (`A9 B8 AB CE`). The real `0558.bin` header is `AF AC AC B4`, then `00 00 01 00`, then `29 46 0F 00`. The word at +8 is `0x000F4629` (1001001, this unit's id), not the file length. `parse_raw` compares that word to the file length before it looks at the magic, so `read_table` on this file returns `format error: table header says 1001001 bytes but the file has 68`. A 68-byte buffer with the same magic and a size word of 68 reaches the magic arm and returns `format error: 0xB4ACACAF is not a GVS table magic`. `kinds::classify` has no arm for `AF AC AC B4`; the bytes fall through to `GvsKind::Binary`. Grep of `exvs_gvs` finds no `0xB4ACACAF` reader. Nothing in this crate accepts `558`. B6g is the later gate for a real reader. Until then a read returns an error. It is not skipped.

`name_archive` does not rename these members to English. The on-disk stem is the archive index, padded to four digits in a workspace package (`0549.bin`) and unpadded in the old OUT folder (`549.bin`). Both are stem integer 549. A lister must accept that integer and must not rename the file.

### 2. Item index 3 is characterparam

`E:\del\gundamv_All\gvsUnitTargets.js` sets `CHARACTERPARAM_ITEM_INDEX = 3` and `isCharacterParamBuffer` requires field-table magic plus field hash `0x7D1A0ACF` (`unitCostValue`). `7C45E54C_AMMO_HITBOX_INFO.json` item 3 is `AMMO_HITBOX_INFO\552.bin`. That is stem `552`, the fourth file in the ordered list above.

`0552.bin` (pristine package) has one row.

| What | Value |
| --- | --- |
| Row id | `0x1B12AE7D` (454209149). This is the only row id in the file. |
| `unitCostValue` | field hash `0x7D1A0ACF`, column 97, row offset `0x184`, kind 2 (i32). Cell value **400**. |
| `baseMaxDurability` | field hash `0xB7D5327E`, column 131, row offset `0x20C`, kind 2 (i32). Cell value **620**. |

Those two names are columns, not row ids. They sit on row `0x1B12AE7D`. `GvsCostTab.tsx` already uses the same two hashes (`COST_FIELD` / `DURABILITY_FIELD`).

The OUT copy `552.bin` differs in two bytes, offsets 3352 and 3353 (`0xD18`, `0xD19`). That is the low half of the `unitCostValue` dword: 400 in the package, 2500 in OUT. `baseMaxDurability` stays 620. OUT was rewritten by the cost batch below. The package file was not.

### 3. What an ammo form shows that Cost and the typed param editor do not

`GvsCostTab` loads `paramTables`, keeps the member whose kind is `characterparam`, and edits only `unitCostValue` and `baseMaxDurability` on row 0 of that file, plus the separate battle-system schemas. It does not open `549`, `550`, `551`, `553`, `554`, `555`, `558`, or `559`, and it does not show the other 181 fields of `552`.

`GvsParamTab` calls `gvs_param_tables`, which keeps a field table only when one typed param pool names more than half of its hashes, then opens it with `parse_typed_param_file` / `build_typed_param_file`. `558` is not a field table, so it is absent. The package has 10 field tables (`gvs-unit-model-editor.md`); the ammo set is 8 of them plus `558`, not "whatever the typed editor recognized".

An ammo form lists the nine numeric files of the selected unit's chara package, in the order above, under the names on disk. Cells of a file `read_table` accepts are edited with `write_table` (`gvs_table_write`). `558` shows the error string and no grid. It does not rename `549.bin` / `0549.bin` to an English filename. It does not write effect or sound. The Cost tab still edits one unit.

### 4. Over Boost 245-unit batch — blocked

`gvsUnitTargets.js` and `GVS_UNIT_INFO_PLAN.md` define the batch: `GVS_ID_OFFSET` `1000000000`, playable ids `[1001001001, 1052001001]`, boss ids `[1101002001, 1615001001]`, cost map 200→1500, 300→2000, 400→2500, 500→3000, boss→6000, other→1500. `GVS_UNIT_INFO_PROCESS.md` records the run on 2026-10-10.

It writes two places:

1. Each unit's characterparam, in place, through `exvs2_json edit --type characterparam`. That editor is `src-tauri/src/format/characterparam.rs` in the Over Boost app crate, not `exvs_gvs`. For unit 1001001 the file is item index 3 (`552.bin`). The OUT dword 2500 is the playable rule 400→2500. The other eight ammo files were left equal to the pristine copies.
2. The Over Boost out-game table `E:\XB\mod\041cpm\for_outgame\foroutgamecharacterparam_playable.bin` (319 rows to 564). That file is not a GVS archive.

ADR `docs/adr/0010-mbon-gvs-isolated-workspaces.md` decision 1: Over Boost modules do not import GVS, and GVS does not import Over Boost. The only shared touch points are composition-root wiring (workspace members, Tauri registration in `lib.rs`, routes). Importing `format::characterparam` into `exvs_gvs` violates that. Shelling out from `exvs_gvs` to `exvs2_json.exe` is the same dependency: the GVS crate would require an Over Boost binary and would write an Over Boost mod file. ADR does not list shell-out as a touch point.

A new command in the app crate could call the Over Boost writer without an `exvs_gvs` import. ADR allows the app crate to wire both games. It does not make an Over Boost file write part of the GVS ammo form, and this phase does not add that command. No `GVS_ID_OFFSET`. No cost map.

**The 245-unit Over Boost cost batch stays blocked.**

## Exit

- Build the ammo form. One reader in `exvs_gvs::table`: list the nine stems (unpadded or zero-padded `.bin`, integer stem, pack order), `read_table` for field tables, `Error` for `558` and any other non-field magic (do not skip), `write_table` for one cell so the other files stay byte-identical. Do not rename `549.bin`.
- `558` is a blocked row. The form shows the error string, not a grid. No new magic reader.
- The Over Boost batch is a separate blocked row. Do not implement it.

## Files to change

- `src-tauri/crates/gvs/src/table.rs` (helpers at the bottom; no new module)
- `src-tauri/crates/gvs/tests/ammo_form_test.rs`
- `src/games/gvs/editors/GvsAmmoForm.tsx`
- `src/games/gvs/editors/gvsEditorTabs.tsx` (one new tab)
- `src/games/gvs/i18n/en-US.json` and `zh-CN.json` (`ammoForm` only)
- This note, then `B5-implementation.md`

No new Tauri command: `gvs_package_view` already lists member paths, and `gvs_table_read` / `gvs_table_write` already take a path. No edit to `modelEditor/`, `package.rs`, `gvs_tool.rs`, `schema.rs`, `model_bundle.rs`, `commands.rs`, or `src/lib.rs`.

## Invariants

- `exvs_gvs` does not gain a dependency on an Over Boost crate.
- Numeric filenames stay numeric.
- A cell write touches one ammo file.
- `558` returns the `read_table` error (size word on the real file, magic arm when that word matches). No grid.
- The Cost tab still edits one unit. The ammo form does not write effect, sound, or `foroutgamecharacterparam_playable.bin`.
- No `GVS_ID_OFFSET` and no cost map 200→1500 in this phase.
