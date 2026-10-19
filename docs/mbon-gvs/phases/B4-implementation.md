# B4 implementation — motion authoring

Status: implementation exit. Key edits blocked. No product code changed.

Date: 2026-10-18.

## Exit

- Tests added: none. A rotate-key test would require the edit the research exit blocked.
- Command: not run against `model_bundle.rs`. That file was not edited. `cargo test -p exvs_gvs --offline --lib` is the B3 command and does not include the integration test `landlong_identity_rewrite_keeps_rotate_only_channels`.
- Behavior shipped: none. Key edits blocked. Visibility, CompensateScale, and compression-flag edits stay blocked. End-frame writes of existing v1.2 clips still call `patch_v12_end_frame` and do not call `to_anim`.
- Files changed:
  - `docs/mbon-gvs/phases/B4-research.md`
  - `docs/mbon-gvs/phases/B4-implementation.md`
- Deviations: none. `write_motion_clip` was not modified.
