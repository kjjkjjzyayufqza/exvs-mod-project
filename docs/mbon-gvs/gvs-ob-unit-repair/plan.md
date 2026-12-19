# Plan: repair the GVS playable units running in Over Boost

Date: 2026-12-07. Scope: InRepoWork for kjjkjjzyayufqza, EXVS Mod Project.
Source game: Gundam Versus (GVS, PS4 CUSA08379). Target: Over Boost v27
(`E:\OBHK0.3_v27\vsac27_Release.exe`). No later revision is used.

Process log: [`process.md`](process.md).

## Status (2026-12-07 07:40)

| Phase | State |
| --- | --- |
| P0 inventory | done |
| P1 images | done, deployed (22 pilots have no art anywhere) |
| P2 MSC study | done |
| P3 MSC generator | done, 123 packs deployed |
| P4 crashes | fixed: param pack member order, corrupt material values (18 model packs), six OB reaction motions missing in every port motion pack (123 packs; crash when hit); Throne Eins, Sazabi, Mk-II Titans, Alvaaron, Methuss, Rick Dias ports load; Throne Eins port survives 5 min of CPU HARD |
| P5 param layout (get-up / ground step, burst fields) | done, 123 packs deployed |
| P6 projectiles | 6 GVS-only class ids remapped to the OB class of the same weapon (21 rows); 101 equals OB; Methuss NotifyRepair as in VSTG's OB version; Rick Dias binder (3 rows) open |
| P7 assist research | done (research only) |

Details and evidence: [`process.md`](process.md), [`projectiles.md`](projectiles.md),
[`assist-system.md`](assist-system.md).

## Goal

Every **playable** GVS unit that the existing JS pipeline ported into Over Boost
(entry ids `1000000000 + GVS id`, GVS id range `1001001..52001001`) must:

1. show pilot pictures, LMB burst cut-ins, the select-screen pilot picture and the
   loading-screen unit pictures;
2. load and play without the engine crashing (select -> load, during play, when
   shot down, on single moves);
3. run OB burst rules (OB F / S / E awakening behaviour, e.g. S burst rapid fire),
   using the VSTG conversion of GVS Gundam Throne Eins as the reference;
4. have working special projectiles (funnels and other unit classes);
5. match OB details such as the get-up (down recovery) distance;
6. and the GVS assist system is researched (not implemented).

NPC, boss, warship and assist-only ids (5xx / 6xx / 7xx and 1101+) are out of scope.

## Ground rules

- GVS resources live in `E:\del\gundamv_All` only. Nothing new is added to
  `E:\XB\mod`. The only `E:\XB\mod` files touched are the shared tables that
  already hold the GVS rows (`012list/character_list`), with a backup first.
- Tools and work files: `E:\del\gundamv_All\msc_fix\` (`tools/`, `work/`, `out/`).
  Research notes are written here in `docs/mbon-gvs/gvs-ob-unit-repair/`
  (GVS research is committed in this repo; never game files or dumps).
- Packs for the game go into `E:\OBHK0.3_v27\data\x64\mod` as plain `.fhm2d`;
  a same-id `.vgsht2` is moved aside into a backup folder first.
- MSC edits follow `docs/agent-index.md`: evidence gate, AI blocks are not used
  for whole-file generated scripts (generated output is recorded here instead),
  `check_msc_opaque_func_ptrs.py` on every generated `0.c` / `2.c`, legacy
  `msclang` compile as the build gate.
- Debug hook DLL only for game runs. Images: test one or two units only.

## Inventory (P0, done 2026-12-07)

| Group | Count | Meaning |
| --- | --- | --- |
| Playable GVS ports | 123 | `gvs_unit_info_report.json` category `playable` |
| OB ships a VSTG conversion of the same GVS unit (hidden row or no row) | 13 | 14019001 Throne Eins, 15010001 Jesta, 1016001 Guntank, 1017001 Dom, 2012001 Methuss, 2015001 Hizack, 4004001 Vigna Ghina, 10006001 Silver Sumo, 13006001 GM Cannon II, 13007001 GM Custom, 15011001 ReZEL, 43003001 Gusion Rebake, 45004001 Pixy |
| GVS-only (OB has no packs) | 11 | 1014001, 2009001, 2011001, 2017001, 8003001, 14023001, 14024001, 45001001, 47001001, 48001001, 48002001 |
| OB has its own (EXVS2) version of the unit id | 99 | the rest |

The 13 VSTG conversions are the calibration corpus: each is the same GVS unit in
GVS bytes and in VSTG's OB bytes. Throne Eins (GVS `14019001`, OB `14019001`,
GVS port `1014019001`) is the primary pair the user named.

## Phases

Each phase writes its findings into `process.md` and ends with an exit check.

### P1 Images (character_list presentation fields)

- Research: which `character_list` fields drive the pilot select picture (`scP`),
  VS loading pilot pictures (`vsPL` / `vsPR` and `C02..C04`), loading unit pictures
  (`msVsL` / `msVsR`), LMB (`lmbCutIn`, `lmbPilotClothing`, `lmbBoost`,
  `exPilotClothingLmbHash`), HUD / result pictures (`msIghR`, `msMsS`, `msMn`,
  `msCrs`, `msTracker`, `rnkML`), and what the GVS rows hold today.
- Rule: reuse an OB pilot pack set when OB ships the same pilot (same unit id
  first, then same pilot name); convert GVS art only for pilots OB lacks.
- Exit: every playable GVS row has non-zero picture fields whose packs exist in
  `dplcache_release` or `mod`; one or two units checked in game.

### P2 MSC difference study (Throne Eins + the other 12 pairs)

- Decompile GVS and OB scripts of all 13 pairs (`mscdec.py -c`).
- Match functions across each pair (normalised bodies, call graph), list the
  functions VSTG changed, added and removed; group the changes into rules:
  common library (burst / awakening, down / get-up, death, respawn), syscall
  differences, action table and param references.
- Exit: a rule list with the evidence pair count for each rule.

### P3 MSC repair generator

- Tool `msc_fix/tools/gvs_msc_port.py`: GVS `0/1/2` scripts -> OB-ruled scripts.
- Apply to all 123 playable units; for the 13 calibration units compare the
  generated script with VSTG's script (leave-one-out) as the quality gate.
- Static gates: legacy compile, `check_msc_opaque_func_ptrs.py`, decompile round
  trip, every action hash / motion hash referenced exists in the unit's packs.
- Exit: 123 MSC packs built under `msc_fix/out/`.

### P4 Crash triage

- Mk-II (Titans) `1002009001` crashes after select. Reproduce with the AI game
  test (Debug DLL), read the fault log / IDA, fix the owner (MSC, params, packs).
- Static audit for all units: missing packs, broken pack trees, references to
  missing motions / effects / camera clips / SE cues.

### P5 Get-up distance and other details

- Compare the down / get-up code and params of the 13 pairs; apply the OB rule.

### P6 Projectiles

- Inventory every bulletparam class id of the playable GVS units; mark the ids the
  OB dispatcher (`sub_14097E740`) does not know.
- For ids OB knows and whose logic matches, keep them; for missing classes,
  port the GVS eboot class into an EXVS2-POC hook class that extends the OB base
  class (funnels first). Record the GVS eboot anchors.
- Exit: list of classes ported, tested units.

### P7 Assist system research

- Document how GVS binds a free assist unit to a player unit, what data flows
  over the network, and what OB would need. No implementation.

### P8 Delivery

- Deploy packs, run one AI in-game pass on the reference units, write the
  hand-over table, then shut the PC down as the user asked.
