# B5 implementation — ammo form

Date: 2026-10-18.

The 245-unit Over Boost cost batch is not in this change. It stays blocked. No `GVS_ID_OFFSET`. No cost map. `exvs_gvs` does not import an Over Boost crate and does not shell out to `exvs2_json`.

## Tests

Added `src-tauri/crates/gvs/tests/ammo_form_test.rs`.

Red, before `read_ammo_table` treated a size-matched `AF AC AC B4` buffer as a magic error: the first fixture left the size word at 0, so `read_table` stopped with `table header says 0 bytes but the file has 68`. The other two tests already passed.

Green command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --offline --test ammo_form_test
```

Pass count: 3 passed, 0 failed.

- `ammo_field_tables_return_row_counts_write_one_cell_and_558_errors`
- `padded_ammo_names_keep_the_numeric_stem`
- `missing_ammo_stem_is_an_error`

`cargo test -p app` was not run. `app.exe` was not built. npm was not started.

## Behavior

`exvs_gvs::table` (bottom of `table.rs`, no new module):

- `list_ammo_members` walks a package directory for `549.bin` … `559.bin` in pack order. A stem may be unpadded or zero-padded (`0549.bin`). The returned stem is the integer (`549`). The relative path is the on-disk name. A missing stem or a duplicate stem returns `Error`.
- `read_ammo_table` calls `read_table`. A field table returns the document. A record table and any other non-field magic return `Error`.
- `write_ammo_cell` edits one cell through `write_table` and writes that file only.

Item index 3 is stem `552` (`CHARACTERPARAM_AMMO_INDEX`). Nothing renames `549.bin` to an English filename.

`GvsAmmoForm` is a Character tab (`gvs-ammo-form`) on the selected unit's chara package (`useUnitArchive("chara")`). It lists the nine files from `gvs_package_view` and reads or writes the selected file with `gvs_table_read` / `gvs_table_write` (`schema` null). A read error, including `558`, is the error string and not a grid. A cell blur writes that file only. Effect and sound are not opened.

## Files changed

- `src-tauri/crates/gvs/src/table.rs`
- `src-tauri/crates/gvs/tests/ammo_form_test.rs`
- `src/games/gvs/editors/GvsAmmoForm.tsx`
- `src/games/gvs/editors/gvsEditorTabs.tsx` (one tab added; existing tabs kept)
- `src/games/gvs/i18n/en-US.json` and `zh-CN.json` (top-level `ammoForm` only; `modelEditor` keys unchanged)
- `docs/mbon-gvs/phases/B5-research.md`
- `docs/mbon-gvs/phases/B5-implementation.md`

Not changed: `modelEditor/`, `package.rs`, `gvs_tool.rs`, `schema.rs`, `model_bundle.rs`, `commands.rs`, `src/lib.rs`, `api.ts`.

## Deviations

- No new Tauri command. `gvs_package_view` already lists paths, and `gvs_table_read` / `gvs_table_write` already take a path. The form repeats the nine stem integers so it can find `0549.bin` without a wrapper. The crate functions are what the test calls.
- The unit-model session was not given this form (`modelEditor/` stays untouched). The reader both sides can call is `exvs_gvs::table`.
- The synthetic `558` file sets its size word to 68 so the test reaches the magic arm (`0xB4ACACAF is not a GVS table magic`). On unit 1001001 the real `0558.bin` size word is the unit id `1001001`, so `read_table` returns `table header says 1001001 bytes but the file has 68` first. The form shows that string. Research note records both.

## Not done

The B5 audit phase is not started. The Over Boost 245-unit batch stays blocked. `558` still has no reader (B6g).
