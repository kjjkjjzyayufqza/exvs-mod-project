# Process log: GVS playable unit repair in Over Boost

Plan: [`plan.md`](plan.md).

## 2026-12-07

### P0 inventory

- Existing port: JS pipeline in `E:\del\gundamv_All` (`folder_slice_test.js`,
  `compression.js`). Each GVS unit folder `OUT\<gvsId>` holds `MODEL`, `ANIME`,
  `MSC` (raw GVS `0.bin` / `1.bin` / `2.bin`, same MSC container as OB:
  magic `B2ACBCBA E6903201 0A21AF16`), `AMMO_HITBOX_INFO`, `ALEO`, `NUS3BANK`,
  `ms_ms_l` / `ms_vs_l` / `ms_vs_r`. Packed output: `OUT_RES` (3669 packs).
  Pack names per id: `newId.json`.
- The GVS ports run GVS scripts unchanged in OB.
- OB Throne Eins: `14019001`, MSC pack `0x8BB41EA3`
  (`E:\XB\mod\040msc\014gndm00_019theins_001`, byte-identical to
  `dplcache_release`). GVS port: `1014019001`, MSC pack `0x99284133`.
  GVS `2.bin` 224656 bytes / 892 scripts; OB `2.dscex` 243680 bytes / 967 scripts.
- 13 GVS units have a VSTG conversion in OB (table in the plan); 11 are GVS-only;
  99 have a different OB version.
- Decompiled pair: `E:\del\gundamv_All\msc_fix\work\gvs_14019001\` and
  `...\work\ob_14019001\` (`mscdec.py -c`).

### P1 images (done, deployed 2026-12-07 02:12)

Findings:

- `msVsL` / `msVsR` of every GVS port named packs built from GVS `ms_vs_s_*`
  (300x132). OB draws a 960x672 `R8G8B8A8Unorm` one-mip texture there
  (OB Gundam Mk-II `0x2F150640`). That is the broken loading-screen unit art.
- GVS's own `character_list` (`gvs_character_list.bin`, 132 rows of 0x150 bytes
  after the id list at 0x460) holds the full pictures: row +0x20 `ms_vs_l`,
  +0x10 `ms_vs_r` (620x344, 918832-byte archives), +0x80 / +0xE0 the small ones,
  +0xF4 `ms_ms_l`, +0x13C `ms_ms_s`. GVS has no per-pilot picture column.
- All pilot / LMB fields (`scP`, `vsPL..`, `lmbCutIn`, `lmbBoost`, costume slots)
  were 0 on every GVS row.

Changes (`msc_fix/tools/fix_list_images.py`, `build_vs_images.py`,
`deploy_packs.py`):

- 99 rows: machine art (`msVsL`, `msVsR`, `msIghR`, `msMsS`, `msMn`, `msCrs`,
  `msTracker`, `rnkML`) from the OB playable row of the same unit id.
- 24 rows without such an OB row: `msVsL` / `msVsR` packs rebuilt from the GVS
  620x344 art, scaled to 960 wide and centred on a transparent 960x672 canvas,
  packed under the hashes the rows already name (48 packs).
- 101 rows: pilot art (17 fields) from the OB row of the same pilot (same id
  first, then the first OB row whose normalised `pilotNameFull` matches).
- 22 pilots have no art in OB or GVS (Ramba Ral, Hayato, Gaia, Apoly, Fa x2,
  Mouar, Sarah, Cecily, Poe, Keith, Bernard Bunning, Johann, Sergei,
  Alejandro, Nigel, Kayra, Travis, Fred, Master, Eiger, Gerald): left at 0.
- `E:\XB\mod\012list\character_list` `.bin` / `.json` rewritten through
  `mbon_unit_model characterlist-add` (103 rows), backup
  `msc_fix\backup\20261207-021224-character_list`. Pack `0xDFD38C70` and the
  48 image packs deployed to `data\x64\mod` (backup
  `msc_fix\deploy_backup\20261207-021255`).

### P2 MSC difference study (done)

Tools (`E:\del\gundamv_All\msc_fix\tools`): `batch_decompile.py` (123 GVS units +
13 VSTG conversions, `mscdec.py -c`, one disassembly log per job: mscdec reads
function pointers back from its log, a shared `log.txt` mixed units),
`symbolize.py`, `msc_model.py`, `msc_pair_diff.py`, `library_census.py`,
`pair_split.py`, `global_map.py`, `lib_variance.py`, `ob_hook_defaults.py`,
`loo_check.py`.

Findings (Throne Eins GVS `14019001` vs VSTG OB `14019001`, 2.c):

- 885 of 892 GVS functions pair with an OB function; 661 are identical after
  renaming functions and globals.
- Library vs unit code (library = normalised body in >= 90 % of the 123 GVS /
  13 OB units): library pairs 780 (577 same, 203 changed), OB adds 81 library
  functions, drops 7 GVS ones. Unit code: 93 pairs, 78 unchanged, 15 changed
  (timings, motion rates, removed flags: balance work) and 1 new hook.
  So VSTG's conversion = swap the GVS script library for the OB library, keep
  the unit code. The OB library carries the OB burst / down / respawn rules.
- 0.c: 141 GVS / 145 OB functions, same pattern.
- 1.cscex is byte-identical in GVS and in every VSTG conversion.
- GVS library globals do not share indices between GVS units (unit globals can
  sit inside the library range), so globals are mapped per unit:
  U -> GVS Throne Eins -> OB Throne Eins (weighted votes, one-to-one, gaps
  filled by neighbour shift).
- mscdec leaves two 0.c pointer arguments as raw script offsets
  (`sys_1(0x10002, 0x1, hash, 0x2f58)` action entries,
  `sys_1(0x10001, 0, 0x1, 0x5f73)` thinker). Recompiling a changed script with
  such literals points them into other functions. `symbolize.py` maps each to
  the function starting at offset + 0x30 (2448 literals, 0 left).
- Systematic VSTG changes beyond the library (12/12 leave-one-out units):
  0.c controller reader gains reads `0x3a 0x3b 0x3c 0x3e 0x3f`; the action
  thinker condition `sys_0(0xc0004) && sys_0(0x6000e, 0x66ac58f4)` gains
  `&& sys_0(0xc0001) == 0` (139 GVS occurrences, all 13 OB units have it).
- 36 GVS units publish their own controller slots (`sys_1(0x10000, 0, 0x1xx,
  g)`) inside the library publish function; OB moves them into the hook the
  library calls through `global2` (OB Throne Eins `func_43`). Every other
  OB-only hook takes the body 7+ of 12 VSTG units agree on (empty).

### P3 MSC repair generator (done, 2026-12-07 02:40)

`gvs_msc_port.py <unit> <0|2> <out>`: emits every OB library function of the
reference; where U has the matching GVS function, U's own differences (hook
calls, unit data) are three-way merged in (base GVS Throne Eins, theirs OB
Throne Eins). U's body is not merged when it is a GVS library revision shared
by 3+ units (OB body taken whole). Unit functions are kept, renamed.

Leave-one-out against the 12 other VSTG conversions (`loo_check.py`):

| Script | Library functions differing from VSTG | Unit functions differing |
| --- | --- | --- |
| 0.c | 0 in 11 units, 1 in Pixy | 0 in 9 units (statement order 2, Pixy 3) |
| 2.c | 0 in 7 units, 1-2 in 4, 5 in Pixy | VSTG balance edits only |

GM Custom 0.c and 2.c come out identical to VSTG's script.

Build (`build_msc_packs.py`): 123 / 123 units, `msclang -i` (bytecode of a
decompiled OB script recompiles byte-identical except the script table order),
`check_msc_opaque_func_ptrs.py` clean, packed with the unit's existing MSC pack
tree and read back member by member. Output `msc_fix\out\msc_packs\`.
Remaining merge drops: Guntank 2 (VSTG drops the same), Burning / Master
Gundam 2 each (newer GVS library code with an OB equivalent).

### P5 param tables (done, 2026-12-07 03:20)

Layout comparison of the nine param tables (GVS port pack vs VSTG pack, 13 units;
field area = n hashes then n (entry offset, flags, kind) triplets):

| Table | GVS -> OB (all 13 units) |
| --- | --- |
| speedparam | 69 -> 74 fields, entry 284 -> 304: + ground step block `groundStepSpeedInitial` (0xF559DCF1), `...Delta` (0x8D0A9843), `...Terminal` (0x41DABEC5), two timers |
| characterparam | 183 -> 197 fields, entry 740 -> 796 |
| armsparam | 38 -> 48 fields (+14, -4): per-burst-mode charge scales, charge base frames, reload mode 5 |
| interactionid | 27 -> 31 fields, entry 108 -> 124 |
| bulletparam, grapparam, hitgroupiddef, chrsysparam, depiction | same layout (single-unit row edits only) |

The OB library reads the ground step block next to the air step block
(OB Throne Eins 2.c: airborne -> 0xC6157381 / 0x37D1D056 / 0x0E682BA8, else
0xF559DCF1 / 0x8D0A9843 / 0x41DABEC5). A GVS-layout speedparam has no ground
block, so the OB ground movement reads nothing: the likely owner of the long
ground get-up / step travel the user reported.

Rules learned from the 13 pairs (`param_rules.py`, `work/params/rules.json`):

- speedparam: ground step defaults 270 / -20 / 100 / 30 / 70 (10-14 of 17 rows);
  `boostAscentHorizontalSpeedDelta` +2, `boostAscentTurnTimeAngleScale` +1,
  `boostAscentHorizontalSpeedTerminal` +5 on every unit.
- characterparam: 21 fields set to one OB value on every unit, 3 value maps,
  9 OB-only fields copied from GVS fields, 24 fields retuned per unit (lock /
  durability bands).
- armsparam: GVS per-mode charge time (4 equal GVS-only fields) ->
  `chargeAccumulateDurationBaseFrame`; `chargeDecayDurationBaseFrame` <-
  `chargeDecayDurationDefaultFrame`; reload mode 5 <- mode 4; mode scales 1.0
  on charge weapons, else 0.
- interactionid: 2 new fields copy field 0x148C9D49, 2 default to 0.

Converter `convert_params.py` (writer `param_table.py`): OB Throne Eins layout,
the port's rows and string pool, label offsets moved with the pool. Value order:
VSTG's value for the 13 calibration units; const / map / copy rules; arms rules;
per-unit retuned fields from the OB unit of the same id (row 0, 99 units) else
the majority value; cost and durability keep the port's values. Read-back
checks rows, pool and decoded labels. 123 units converted;
`build_param_packs.py` rebuilt the 123 param packs (`out\param_packs\`).

### P4 first AI in-game run and a packing defect (2026-12-07 03:30)

- Throne Eins port `1014019001`, S burst, Side 7: crash at battle start
  (`player placed`, then access violation at `0x1405BC040`
  `CArmsController_ResetCharge` <- `CArmsParamManager_BindSlot` <- sys_4F case
  0xB `sub_1405DE3E0`). `sys_4F(0xB, slot, row)` looks the row id up among the
  arms controllers (+204); a miss gives index -1 and a pointer before the array.
- Cause: my param pack build. The GVS port packs store data file i at tree
  position i in `AMMO_HITBOX_INFO` order (grap, interaction, bullet, character,
  arms, speed, hitgroup, chrsys, depiction); `fhm2d_tool extract -t
  character_param` names data files by OB's data order (grap, depiction, chrsys,
  character, interaction, hitgroup, bullet, speed, arms). Writing the converted
  tables by extracted name put interactionid where the engine reads armsparam
  (and armsparam / speedparam into the depiction / chrsys places). The scripts
  were not the cause: the generated Throne Eins 2.c equals VSTG's except its 15
  balance-edited unit functions.
- Fix: `build_param_packs.py` maps tables by data index, checks every extracted
  member against the unit's source file of that index (123 / 123 pass) and reads
  the packed result back by index. Redeployed.
- Other runtime notes: in the background the game ran at about 7 fps
  (`CpuGovernor`), so menu presses need about 400 ms holds; the hook's last unit
  (`home_state.ini [home] LastUnit`) is a `characterUniqueId` (Throne Eins port
  456) and is read at start only, and `RememberLastUnit` was set to true in
  `config.ini` for these runs (`msc_fix/tools/boot_on_unit.py`).

### P4 AI in-game results (2026-12-07 03:40-04:45)

Run setup: Debug hook DLL, Side 7, training, CPU 3 stopped, EX gauge 100 %.

| Unit | Result |
| --- | --- |
| Throne Eins port 1014019001 (S burst) | loads, full `sweep` (36 inputs) without a crash, S burst activates (cut-in seen). Select page shows the RX-78-2 stand-in pilot picture (no Johann art in OB or GVS). |
| Mk-II Titans port 1002009001 (F burst) | still throws in `ModelDataSet_SetupNewFormat` at the material case (0x21, `sub_140114D60` fails); the pack being built is its own model pack `0xA5E936D3` (GAME-LOG pack order). Select page shows Kamille's picture (P1 works). |

Mk-II Titans model investigation (each line one game run, all still threw):

1. `EnableTransparency` true -> false on the body nust `pbr1a` (OB materials carry
   it only as false): falsified.
2. `String2` texture values (`'\x10'`) replaced by the twin nust material's string
   (3 maya weapon materials): falsified on its own.
3. 1 + 2 together: falsified.
4. Its assist 502009001 also carries `String2`; fixed with all 18 packs that
   carry `String2` or a `Type4` `Fresnel` (`fix_materials.py`, deployed): still threw.
5. The body maya `emiMtl` has 15 attributes (usual maya layout 20); adding the
   normal-map attributes: falsified, experiment pack rolled back.

Static checks that pass for this pack: every material texture name is linked
by a texture folder before the material (`audit_model_links.py`), texture
footer names equal the file names, group layout equals the Throne Eins pack.
The material builder fails either on a texture lookup or on
`sub_140288EC0` (material container parse); the next step is a runtime probe
of `sub_140114D60` (which material / which texture string) rather than more
data guesses.

Kept from this work: the 18 repaired model packs (`String2` / `Fresnel` fixes;
those values are invalid in any case: one byte `0x10` as a texture name, a
parameter kind no OB material has).

### P6 / P7 (2026-12-07 05:00)

- Projectiles: [`projectiles.md`](projectiles.md). 3824 port bullet rows; 42 rows
  (10 class ids, 15 units, including generic `101`) name classes OB's dispatcher
  lacks; VSTG kept every GVS class id in its 13 conversions; a full GVS-class port
  (GVS eboot dispatcher -> generated EXVS2-POC hook classes) is not done.
- Assist system: [`assist-system.md`](assist-system.md).

## State at the end of the 2026-12-07 night session

Deployed into `E:\OBHK0.3_v27\data\x64\mod` (plain `.fhm2d`; every replaced
file is in `E:\del\gundamv_All\msc_fix\deploy_backup\<stamp>\` with
`manifest.json`; `msc_fix\tools\restore_deploy.py <stamp folder>` undoes one
deploy):

| Packs | Count | Built by |
| --- | --- | --- |
| character_list `0xDFD38C70` | 1 | `fix_list_images.py` (E:\XB\mod list rows, backup in `msc_fix\backup\`) |
| loading pictures | 48 | `build_vs_images.py` |
| MSC (OB library) | 123 | `build_msc_packs.py` |
| param (OB layout, member order fixed) | 123 | `convert_params.py`, `build_param_packs.py` |
| model (corrupt material values) | 18 | `fix_materials.py` |

AI in-game evidence: Throne Eins, Sazabi and (after the 05:20 fix) Mk-II Titans
ports load and survive the full input sweep.
Config: `RememberLastUnit` and `home_state.ini LastUnit` were set for the runs
and put back to false / 0.

Open items, in order:

1. (solved 05:20, see below) Mk-II Titans model load.
2. GVS projectile classes OB lacks (10 ids + generic 101): GVS eboot dispatcher
   and generated hook classes.
3. 22 pilots without art in OB or GVS.
4. User in-game test of burst rules (S burst rapid fire), get-up distance and
   the per-unit special mechanics carried by the controller-slot hook (36 units).

### Mk-II Titans load crash solved (2026-12-07 05:20)

A Debug hook DLL probe on the material builder's texture lookup
(`sub_1401186E0` called from `sub_140114D60`) and on the MATL parser
(`sub_140288EC0`) logged the miss:

```text
material texture '002zgundm_009gnmk22_001_pbr1_ambientocclusion' is not in the
group's linked textures (sub_1401186E0 miss from 0x140114F1B)
```

That name came from my experiment 2/4 (String2 re-pointed to the twin nust
texture): a maya material only sees the texture folders placed before it in its
group. The original value (one byte `0x10`) misses the same way. Fix: drop every
`String2` attribute (and the `Type4` `Fresnel`) instead of re-pointing it
(`fix_materials.py`); a link audit of the 18 rebuilt packs that also checks path-less
strings finds no miss. Deployed; AI in-game run: Mk-II Titans 1002009001 loads and
the full input sweep runs without a crash.

The other material packs needing this were the 18 listed in
`out\model_packs\report.json` (playable: Corin Kapool 10005001, Banshee 15005001,
Jesta 15010001, Master 18003001, Mk-II Titans 2009001, G-Self 42001001, Mudrock
48001001; the rest are their assist / NPC ids). The extended audit over all 489
port model packs finds no other unlinked material texture.

### Changes outside the GVS folder

- Hook DLL (separate local project): an observe-only material probe. Its two natives
  are load-time only (`sub_1401186E0` has one caller, the material builder), so
  nothing runs per frame.
- Shared table: `E:\XB\mod\012list\character_list` (backup in `msc_fix\backup\`).

## 2026-12-07 06:00-07:40: second pass (stop-hook review: items 3, 4, 5 not proven)

### Crash while being hit: missing OB reaction motions (fixed, all 123 ports)

AI run: Throne Eins port, training CPU HARD, the CPU's attacks threw
`std::_Xout_of_range("invalid unordered_map<K, T> key")` in `sub_14067AF10`, called
from MSC `sys_47` sub-command 2 (play motion, handler `sub_14067B5F0`). The key is a
motion hash. The OB library the ports now run (P3) registers in motion table 7 a
reaction type GVS does not have: `global580 == 0xD4` plays keys `0x42..0x45` =
`001hito_000common_000common_001_45mdmg_weak_{gnd,air}_{fr,bk}`
(`0x1AD061C6 0x1AD70C02 0x0BDB5688 0x0BDC3B4C`), and its reaction `func_749` plays
the motion groups `0xCC9DEF5F` / `0xDD96D811` (`..._kakb12a_sht_{air,gnd}_fr`, a body
channel and two saber channels each). `motion_gaps.py`: all six are missing in
123 of 123 port packs. Every OB unit pack holds the same six, byte for byte
(checked on 6 units), so they are common data.

Fix: `add_common_motions.py` copies the six from OB Throne Eins's pack into every
port motion pack (sorted insert into the motion folder, rig check: the pack must
hold at least half of the reference's common humanoid motions, all 123 pass), packs
with the project packer, reads back the order and every motion's bytes. Deployed
(backup `deploy_backup\20261207-064623`). In game: the same run (Throne Eins port vs
CPU HARD, 5 minutes, HP 500 -> 210, knock-downs and blow-aways) without a crash.

### Projectiles (item 4)

- New diagnostic in the hook DLL: when
  `sub_14097E740` returns its default registration (`&unk_141FB1670`, the row spawns
  nothing) the log names the class id once per run. The dispatcher runs at spawn time,
  not at battle load.
- Sazabi port in game: the funnel classes 170020103 / 170020104 are dispatched and are
  OB classes (no classless line).
- Class 101: the OB units of the same id fire the same rows with 101 too, so the ports
  behave like OB there.
- Remapped to the OB class of the same weapon (`remap_bullet_classes.py`, param packs
  rebuilt and deployed, backup `deploy_backup\20261207-052902`):
  Gyan 10050103 -> 10050102 (the OB unit's own row), FA Gundam 460010103 -> 100 (the OB
  unit's own rows), Hizack AssistSp 20150101 -> 725182805 (OB's Hizack assist class of
  the same name), Alvaaron FangLaser 140240101 -> 1845052806 (OB Alvatore FangLaser),
  ReZEL DummyBalloon 150110101 -> 170070103 (OB Nightingale DummyBalloon), Zaku I
  Gerald ThrowSmoke 480020101 -> 180060104 (OB ThrowSmokeGrenade). The GVS class names
  come from the GVS eboot RTTI strings (CUSA08379 IDB).
- Left as they are: Methuss NotifyRepair 20120101 (6 rows): VSTG's own OB Methuss keeps
  the same id, which OB's exe lacks, so the port matches the official OB version;
  Rick Dias BinderThrow / BinderThrowShot 20110102 / 20110103 (3 rows): GVS-only weapons
  without an OB class or OB precedent. A native port needs the GVS classes' code: in the
  CUSA08379 IDB the data and vtable pointers are not relocated (a vtable's typeinfo slot
  and its function slots point into unrelated strings and Havok code), so the code cannot
  be read reliably from it.

### S burst (item 3), A/B in game

Same training setup (Side 7, CPU HARD, EX 100 %, S burst), 4 main-shot presses 1.2 s
apart (about 9 frames at the 7.8 fps the unattended machine runs): Throne Eins port and
OB Throne Eins (VSTG) both fire one shot (6 -> 5) without and with S burst active. The
port's burst behaviour equals the official OB version under this input; the burst data
of the port is VSTG's (calibration unit) and the burst code is the OB library.
Note: OB Throne Eins has 640 durability, the port 500 (P5 keeps the ports' GVS cost and
durability by design).

### Get-up travel (item 5), A/B in game

`trace_unit.py` sampled the 1P position for 300 s under CPU HARD attacks. Ground travel in
the 8 s after a long rest on the ground: OB Throne Eins 42.6 / 13.5 / 10.6 units; Throne
Eins port about 45 units (then the CPU's combo carried it further). Same order, no
oversized get-up seen. The CPU's hits mix into every episode, so this is coarse
evidence; the port's speed / character params are VSTG's values for this unit.

### Crash regression runs after the motion fix (CPU HARD, unattended, 7.8 fps)

| Port | Run | Result |
| --- | --- | --- |
| Throne Eins 1014019001 | 5 min of CPU attacks, S burst, rapid fire | no crash |
| Mk-II Titans 1002009001 | 5 min of CPU attacks | no crash, model renders |
| Rick Dias 1002011001 (no OB unit) | full input sweep under CPU attacks | no crash |
| Alvaaron, Methuss, Sazabi | full input sweep (CPU stopped) | no crash; no classless projectile id logged |

End state: test config restored (`[training] CpuLevel = 0`, `RememberLastUnit = false`,
`LastUnit = 0`, background mode); game stopped. New deploys this pass: 6 param packs
(`deploy_backup\20261207-052902`), 123 motion packs (`deploy_backup\20261207-064623`), and
the hook DLL's material probe and classless-projectile report.

Still open: Rick Dias binder classes (3 rows); 22 pilots without art in OB or GVS (RX-78-2
stand-in by rule; MBON's GUI data is a possible source); the ports keep GVS cost and
durability (OB Throne Eins 640, port 500).
