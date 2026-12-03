# 2026-10-19 — MB stage object index fix and stage effects for every MB stage

## Goal

kjjkjjzyayufqza: MB stages ported to OB place the wrong objects on complex maps (few-object maps look
fine). Find the cause, fix it, then put the stage effects into every MB stage and deliver packs
built with the project tools to `E:\XB\mod\001stage` and the game mod folder.

## Findings

- The OB side was right: `VDK_OBJECTNUMBER` is the content folder after `info` (base excluded,
  sky last). `sub_1405CCE10` passes number + 1 into a list whose slot 0 is the base model;
  vanilla `201stage201` before / after pairs agree.
- The bug was in the MB / MBON reader: the object pack (stage root entry 2) starts with an alias
  header (entry 0 = entry 1, size word 0), so `obj,<n>` names entry `n + 1`. The parser read
  entry 0 as kind 0, so every object drew the kind before it. Single-kind stages hid it.
  Evidence: 104 / 104 packs with objects have the header; with entries 1.. the highest index
  hits the last definition in 101 / 104; geometry (African Desert tanks, buildings, Archangel
  pieces; MBON Heliopolis `BFbuild`); the vanilla OB remake of African Desert (`209stage209`,
  `0xF81C7B12`) matches the fixed reading in 12 / 12 position-paired objects and has one
  Archangel (the old reading drew three, one at the map centre).
- Details: `docs/mbon-gvs/stage-port.md` 5.5 and 9.2c.

## Changes

- `src-tauri/crates/mbon/src/stage.rs`: `object_definition_nodes` (entries 1.., strict header
  check) + 3 unit tests (`cargo test -p exvs_mbon --lib stage::` 7 / 7).
- Docs: `docs/mbon-gvs/stage-port.md` (5.5, 5.6, 9.2a, 9.2c), `docs/olea-effect-research/`
  (`in-game-tests.md` tests 3 / 4 and open items, `README.md`, `plan.md` B7).
- Data (not in git): all 63 MB editing folders re-ported (`0/0` replaced after a dry run proved
  every non-object file and shared texture equal to the fixed re-port); stage effects for the 24
  stages with `eff` lines (184 EFFECT rows); packs built with `mbon_tool stage-port rehearse` (African
  Desert with `compression.js` before kjjkjjzyayufqza asked for the project packer), gated with
  `ale_port check` and a re-read, copied to both mod folders. Work folder, backups and scripts:
  `local-note/stage-batch-20261011/objfix-20261019/` (`scripts/`, `backup/`, `backup-packs/`,
  `batch_check.json`, `prepare.json`, `delivered.json`); African Desert backups in
  `local-note/stage-batch-20261011/backup-object-index-fix-20261019/` and
  `local-note/stage-effects-test/backup-20261019/before-objfix/`.
- Disk cleanup (kjjkjjzyayufqza's request): `src-tauri/target/debug/{deps,build,incremental,.fingerprint}`
  and large scratch build folders under `tmp/` removed (about 55 GB).

## Verification

- Static: per stage, OBJECT rows equal the MB `obj` lines under the fixed reading; packed folder
  order base / info / objects / sky; placement bytes equal the editing folder; effect-folder file
  count matches; `ale_port check` ok on structure and pack; 124 copies MD5-checked.
- In game (kjjkjjzyayufqza): test 3 African Desert about 80%, two tanks reported missing; test 4 all MB
  stages about 70%, some effects and placements slightly off.

## Remaining work

- kjjkjjzyayufqza's list of the wrong spots; candidates in `docs/olea-effect-research/in-game-tests.md`
  "Open items after test 4" (rotation order, dropped `obj` scale, object programs,
  program-started effects, breakables, effect appearance, the two tanks).
- The 42 MBON stages: same re-port (and MBON effects, `--profile mbon`) not done.
