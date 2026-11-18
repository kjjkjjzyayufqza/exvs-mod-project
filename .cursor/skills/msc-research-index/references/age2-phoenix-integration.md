# Motion and alternate-body integration lessons

**Evidence:** the 2026-10-24 battle-entry crash is observed; its package-layout
repair is verified statically. Phoenix calf-jet removal, skipped footstep
puffs, and common dust mode 9 on float idle were confirmed in game on
2026-10-24. Do not put the calf rows back.

## Copied clips and missing idle

- A valid `.nuanmb`, a matching ID, and a successful compiler do not prove that
  the runtime's motion group contains the Item. Validate the flat tree, parsed
  view and actual packed metadata. The AGE-2 crash was an early double close;
  [FHM2D skill](../../fhm2d-format/SKILL.md) owns that failure and checker.
- Distinguish source pool size from direct motion group children: AGE-2 had
  710 payload files and 418 children in its first action group. Don't repair
  an invalid hierarchy by substituting whichever count looks plausible.
- Inspect the reference's slot bindings, including ground `0`/`0x8`/`0x50`
  and air `1` when applicable. Harute points all four at one air hover clip;
  copying locomotion alone left AGE-2's grounded idle unchanged. Reuse an
  already copied byte-identical clip instead of creating another file.
- For this mod, stems are `phoenix_<stem>` with no unit prefix. Their CRC32 is
  the MSC numeric motion ID; `unk1` stores its four bytes little-endian, whereas
  compiled MSC operands use their VM encoding. Verify the actual target Item
  and payload; don't generalize this naming rule to all archives or to SHLL keys.
- Audit both motion groups and all restore functions. Binding form 4 in
  `func_1212` before `func_1182` resets the form would install the normal table;
  install after the final form write and restore destination tables on exit.

## Main body and equipment

The [body_px skill](../../exvs-unit-body-px-pack/SKILL.md) owns SHLL registration,
model/helper ordering, inherited joint mapping and equipment alias checks.
An existing collision-free SHLL model key can be selected without deriving a
folder-name hash. Custom PHX joint values are separately registered JNTT lookup
keys: verify the actual bone mapping, without calling them canonical name hashes.

For the shoulder exclusion, removing only the transform-time part did not cover
the source's later shared assembly and direct attack mounts. The implemented
source guard covers mounting, dependent effects and part playback, retains
detach cleanup, and preserves original forms. This is a static coverage finding,
not an additional reported in-game failure.

## Verification and scope

- Honor the supplied unpacked workspace. Prefer existing debug tools; don't
  regenerate models/textures or unpack a whole archive to verify metadata.
- Keep backups, inspect/edit requests, compiler outputs and proprietary evidence
  in ignored `tmp/`. Use `exvs2-json edit` for supported table formats.
- Validate the coupled pair before install: source/current compiled identity,
  original-row bytes, semantic tree plus Item payload hashes, resource existence,
  compiler/decompiler output, and the applicable MSC static gates. Payload hashes
  alone miss a correctly sized file referenced from the wrong folder.
- Nested `AI decision` annotations fail the checker. When extending an already
  annotated action, keep the new call inside its outer block; annotate new helper
  functions separately. A formatting gate failure is not an in-game negative.
- The author removed the phoenix calf verniers. Do not add those px rows back
  unless asked. The continuous hover ground dust is common dust mode 9, not a
  Harute-only effect file. See the vernier-dust reference.
- `PHX_arm_shoulder_L/R` were removed from the packed `body_px` mesh. The
  `wep_katanomal` shell was already skipped in form 4. Pod and shin meshes stay.
- Phoenix body clips carry a constant neck offset versus AGE-2 ground idle
  (`MUNE2` about 11 degrees). Do not fix it with `to_anim_v12_compressed`:
  that drops the explicit identity Rotate tracks on `GBL_RT`, `BASE`, and
  `CENTER_RT` and makes playback feel slow. Do not reapply
  `patch_age2_phoenix_neck`. Re-encoding `KUBI`/`ATAMA`, and a `MUNE2`-only
  edit, both left the head unable to track; restoring the backup did too,
  while other AGE-2 forms still track.
- 2026-10-24 neck splice is E3-. Copying paired AGE-2 `KUBI`/`ATAMA` Rotate
  buffers onto 24 phoenix clips made the head bob while moving and still did
  not lock onto the enemy at idle. All 29 `phoenix_*.nuanmb` were restored
  from `tmp/exvs2-json/age2-shoulder-neck/backup/motion`. Installed motion
  `0xF315CA20` SHA-256
  `BEE66D5132A317D4E0811F602A1D4A11AC021F7251CD6DDE2C16F346630BC758`.
  Do not run `nuanmb_splice_neck_rotate` and do not encode another neck curve.
- Phoenix entry follows Harute `func_1133`, Gabthley `func_1045`, and AGE-2
  flight `func_1185`: after `body_px` is selected, `sys_4A(0xb, 0xa)`,
  `func_104(0, 0, 0)`, `func_107(0, 0, 0)`, `global170 = 0`, and `func_1208()`.
  Form 4 writes `global152 = 0`. Author 2026-10-24: movement no longer bobs
  the head; idle still does not turn toward the locked enemy; the head still
  looks down.
- Phoenix idle head shell on `ATAMA` is E3-. Form 4 `func_892` / `func_896`
  parent `wep_head00` to jnttbl `0xE`. Author 2026-10-24: it did nothing for
  idle enemy lock. The watched neck is skinned to `KUBI`, parent of `ATAMA`.
  Form 0 has the same zero `ATAMA` skin and does lock, so the shell was not
  the missing piece. `tools/check_age2_phoenix_idle_aim.py` can still pass;
  that pass is not E3. Do not mount another shell for this symptom.
  Record: `docs/agent-sessions/2026-10-24-age2-phoenix-idle-aim.md`.
- Publishing field `0x17` as 0 while script `global143` stays 4 is E3-.
  `0.c` and `2.c` were compiled and packed. The installed
  `0x53B845B2` inner `0.bscex` / `2.dscex` match those compiler outputs.
  Author: the head is unchanged and still does not lock onto the enemy.
  Registry N4. Do not repeat that publish as the cure.
- Pending in-game: `phoenix_start_hover_vernier` writes
  `sys_47(0x10, body_px, 0x4, 0, 0, -0x456, 0)`. That is -11.1 degrees on
  `MUNE2`, the idle delta versus AGE-2 ground idle, degrees times 100.
  `phoenix_stop_hover_vernier` clears it. Motion clips stay the restored
  backup. MSC `0x53B845B2` SHA-256
  `FFA406352B06BD8EACF5E655C2125A290C9DBF06944DC4A6E58A2C7665F4E3AF`.
- Stage both packs and verify what changed from the installed baseline. Atomic
  per-file writes protect each output; preserve rollback copies and report that
  runtime testing is still pending. Do not change deferred funnel resources
  while fixing an unrelated pack. The recorded final weapon target is
  [the AGE-2 outline](../../../../docs/msc-research/units/33002001-age-2/README.md);
  it is author intent, not the current script, and it is not permission to
  implement firing during another task.

## Mounted funnels, later authorized stage

- Reuse one model/helper with fourteen SHLL keys; preserve all older records.
- Mount after shared equipment reconstruction, gated by form and active body.
  Audit all full clears and bypass callers, then use native exit cleanup.
- The third `sys_4B(2,...)` argument is the **parent's** joint key; verify it in
  JNTT and verify the attach action Item in the actual motion group.
- Rest position alone is insufficient. Locator parenting must follow the mesh's
  animation owner. Reparent with world bind pose preserved and verify an arm
  rotation keeps each locator fixed relative to its pod.
- Check matching clip bone names and inverse-bind mesh scale/axes. A dedicated
  static part clip adds the motion pack to the deployment boundary.
- No new globals, callbacks, ammo or projectile state are needed for mounting.

Owner: [funnel record](../../../../docs/agent-sessions/2026-10-24-age2-phoenix-funnels.md).

The owning unit is [AGE-2](../../../../docs/msc-research/units/33002001-age-2/README.md).
Detailed case records:
[crash](../../../../docs/agent-sessions/2026-10-24-age2-motion-load-crash.md),
[idle](../../../../docs/agent-sessions/2026-10-24-age2-phoenix-ground-idle.md),
[body](../../../../docs/agent-sessions/2026-10-24-age2-phoenix-body-px.md),
[shoulders](../../../../docs/agent-sessions/2026-10-24-age2-phoenix-no-katanomal.md),
[vernier and dust](../../../../docs/agent-sessions/2026-10-24-age2-phoenix-vernier-dust.md).
