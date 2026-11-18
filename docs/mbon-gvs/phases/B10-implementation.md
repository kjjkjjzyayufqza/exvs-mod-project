# B10 implementation — CLI writes for the model bundle

Date: 2026-10-18.

## Tests

Added `model_bundle_cli_writes_one_member_and_rejects_other_on_model` in `src-tauri/crates/gvs/src/cli.rs`. It calls `run` on the synthetic one-folder archive (type `0x0E` mesh, type `0x00` field table, type `0x11` Anim 2.0, type `0x00` other bytes) after `package::extract_package`.

Red, before the four arms existed: the test panicked on `unrecognized subcommand 'model-bundle-replace-other'`. `model-bundle` had already returned twice.

Green command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --lib cli::tests --offline model_bundle_cli_writes_one_member_and_rejects_other_on_model
```

Pass count: 1 passed, 0 failed. The bin harness has that one test. `cargo test -p exvs_gvs --lib cli::tests --offline` is the same result. It does not link `app.exe`.

`cargo check -p exvs_gvs --offline --lib --bins` reports no warning in this crate. Cargo still prints the existing future-incompat note for `binrw` and `proc-macro-error2`.

## Behavior

- `model-bundle-replace-model <package> <index> <source>` reads the source file and calls `replace_model_member`.
- `model-bundle-save-param <package> <index> <row-id> <column> <value>` parses one JSON number and calls `save_param_field`. An integer token stays a JSON integer (`json!(i64)`). A token with `.`, `e`, or `E` is `json!(f64)`. Anything else, and a non-finite float, returns an error and does not write.
- `model-bundle-write-motion <package> <index> <final-frame>` calls `write_motion_clip` with an `f32`.
- `model-bundle-replace-other <package> <index> <source>` reads the source file and calls `replace_other_member`. A model index prints the library error (`invalid request: ... other-feature writes do not change model, param, or motion`) and `main` exits non-zero.

Success stdout is the existing envelope `{ tool, provenance, result }`. `result` is `{ index, bytes, model, param, motion, other }`. `bytes` is the length of the vector the library returned. The four counts come from `partition` after the write.

## Files changed

- `src-tauri/crates/gvs/src/cli.rs`
- `src-tauri/crates/gvs/Cargo.toml` (`gvs_tool` `test = true`)
- `docs/mbon-gvs/phases/B10-research.md`
- `docs/mbon-gvs/phases/B10-implementation.md`

Not changed: `model_bundle.rs`, the Tauri adapter, frontend, `GvsUnitModelEditor.tsx`, `session.ts`, i18n, `gvsMode.test.tsx`, the `ssbh` checkout. No `ssbh_write` dependency. The `gvs_tool.rs` header notice is unchanged.

## Deviations

- The CLI parser tests now live in the GVS library's `src/cli.rs`. Run `cargo test -p exvs_gvs --lib cli::tests` to compile `run` without linking the desktop app. The grouped executable belongs to the root app package. No second target directory is used.
- The test also calls replace-model, rejects a non-numeric param value, saves param row `1` column `0` as `99`, and writes final frame `12.5` on the synthetic Anim 2.0 clip. Required assertions were the other-member replace and the model-index `Err`. The extra calls use the same fixture. Write-motion does not open a v1.2 landlong file and does not reencode a v1.2 identity clip.

## Not done

The B10 audit phase is not started. This note is the implementation exit only.
