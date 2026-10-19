# B3 implementation — model and texture authoring

Status: implementation exit. Only the new footer nutexb shipped. Mesh import and the other formats stay view-only.

Date: 2026-10-18.

## Exit

- Tests added, in `nutexb.rs`:
  - `new_rgba8_classifies_as_nutexb_and_survives_a_package`
  - `new_from_rgba_rejects_argb8_and_a_blank_name`
  - `real_footer_nutexb_to_bytes_matches_the_file` (skips only when `emi_diffuse` is absent; the assertion is byte equality)
- Command: `cargo test -p exvs_gvs --offline --lib` from `E:\TAURI_PROJECT\src-tauri`.
- Pass count: 31 passed, 0 failed. One earlier run of the same command failed in `package::tests::b2_tree_edits_keep_bytes_and_block_unknown_hash` with Windows error 32 on `gvs_package.json.tmp`. That test is not in this package. The rerun passed, including the three tests above.
- Behavior shipped:
  - `Nutexb::new_from_rgba` builds a single-layer footer v1.2 file through `replace_from_rgba` and `to_bytes`. `unk2` is 4 and swizzle is 0. `Argb8`, a blank name, and a name containing NUL fail. `kinds::classify` reports `Nutexb`.
  - `package::add_file` with type id `0x0B` stores that file. `build_package_bytes` returns the same bytes, and `classify` still reports `Nutexb`.
  - No mesh, material, skeleton, helper, or dynamics edit. No OBJ import. No command and no frontend change.
- Files changed:
  - `src-tauri/crates/gvs/src/nutexb.rs`
  - `docs/mbon-gvs/phases/B3-research.md`
  - `docs/mbon-gvs/phases/B3-implementation.md`
- Deviations: the plan's command and `gvsApi` wrapper are not added. `commands.rs`, `gvs_tool.rs`, and the frontend are owned by other agents. The research exit already limited the crate change to `nutexb.rs`.
