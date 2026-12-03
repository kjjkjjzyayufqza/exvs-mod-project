# In-game tests of converted effects

kjjkjjzyayufqza runs every in-game test; this file records what was delivered, what kjjkjjzyayufqza saw,
and what is known and unknown about the gap. State on 2026-10-19 (end of session 9).

## Current state in one paragraph

All 63 MB stages are in the game folder with fixed objects, and the 24 stages that have `eff`
lines carry their converted effects (184 EFFECT rows). Session 9 found and fixed the stage-port
bug that drew every object with the model of the kind before it (object pack alias header,
`docs/mbon-gvs/stage-port.md` 9.2c). kjjkjjzyayufqza's verdict after test 4: placements and effects
are mostly right now, about 70% overall; some effects and some placements are still slightly
off. Separately, effect appearance was rated about 10% like MB in test 2 and the converter's
visual rules have not changed since. B7 (`plan.md`) is open: loading passes, appearance and the
remaining placement details do not.

## Test map

MB African Desert: MB stage 305, FID 00023, OB pack `0x260A3F80`, stage list row 124 "MB 305 FID
00023" (`entryId` 2111950145, `fileName` 638205824 = `0x260A3F80`). Source stage FHM
`local-note/stage-batch-20261011/group/MB/sources/mb_00023_2c707a0d.fhm`; editing folder
`E:\XB\mod\001stage\group\MB\mb_african_desert`.

Placements (25 `eff` lines → 25 EFFECT rows, `INITIAL_SPAWN TRUE`, numbers copied unchanged):

| Effect id | Rows | Timing |
|---|---|---|
| `EFF_STAGE05_EXP_001` | 3 (`eff_battleEff01..03`, 350..550 units up) | once at frame 0 |
| `EFF_STAGE05_EXP_004_R780` | 13 (`eff_sand_ark*`, near the ark wrecks) | first at `dly` 130..720, then every 780 frames |
| `EFF_STAGE05_EXP_004_R480` | 9 (`eff_sand_*`) | first at `dly`, then every 480 frames |

`EFF_STAGE05_EXP_002` and `_003` are converted into `0/1` but no `eff` line places them (MB may
start them from `obj` programs, not traced).

## Test 1 — first delivery: boot crash

Delivered with `0x1587139A` (OB boot effect package + the shared pack). The game crashed about
one second after loading `0x1587139A`. Cause: `SubFileData` rows out of the reference packer's
type order wrote files past their type buffers in the loader; model files in name order. Fixed
in `format::fhm2d_pack_order`; details and checks in `converter-design.md` §9 ("Boot crash of
the first delivery and the fix").

## Test 2 — second delivery: effects play, likeness about 10%

Delivered 2026-10-19 to `E:\XB\mod` and `E:\OBHK0.3_v27\data\x64\mod`:

| Pack | MD5 | Content |
|---|---|---|
| `0x1587139A.fhm2d` | `553233e04891a634aa4650c48649e9a0` | vanilla boot effect package (1,041 files) + shared pack (61 textures, 50 models, 133 EFXBN) |
| `0x260A3F80.fhm2d` | `d9dd22aba7050fdd5a7b9358a2d6add4` | the stage + `0/1`: 6 EFXBN, 4 own textures, 1 own model; EFFECT rows above |

kjjkjjzyayufqza's result: the game boots, the stage loads, effects appear; they look about 10% like the
originals and seem random. Which aspects differ (shape, motion, size, colour, texture, timing,
position) is not broken down yet.

Rollback: delete both files from `E:\OBHK0.3_v27\data\x64\mod` (neither existed there before).

## Stage objects re-ported (2026-10-19, before test 3)

Separate from the effects: every MB / MBON stage port read the object table one entry early,
so each `obj` line drew the model of the kind before it (`docs/mbon-gvs/stage-port.md` 9.2c).
The African Desert editing folder now holds the fixed re-port of `0/0`; `0/1` and the 25 EFFECT
rows are unchanged (subtree and hashes compared). kjjkjjzyayufqza's first retest still ran the pre-fix
pack (packed 19:19, fix 20:34) and showed the old symptom: Archangel hulls in the map centre.

Delivered 2026-10-19 20:50 to `E:\XB\mod\001stage` and `E:\OBHK0.3_v27\data\x64\mod`:
`0x260A3F80.fhm2d` MD5 `a92e328d5fa0df4dff8bd7d34ca2cb2f` (`compression.js` from
`local-note/stage-effects-test/workspace-objfix-20261019`). Checks on the packed file: `ale_port
check` ok; 250 files, content identical to the workspace; folders base, info, `object_000..024`,
sky; placement 32 OBJECT + 25 EFFECT + 1 SKY; `0/1` subtree identical to test 2 (entries, hashes,
bytes). Test-2 pack (`d9dd22ab…`) backed up in `local-note/stage-effects-test/backup-20261019/before-objfix/`.

## Test 3 — objects fixed (2026-10-19)

kjjkjjzyayufqza: "looks good, about 80% right, but two tanks seem to be missing". Open TODO (kept on
purpose): not located yet. Static data has all eight cylinder tanks of MB and of the vanilla OB
remake `209stage209` (six `tank_l` at x −670 / −970, z 225 / −25 / −275; two small `tank01` /
`tank02` at (−350, −165) and (−350, −235)), with matching geometry, opaque materials, all
textures and no hiding program on the MB lines. Next: kjjkjjzyayufqza's location or screenshot of the
gap. Known remaining gaps of the stage port: animated objects frozen (Archangel `pid 4`,
fighters `pid 1`), breakables ported as one unbreakable model (OB uses before / after / break).

## Batch delivery: every other MB stage (2026-10-19)

All 62 other MB stages: objects re-ported (`docs/mbon-gvs/stage-port.md` 9.2c) and, for the 23
stages with `eff` lines, stage effects ported with the same `ale_port stage` inputs that
reproduce African Desert byte for byte (`--common local-note/olea-research/mb/packs/FABAA98C_base.fhm
--effect-names local-note/olea-research/mb/names/mb_effect_names_final.json`). Packed with the
project's Rust packer (`mbon_tool stage-port rehearse`; same tree, file table and content as
`compression.js` on African Desert, different compressed container), copied to
`E:\XB\mod\001stage` and the game mod folder. Work folder and per-stage results:
`local-note/stage-batch-20261011/objfix-20261019/` (`batch_check.json`, `prepare.json`,
`delivered.json`). Most effect rows: MB 363 FID 00068 (26), FID 00066 (23), FID 00067 (22),
MB 309 FID 00027 (18), MB 336 FID 00053 (10). If a Rust-packed stage fails to load, suspect the
compressed container first (memory: Rust packer history; scripts in
local-note/stage-batch-20261011/objfix-20261019/scripts).

Example check on the delivered game pack of MB 363 FID 00068 (`0x7412E1AF`): 18 / 18 OBJECT rows
match an MB `obj` line of the same kind and position; the dish antennas now read large > medium
> small (296 × 347 × 281, 212 × 271 × 209, 169 × 198 × 161) and `pos_tower` is the 78 × 517 × 78
tower (before the fix each drew the previous kind); 26 / 26 EFFECT rows match the `eff` lines by
id, position and delay (all `EFF_STAGE363_LIGHT_001`); `0/1` holds 4 EFXBN, 1 texture, 1 model.

## Test 4 — all MB stages (2026-10-19)

kjjkjjzyayufqza: placements and effects are both being fixed and are mostly right, about 70% overall; some
effects and some placements are still slightly off. No load failure reported for the Rust-packed
stages. Which spots are off is not listed yet.

## Open items after test 4

Facts measured over the 63 MB sources (1,577 `obj` lines, 184 `eff` lines); each is a candidate
for "slightly off", none is confirmed in game:

| Item | Size | State |
|---|---|---|
| Effect appearance | all 184 EFFECT rows | converter visual rules never compared with an MB render (test 2: ~10% alike); `plan.md` B8 |
| Rotation composition order | 23 multi-axis `obj` lines in 6 stages (a_baoa_qu, absolute_defense_line, african_desert, londenion, messiah, troya_station); 37 EFFECT rows carry a rotation | closed 2026-11-15: OB, MB and MBON all compose Rz·Ry·Rx (X first); the angles are copied unchanged, which is right (`stage-port.md` 5.6). Only the Scene Editor drew them in the wrong order (fixed) |
| `obj` scale dropped | 480 `obj` lines in 18 stages have scale ≠ 1 | closed 2026-11-15: MB ignores it as well (`0x6C7E10` obj branch), and OB ignores `VDK_SCALE_*` on OBJECT rows; dropping is faithful. EFFECT rows keep their scale (14 rows) |
| Object programs | 883 `obj` lines with `pid` ≠ 0 | 2026-11-15: every animated kind of the 60 MB / MBON stages that have one is ported (`docs/mbon-gvs/stage-port.md` 5.5a): pid 1 loops, pid 4 plays once, pid 5 ping-pongs, the EXTREME blocks take their battle-start pose; playing objects lose their collision (OB rule). Falling buildings (`pid 6`) and other break programs stay static with the breakables |
| Program-started effects | 80 `obj` lines name 22 effects in `pps` (break / program effects, e.g. `EFF_STAGE17_EXP_001` ×20) | 2026-11-15: MB posts them only from object programs on a break event (pid 2 / 3 when every hit part is destroyed; pid 6 on a part-break flag; pid 100 debris), never at load or on a timer (`research-log.md` session 15). They need the breakables port; placing them as EFFECT rows would be wrong |
| Breakables | every `dur ORDINARY` kind | one unbreakable model of the intact NUDs; OB uses before / after / break folders and `VDK_HITPOINT` |
| Two tanks missing (African Desert) | test 3 report | static data has all eight; location not given yet |

Next: kjjkjjzyayufqza's list of the wrong spots (stage, place, what looks wrong); then per item decide
converter fix, OB approximation or accepted loss. The 42 MBON stages still have the old object
bug and no effects.

## What is verified (static, on the packed files)

- Pack layout, tree and content byte-for-byte; vanilla part of `0x1587139A` unchanged.
- Every colour map, model and delete-effect hash of the 493 EFXBN is registered by a loaded
  pack; every EFFECT row names a registered effect; no hash collides with any of the 421 other
  OB effect packs.
- EFX table use within capacity in the worst battle case.
- Effect models: OB effect mesh layout, vanilla skeleton, numdlb names match the meshes.
- EFFECT rows equal the MB `eff` numbers; the stage port kept MB object coordinates, so the
  effects sit where MB places them relative to the terrain.
- Repeat variants fire at `TIME_OFFSET`, then once per period (OB emitter shader read).

## What is not verified

- That any converted effect looks like its MB original. The field map (`aleo-to-efxbn.md` §5,
  `converter-design.md` §5) was built from code and data reading only; no converted effect has
  been compared with an MB render, frame by frame or at all.
- MB runtime behaviour the converter assumes but never observed: e.g. how `dly` / `int` look in
  the running MB stage.

## Known losses in these effects (converter notes)

From `tmp/ale_port/stage/mb_african_desert/ale_port_manifest.json`:

| Effect | Blocks | Notes |
|---|---|---|
| `eff_stage05_exp_004` (and both variants, 22 of 25 placements) | 6 (+2 wrapper blocks) | elements 0..2: spawn shape is a **directed ring** — EFX has no directed ring, the direction curves are dropped; **ring height** 5 / 1 / 1 has no EFX field (flat ring); billboard depth offset `w1` = 1 has no EFX field |
| `eff_stage05_exp_001` (3 placements) | 4 | `w16 & 0x40` spawn-timer gate has no EFX field; ring height 250 flattened; near fade approximated; texture animation: cell keys not in grid order (EFX plays the grid in order), unequal cell hold frames {3, 27} (EFX uses the first) |
| `eff_stage05_exp_002` (not placed) | 10 | directed ring dropped, ring height 10 flattened, distance LOD 100 → preset 3, near fade approximated |
| `eff_stage05_exp_003` (not placed) | 12 | near fade approximated ×4 |

Texture sources: `eff_stage05_exp_001`, `hahen_001`, `hahen_011`, `sand_001` own (ported);
`eff_common_exp_001` and model `eff_common_hahen_001` from the shared pack; three MB common maps
swapped to their OB common copies, all with verdict "same art" in `mb_common_map.json`
(`eff_common_color_001` → `…_color_001` 256², `eff_common_smoke_001` → `…_smoke_001` 256²,
`eff_common_dust_002` → `…_dust_001`).

## Candidate causes (hypotheses, not checked)

Ranked by how many placements they touch:

1. **Spawn shape.** The dominant effect (22 placements) loses its directed-ring emission and ring
   height; the emission shape axis details are still open (`README.md` status board, "Emission
   shape"). A sand burst that should spray along a direction may spawn as a flat ring.
2. **Field semantics never checked visually**: frame → percent-of-life resampling to 16 keys,
   velocity ÷ converted scale, colour × 2 (× 2 again for `w76 & 0x8000`), size and pivot,
   billboard modes, blend states. One wrong rule changes every effect.
3. **Texture animation**: out-of-order cell keys and unequal hold frames (EXP_001).
4. **Texture swaps** (unlikely): the three swapped maps are same-art pairs; two are twice the MB
   size in OB, which matters only if a UV or cell rule reads pixel sizes.
5. **Repeat wrapper**: the variant's null particle (life 116) carries the tree; child emitter
   timing under it is assumed, not observed.

## What the next step needs

- kjjkjjzyayufqza's description of how the effects differ (or screenshots), and an MB reference of
  the same spots (MB video or emulator capture of African Desert).
- One effect at a time: `EFF_STAGE05_EXP_004` first (22 placements), compared element by
  element against its MB definition (`ale_port inspect`, `aleo-runtime.md`).
- Decide per finding whether it is a converter rule to fix, an OB limit to approximate
  differently, or a loss to accept (kjjkjjzyayufqza's direction: minimal-change port, mixed result
  accepted).

## Delivery 2026-11-04 (session 13 audit, awaiting kjjkjjzyayufqza's test)

Offline only, no game run. Delivered to `E:\XB\mod` / `E:\XB\mbon_test` and the game mod folder:

| Pack | MD5 | Content |
|---|---|---|
| all 155 stages (MB 63, MBON 42, Force 50) | per stage, 155 / 155 equal to the build | stage effects with UNORM textures and the fixed sphere / ring / box spawn shapes; MBON 17 stages now carry stage effects; base collision tagged by surface kind (water 0x8000, sand 0x6000); 111 material UV animations in 85 stages (MB texture scroll); additive alpha and NUD destination 3 fixed (`docs/mbon-gvs/stage-port.md` §12) |
| `0x1587139A.fhm2d` | `7948d55bca01c8bcddfdd79773fb8229` | boot common effect pack: MB shared pack and MBON common effects re-ported (346 textures, all UNORM) |
| `0x52146EC6.fhm2d` (Extreme Gundam Mk-II effects) | `35f3535dc41ec6ed22d07de106f4592b` | 107 spawn blocks merged, 24 textures UNORM, calibrations kept |
| `0xD6FF96C3.fhm2d` (Perfect Gundam effects) | `31e55d91d6074dd24abf8707e9ab550f` | 22 spawn blocks merged, 10 textures UNORM |

Backups: stages `local-note/stage-batch/work/backups/20261104-214131`, boot pack
`local-note/stage-effects-test/backup-20261104-deploy`, MB shared tree files
`local-note/stage-effects-test/backup-20261104-mbshared`, unit packs `<unit>/effect-fix-20261104/backup`.

What to look at: smoke / sand / dust spread over their volume instead of one bright point; colours
no longer washed out or over-bright; MBON stage effects present; water / smoke / cloud textures
scrolling (direction unverified); splashes on water surfaces; Mk-II sword dark smoke along the blade.

## Deliveries 2026-11-13 and 2026-11-15 (sessions 14 and 15, offline)

| Pack | MD5 | Content |
|---|---|---|
| 8 stages with a scaled `eff` line (MB / MBON Satellite Io, Africa Tower, A Baoa Qu, Absolute Defense Line) | per stage, equal to the build | world-space particles no longer carry EFX `0x200000`: the Io fire (scale 200) stays 275 × 175 units instead of filling the sky |
| `0x1587139A.fhm2d` | `b52dd5fef00aebeec9575b597b86a511` | the same rule for the MB shared and MBON common effects (1,050 blocks in 157 EFXBN, nothing else changed); Africa Tower's assist flashes (scale 50) keep their 25 / 10-unit size |

Backups: stages `local-note/stage-batch/work/backups/20261113-012017`, boot pack
`local-note/stage-effects-test/backup-20261115-deploy`, MB shared tree files
`local-note/stage-effects-test/backup-20261115-mbshared`.

What to look at: Satellite Io fires sized like the other stage fires; Africa Tower flashes small and
spread over the tower area; MBON unit weapons that call common effects with a scale (muzzles, hits)
now at MBON size.
