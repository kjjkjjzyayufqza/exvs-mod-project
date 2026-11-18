# Force Axis static FHM2D sample

User requested a Force map sample under `E:/XB/mod/001stage/group/FORCE`.
Work stays in the same-author EXVS Mod Project and its research workspace; OB only.

Added `src-tauri/legacy-bin/force_stage_sample.rs` and its feature-gated Cargo target.
The driver calls existing DAE/SSBH, DDS/Nutexb and stage extraction functions.
Packaging remains the existing `mbon_tool stage-port rehearse` workflow. Existing unrelated
Cargo changes were preserved.

Delivered `0x16F73C97.fhm2d`: 13,058,062 bytes, SHA256
`1970f205f6c75ff37231929ef960d921df2dea2352af6605c29b2bbefb85fe4c`.
Axis source geometry covers eight layers, 59 meshes, 60,192 vertices and 60,988
triangles; 56 source DDS textures become Nutexb without a new lossy compression pass.

Compatibility adaptations: expand shared COLLADA index offsets before the existing
reader; use a zero-byte joint table for the zero-bone stage; keep extracted control
metadata outside the payload tree; normalize the copied donor sky to the existing
stage audit policy. The Core DAE parser and format implementations were not changed.

Final semantic gate: `python tools/force_ob_sample.py verify` from
`E:/research/gvg_force_research`. It checks raw pack validation, reopens the actual
delivered archive, requires audit JSON valid=true/errors=[], and compares generated
geometry and texture hashes. PASS. The first gate incorrectly trusted audit exit0;
that report and failed artifacts remain in the research case and are superseded.

Debug build succeeded. Required `cargo check --lib --bins --features legacy-cli-tools`
passed before the final adapter adjustments, with two pre-existing warnings in
`hkt_tool to-obj`; later driver changes completed focused debug builds. No full suite.

This is a static prototype with experimental identity coordinates and simplified
materials. Donor collision/spawn/environment remain; collision is not aligned to Axis.
No OB runtime test or new stage registration. Canonical Chinese note and detailed logs:
`E:/research/gvg_force_research/docs/force-axis-fhm2d-sample.md` and
`E:/research/gvg_force_research/work/20261019-force-fhm2d/`.
