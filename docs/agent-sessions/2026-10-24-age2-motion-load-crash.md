# AGE-2 phoenix motion archive loading crash

Scope: the author's OB27 AGE-2 mod, Harute `27006001` motion clips copied to
AGE-2 `33002001`. Only repair archive structure; retain all clip bytes, IDs,
model dependencies and MSC sources/binaries.

## Observed failure and evidence

- User reported a crash when entering battle. The latest session log is
  `E:/OBHK0.3_v27/EXVS2-debug-20261024-000923.log`, lines 6243–6247:
  pack `F315CA20`, then an access violation at 01:24:41 reading address `0x4`.
- The OB27 IDA database pins callers `0x1408EE259`, `0x140115FE1` and
  `0x1402335A0` to animation-group loading, NuAnimSource construction and the
  `NANM` header check respectively. This is E2 loader evidence, not proof of
  repaired gameplay.
- Both the source structure and the installed mod archive (packed 01:24:36)
  put the 28 new direct Items after an `EndMark(2)`. The first motion group
  declares 418 children but contains 390; the root declares 3 but contains 31.
- The vanilla archive has root count 3 and first-group count 390. All 710
  source payload files exist. The parsed JSON tree already describes the
  intended 418-child motion group; the flat tree is inconsistent with it.

## Single-variable repair and pre-registered test

H: prematurely closing the first motion group makes animation resources
invalid during battle loading. Splitting the end marker restores its ownership.

P: close only the last original move folder before the 28 Items, then close
the motion group after them. Root/group counts become 3/418. The packed tree
matches the source parsed tree and every payload reference remains intact.
The game should reach battle without the previous animation-load fault.

F: any directory-count mismatch, changed payload/reference or MSC fingerprint
invalidates the package. A repeat of the same battle-entry fault after loading
this exact installed package falsifies the proposed runtime fix.

The sole state owner changed is archive membership at load. ENTER, ACTIVE,
EXIT, INTERRUPT and RESPAWN/REINITIALIZE keep their existing MSC tables,
clip hashes, form state and body/model ownership. No script or motion payload
is edited, and no phase is claimed to have passed in game.

## Artifacts and status

Repair helper, before manifests/backups, staged archive and roundtrip output:
`tmp/fhm2d-extract/2026-10-24-age2-motion-tree/` (ignored; no game material in git).

Status: repaired, repacked with the existing debug `repack_fhm2d` example,
roundtrip-verified and installed at
`E:/OBHK0.3_v27/data/x64/mod/0xF315CA20.fhm2d`.

- All 710 extracted payload hashes match their source, and every Item resolves
  to its original payload after packing. The complete packed tree matches the
  fixed source tree, including IDs, kinds and directory counts of 3/418.
- MSC source and compiled-script fingerprints are unchanged.
- Installed SHA-256:
  `ed876ab67f69013725b2c95d4712b72d49af48e760d7d658fe87d4550fd78ef9`.
- Rollback files: `backup/001hito_033gndage_002gnage2_001_structure.json` and
  `backup/0xF315CA20.fhm2d` under the ignored artifact directory above.

Prevention: [check-fhm2d-structure](../check-fhm2d-structure.md), independent
read-only CLI `tools/check_fhm2d_structure.py`. The saved bad archive fails
`FOLDER_COUNT` twice and `MOTION_LAYOUT`; the fixed JSON and installed archive
pass. Regression tests use synthetic data, including the premature double
EndMark and an invalid count-only repair, so no game material enters git.

Runtime status: user-observed original failure; repaired package untested.
Do not label battle loading or phoenix playback E3 until the user retests.
