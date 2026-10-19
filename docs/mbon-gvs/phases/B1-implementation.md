# B1 implementation — MODEL / ANIME / AMMO folder round-trip

Date: 2026-10-18.

## Tests

Added `tests/split_layout_test.rs`:

- `export_then_identity_pack_matches_archive_and_does_not_delete_package` — synthetic `ArchiveDraft` (type `0x0E` mesh, type `0x00` field table, type `0x11` nuanmb, three MSC-magic bins), `package::extract_package`, export, `repack_package`, `build_package_bytes`, and `pack_split` all match the archive bytes. Folder counts are MODEL 1, ANIME 1, MSC 3 (`0.bscex`), OTHER 1. Pre-created `MODEL`, `ANIME`, and `AMMO_HITBOX_INFO` inside the package stay. A changed ANIME byte makes `pack_split` return `Err` and does not create the output archive.
- `export_does_not_delete_existing_split_folders` — `keep.txt` in those three output folders survives export.
- `effect_and_sound_routes_take_every_member` — stem `871E708B` puts every member in `ALEO`; stem `BC0158D5` puts the member in `NUS3BANK`.
- `ammo_indexes_round_trip_into_one_folder` — indexes 549, 550, 551, 552, 553, 554, 555, 558, 559 land in `AMMO_HITBOX_INFO` (9) and the other 551 bins land in `MODEL`. Identity pack matches.

Red, before `export_split` existed: compile failed with `cannot find function export_split` (9 errors).

Green command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --offline --test split_layout_test
```

Pass count: 4 passed, 0 failed.

`cargo check -p exvs_gvs --offline --tests --bins` reports 0 errors. It does not link `app.exe`. Cargo still prints the existing future-incompat note for `binrw` and `proc-macro-error2`.

## Behavior

- `gvs_tool split-export <package-dir> <output-dir>` calls `split_layout::export_split`. It writes `gvs_split.json` and one folder per assigned member. It does not modify the package and does not delete `MODEL`, `ANIME`, or `AMMO_HITBOX_INFO`.
- `gvs_tool split-pack <export-dir> <archive-output>` calls `split_layout::pack_split`. Every export file must match the recorded sha256 and the directory must contain only those files plus `gvs_split.json`. It then builds `ArchiveDraft` and calls `ArchiveDraft::write_path`. A mismatch returns `invalid request: ...` and does not write the archive.

## Files changed

- `src-tauri/crates/gvs/src/lib.rs` (`pub mod split_layout;`)
- `src-tauri/crates/gvs/src/split_layout.rs`
- `src-tauri/crates/gvs/src/bin/gvs_tool.rs` (`split-export`, `split-pack`)
- `src-tauri/crates/gvs/tests/split_layout_test.rs`
- `docs/mbon-gvs/phases/B1-research.md`
- `docs/mbon-gvs/phases/B1-membership.md`
- `docs/mbon-gvs/phases/B1-implementation.md`

Not changed: `package.rs`, `model_bundle.rs`, `schema.rs`, `commands.rs`, `api.ts`, the frontend, `GvsUnitModelEditor.tsx`, and the four `model-bundle-*` write arms.

## Deviations

None. The research note already kept the Tauri command and `gvsApi` out of this package.
