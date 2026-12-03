# Perfect Gundam and Extreme Gundam Mk-II spawn regression

## Scope and finding

kjjkjjzyayufqza reported additional BD jet positions on both units and excessive spread around
Extreme Gundam Mk-II's forward special-shot effects after Claude session
`5a805034-6125-4a16-916e-00df455d9b6c`. kjjkjjzyayufqza explicitly reported map effects were fine.

That session ran `local-note/mbon-unit-port/tools/unit_effect_fix.py`, merging fresh spawn
geometry into calibrated unit EFXBN files. The sphere/ring merge guard used zero spawn length
and zero area type as evidence of an old layout; it did not establish that the unit needed
the geometry migration. Across the seven nozzle EFXBN files, 25 emitter blocks changed from
radius 0 to approximately 6.283185482 and area type 0 to 1. Other affected unit effects acquired
large spatial extents. Some new radius values resemble angles; the precise upstream ALE field
interpretation was not established here and the general converter was not changed.

The current deployed packages matched that session's recorded hashes. All 33 modified EFXBN
files matched its merged output byte for byte, establishing that a targeted restoration would
not remove subsequent EFX edits.

## Delivered repair

- Mk-II: restored 24 EFXBN files / 103 blocks from its original `effect-fix-20261104/backup/source`.
- Perfect Gundam: restored 9 EFXBN files / 22 blocks from its original equivalent backup.
- Preserved every other current source file, including all 34 texture format changes.
- Repacked and deployed only the two Effect packages to `E:/XB/mbon_test` and
  `E:/OBHK0.3_v27/data/x64/mod`; updated the corresponding editable sources under
  `E:/XB/mbon_test/source/006effect`.
- `unit_effect_fix.py` now preserves existing unit EFXBN files, reports
  `spawnMergeApplied=false`, and refuses to overwrite an existing work folder or its backups.

No map, Model, Param, MSC, DLL, or original game archive was changed. No game was operated.

| Unit | Effect package | SHA-256 |
|---|---|---|
| Mk-II | `0x52146EC6.fhm2d` | `e5f092c43c23c485bb3fe6c3b6dc3ec90284682519e7c692e4bcc3e1766e30ca` |
| Perfect Gundam | `0xD6FF96C3.fhm2d` | `1f4a00bf509d78e076c07dbecb0d502a03089447a4985f0c875d107d2644c29c` |

## Verification and rollback

Single semantic verification/deployment command:

`python -X utf8 tmp/exvs2-json/unit-spawn-regression-20261104/repair.py`

PASS: three regression tests; exact restoration of the 33 selected EFXBN files;
all other source bytes preserved; both packages extracted and their complete tree contents
matched (189 + 95 files); deployed package hashes matched the prepared outputs.

Evidence: `tmp/exvs2-json/unit-spawn-regression-20261104/run/verification.json`.
Pre-repair sources and both destination packages:
`tmp/exvs2-json/unit-spawn-regression-20261104/run/backup/{mk2,pg}`.
The original Claude-session backups remain untouched. The repair command refuses reuse of its
existing output directory, preventing accidental backup replacement.

Runtime remains unverified. kjjkjjzyayufqza's acceptance: reload the repaired resources, test ground/air BD
and release/restart on both units, then Mk-II forward special shot. Extra detached jets or
continued excessive surrounding spread falsify the expected restoration. Map visuals are outside
this repair and should retain their current behavior.
