# AGE-2 phoenix selects the registered body_px shell

Status: source/resource audit, compilation and deployment complete; runtime
model/animation test pending. OB27 only. User requests phoenix (third user-facing mode, internal form 4) to use
the existing px main body. This supersedes the earlier body_normal-only plan.

Use the already extracted resources under `E:/XB/mod`; do not run another
FHM2D extraction or reconvert the model/textures for this task.

## Current resource evidence

- Source shell `shell_033gndage_002gnage2_001.shl`: record 28 has model ID
  `0x58505831`, model_type 0, folder_index 17, unk1 0, slot_index 17,
  res_index 0. Model and helper lists each contain 18 entries.
- Resolving the current structure order puts six `body_px` model files in
  model folder 17 and `body_px.nuhlpb` in helper slot 17. All files exist.
- The px jnttbl retains all 84 normal-body joint hashes and adds 14 entries.
  Every inherited hash resolves to the same original bone name in the px skeleton.
  The existing common equipment's mount hashes and the four reset hashes
  `0x5/0x9/0x10/0x14` exist on px.
- The current game character archive `DDD3E2A3` already contains the matching
  px resources. Character and motion packages need no changes.
- SHL IDs are runtime map keys; a new main-body ID does not need a proprietary
  folder-name hash. Native evidence is in
  `docs/agent-sessions/unit-model-editor/shl-format-analysis.md` (loader
  `sub_14062A3E0`, main map `sub_1405E9580`). Do not claim `0x58505831` is the
  canonical name hash.

## Lifecycle and state ownership

| Phase | Owner and policy |
|---|---|
| ENTER | Keep `func_1182`'s mode-1 equipment/ammo setup, clear its old attachments, set `global20` to px and activate it with `sys_4B(0, global20)`, then set form 4 and reinstall phoenix locomotion/equipment |
| ACTIVE | `global20` is the active body key used by playback/effects. `func_891` must reset the active normal/px body's proven bone hashes, rather than an inactive body_normal instance |
| EXIT | Existing `func_1182/1183/1184/1185` clear parts, select the target body, update `global20`/form and restore the target motion table |
| INTERRUPT | `func_887` calls the same current-form equipment rebuild. Preserve its `global769 == 2` return-to-mode-2 behaviour when the current form-4 shell is px |
| RESPAWN/REINITIALIZE | `func_880` calls `func_1182`, so body/form/motion return to mode 1 |

Keep the existing input, motion IDs, resources, weapon parameters and phase
drivers. Change body selection once at phoenix ENTER; do not force it every
frame. Other hardcoded normal-body references were inventoried by function;
result setup `func_878` explicitly restores mode 1 first. Inherited attack
presentation remains part of the required runtime matrix.

## Pre-registered test

H: selecting the registered px main shell and keeping its active-body key
consistent makes phoenix display the authored px model with the current motions.

P: enter phoenix from mode 1 and mode 2, observe px with Harute hover idle;
move, guard and use the inherited weapons. Exit normally or via the existing
shared special-melee path, then verify each original target model. Hit/down
while retaining phoenix keeps px; the existing return transition and respawn
restore their original models.

F: missing/incorrect shell or helper, wrong attachment bone mapping, body and
`global20` disagreement, original-mode mutation, px persisting after a restore,
or a failing in-game transition falsifies this change.

## Artifacts and rollback

`tmp/fhm2d-extract/2026-10-24-age2-phoenix-body-px/` stores source inspections,
before manifests/backups, staged MSC scripts/package and verification records.
Compile with legacy `tools/msclang.py -i`, run the three MSC static gates,
inspect the compiled script directly, and check packed metadata. Respect the
user's source-only workflow: no additional archive extraction.

Runtime status: untested; no E3 model/animation claim from static checks.

## Completed change and verification

- Changed exactly three source functions: phoenix entry, `func_891` and
  `func_887`. No new function/global or per-frame body switch was added.
- Phoenix entry now runs the existing mode-1 setup, clears its old parts,
  selects `global20 = 0x58505831` with `sys_4B(0, global20)`, then installs
  form 4's motion/equipment and effects. The model uses the existing shell key.
- `func_891` resets its four proven normal/px mount bones on `global20`.
  `func_887` accepts px in form 4 for the existing `global769 == 2` return.
- The pre-edit legacy `msclang.py -i` output was byte-identical to the prior
  compiled script. The new script passes the AI-block, opaque-pointer and
  action-shape gates without warnings/errors. Direct compiled-script inspection
  confirms the exact entry ordering and both compatibility changes.
- Source comparison confirms every other function is unchanged, including
  locomotion `func_1212`, body restores `func_1182/1183/1184/1185` and respawn
  `func_880`. The ground-idle hover bindings from the preceding task remain.
- Repacked `53B845B2` using the existing debug packer and checked its metadata.
  Installed the new workspace `2.dscex` and game MSC archive, with backups.
  `0.bscex`, `1.cscex`, character `DDD3E2A3` and motion `F315CA20` retain their
  before-fingerprints. Verification after the user's clarification uses the
  existing mod resources and direct MSC inspection, with no further extraction.

Installed game MSC archive SHA-256:
`4265c418820e507fd7c004cd0a48cd6014d52bc2993e0923d8d04cc6d06eff62`.
Compiled `2.dscex` SHA-256:
`31af162802f31f81c23c90034eeeaad63930e42afaefe16f15233470828d7cc1`.
Rollback: `backup/2.c`, `backup/2.dscex`, `backup/0x53B845B2.fhm2d` under the
ignored task directory above.
