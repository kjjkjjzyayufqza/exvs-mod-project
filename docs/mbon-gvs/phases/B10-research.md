# B10 research — CLI writes for the model bundle

Date: 2026-10-18. Package: B10. No product code in this note.

The exit below was already verified. This note records it. It does not reopen the write path.

## Questions

### 1. Do the four writers need the Tauri runtime?

No. The Tauri commands in `src-tauri/src/gvs/model_bundle.rs` are adapters. Each one reads its arguments and calls a library function:

| Command | Library function |
| --- | --- |
| `gvs_model_bundle_replace_model` | `exvs_gvs::model_bundle::replace_model_member` |
| `gvs_model_bundle_save_param` | `exvs_gvs::model_bundle::save_param_field` |
| `gvs_model_bundle_write_motion` | `exvs_gvs::model_bundle::write_motion_clip` |
| `gvs_model_bundle_replace_other` | `exvs_gvs::model_bundle::replace_other_member` |

Signatures in `src-tauri/crates/gvs/src/model_bundle.rs`:

- `replace_model_member(package_dir: &Path, index: usize, bytes: &[u8]) -> Result<Vec<u8>>`
- `save_param_field(package_dir: &Path, index: usize, row_id: u32, column: usize, value: &serde_json::Value) -> Result<Vec<u8>>`
- `write_motion_clip(package_dir: &Path, index: usize, final_frame_index: f32) -> Result<Vec<u8>>`
- `replace_other_member(package_dir: &Path, index: usize, bytes: &[u8]) -> Result<Vec<u8>>`

`model_bundle.rs` uses `std::fs`, the package manifest, `table`, and `ssbh_data` / `ssbh_lib`. It does not reference `tauri`. The CLI takes the same package directory and member index. Replace commands also take a source file (read in the binary, then passed as bytes). Save-param also takes row id, column, and one numeric value, passed as `serde_json::json!(number)`. Write-motion also takes the final frame as `f32`.

`replace_other_member` already returns `Err` when the index is not `MemberGroup::Other`. A model index fails inside that function. The binary must print that error and exit non-zero. It must not catch the error and continue.

### 2. Which stdout is stable for a script?

`gvs_tool::run` for `Command::ModelBundle` returns one JSON object. `main` wraps every success as `{ "tool", "provenance", "result" }` and prints that. The stable object is `result`.

Write commands use the same envelope. `result` is flat, matching the count keys already printed by `model-bundle`:

```json
{ "index": 0, "bytes": 0, "model": 1, "param": 1, "motion": 1, "other": 1 }
```

- `index` is the member that was written.
- `bytes` is the length of the `Vec<u8>` the library function returned (the member's new length), not the file contents.
- `model`, `param`, `motion`, and `other` come from a fresh `model_bundle::partition` after the write.

Errors stay on the existing `main` path: one JSON object on stderr (`tool`, `error`) and exit code 1. The `error` string is `Display` of the library `Error` (`invalid request: ...` for a group mismatch).

## Exit

- Decision: build. Four subcommands, no section C move.
- Reuse: call the four functions above. Do not reimplement `partition`, `patch_v12_end_frame`, `write_anim`, or `write_member`. Do not add `ssbh_write`. Do not edit the `ssbh_lib` git checkout.
- Subcommand names (clap): `model-bundle-replace-model`, `model-bundle-save-param`, `model-bundle-write-motion`, `model-bundle-replace-other`.
- CLI parser implementation: `src-tauri/crates/gvs/src/cli.rs`. Its focused parser tests run with `cargo test -p exvs_gvs --lib cli::tests`; the executable entry belongs to the root app package. Update this note and `B10-implementation.md` when the relevant tests change.
- Files that stay untouched: frontend, `GvsUnitModelEditor.tsx`, `session.ts`, i18n, `gvsMode.test.tsx`, `model_bundle.rs`, the Tauri adapter, the `ssbh` checkout.
- Invariants:
  - A write touches one member. The other groups stay byte-identical.
  - `replace-other` on a model index returns the library error and does not write.
  - Counts after a successful other-member replace on the one-folder synthetic package stay 1/1/1/1.
  - No real v1.2 landlong file is sent through `to_anim`. Motion coverage, if any, uses the synthetic Anim 2.0 clip the library fixture already writes (`major_version: 2`, `minor_version: 0`). Do not grow or reencode a v1.2 identity fixture.
  - Illegal numeric input errors. No silent fallback.
  - The existing `gvs_tool.rs` file-header notice stays as it is.
- First failing test: `model_bundle_cli_writes_one_member_and_rejects_other_on_model` in `gvs_tool.rs` (`#[cfg(test)]`, calls `run`). It builds the `ArchiveDraft` fixture from `groups_are_disjoint_and_edits_stay_inside_one_group` (type `0x0E` mesh, type `0x00` field table, type `0x11` synthetic Anim 2.0, type `0x00` other bytes), extracts it with `package::extract_package`, then:
  - `model-bundle` twice on the untouched package prints the same counts.
  - `model-bundle-replace-other` on the other index changes only that member, and `result` counts stay 1/1/1/1.
  - `model-bundle-replace-other` on the model index returns `Err`.
- Command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --lib cli::tests --offline model_bundle_cli_writes_one_member_and_rejects_other_on_model
```

`cargo test -p exvs_gvs --lib cli::tests` does not link `app.exe`. Do not run `cargo test -p app`. Do not build `--release`.
