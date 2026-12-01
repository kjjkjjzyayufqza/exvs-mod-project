# Result performances of every OB unit: corpus survey (win / lose / result C)

**Date:** 2026-11-28
**Kind:** data mining - corpus-wide static survey of the vanilla OB unit scripts and Motion packs
**Status:** structure E2 (one shape across many vanilla scripts); per-unit rules and ticks E1 (read from
each unit's own `2.c`); no in-game run (no E3). The selector timing, result C and every "which variant
plays" statement are predictions from code until watched in game.
**Scope:** OB v27 (`vsac27_Release`) vanilla scripts and packs only.

**Related:**

- Single-unit precedent, lifecycle table and failed paths: [wing-zero-rebellion-victory-pose](./wing-zero-rebellion-victory-pose.md)
- Result cameras and clip catalog: [wing-zero-rebellion-victory-camera](./wing-zero-rebellion-victory-camera.md), [camera-clip-bst-loader](./camera-clip-bst-loader.md), [camera-table-field-names](./camera-table-field-names.md)
- SE vs pilot voice: [sys58-pilot-voice-vs-se](./sys58-pilot-voice-vs-se.md)
- Negatives: [msc-falsified-negatives-registry](./msc-falsified-negatives-registry.md) (A4 private result hash, H4 / E12 victory height)
- Local only (not in git): modding sub-skill `local-note/skills/ob-unit-mod-result/SKILL.md`, survey tool
  `local-note/skills/ob-unit-mod-script/tools/winlose_survey.py`, generated report
  `local-note/winlose-survey/winlose_survey.md` (+ `.json`, `motion_names.json`)

---

## 0. Question

What does each OB unit play when a battle ends (win pose, lose pose, the third "result C" pose), how
many variants does it have, what decides which variant plays (the user's examples: shot win, melee
win, awakening win), and what goes into one performance (motions, cameras, SE, voice, bullets, effects,
models)? The answer feeds the unit modding checklist (rows RES-01..14).

## 1. Corpus and inputs

| Input | Identity | Use |
|---|---|---|
| Unit scripts | `local-note/mbon-unit-port/ob-msc/<unit id>/2.c` + `2.mscdec.log`: 596 scripts decompiled from the vanilla Msc packs | everything script-side |
| Unit names | `tools/ob_unit.json` (`mscFileName`, `animeFileName`) joined with `E:\XB\mod\040msc\<resource>_structure.json` `HashName` | resource names in tables |
| Camera catalog | `tmp/camera-winlose/ob_winlose_packs.tsv` (1166 `02winlose` clip packs) | clip existence |
| Motion packs | `E:\OBHK0.3_v27\data\x64\dplcache_release\0x<anime>.fhm2d`, extracted one at a time with Debug `src-tauri/target/debug/fhm2d_tool.exe extract --type motion --layout flat` into `tmp/fhm2d-extract/winlose-motions/` and removed after reading | clip names |

Run 2026-11-28: 35 s with motion extraction (253 packs), 7 s with the cached names.

## 2. Method

1. **Functions.** Split every `2.c` at `void|int|float func_N(...)` heads. Track the header chain of
   every statement (`if / else if / else / while / switch / case`, both brace styles: `{` on its own
   line and `switch(arg0) {`).
2. **Result bindings.** Calls `X(hash, func)` and `X(hash, func, slot)` for the four result hashes.
   Function pointers printed as numbers are resolved through `2.mscdec.log`: pointer literal = logged
   function offset - 0x30 (Acguy 1003001: `0x181d6` = `func_480` at 98822, `0x18292` = `func_482`,
   `0x18696` = `func_486`; all three differ by 48).
3. **Selector.** Short functions holding `return sys_0(0xb0004, 0x1);` (reader) or
   `sys_1(0xb0004, 0x1, arg0)` (setter), closed over short wrappers that forward `arg0` (guards). Every
   other call of a setter / guard and every direct `sys_1(0xb0004, 0x1, x)` is a write; the rule of a
   unit = its conditional writes in source order (unconditional constant writes are resets).
4. **Drivers.** The globals / queries the rule reads: `global23` awakening, `global170` / `global171`
   stance, `global143` form, `sys_0(0x500000, n)` child counters, `sys_0(0xd0001 / 0xd000b, n)` assist;
   anything else is unit-specific.
5. **Ticks and motions.** `sys_1(0x10001, 0x2, 0x34 / 0x35 / 0x36, tick)` and
   `sys_1(0x10001, 0x3 / 0x4, 0x4e / 0x4f / 0x50, hash)` with their condition chains; slot cleared by
   value 0 is ignored.
6. **What a tick plays.** Patterns in the tick body and its direct callees (callees over 200 lines are
   dispatchers and are skipped): `sys_53(0x4, clip)`, `sys_58(0/1/3/4/6, cue)`, `sys_58(0x9, id)`,
   `sys_4F(0, slot, row)`, `sys_4A(0, effect, ...)`, `sys_4B(0x2, model, ...)`, `sys_4B(0x3)`,
   `X(global20, hash)` with a 6-8 digit hash (extra clip on the active shell), `sys_47(0x12, ...)`,
   `sys_52`, `global170 = n`.
7. **Motion names.** For each motion hash: the FHM2D `unk1` (little endian) of an Item, or of a Folder
   whose first Item is the body track; the extracted structure carries the clip name. The prefix
   `001hito_<series>_<unit>_<form>_` is dropped.
8. **Unreachable variants.** For units whose writes are all constants: tick branch values
   (`SEL == n`) that no write produces (0 counts as the start value).

Cross-checks run on the whole corpus: `sys_4F(0x14, 0x1)` followed by `global23 = 0x1` (the burst
start) in 595 / 596 scripts; `sys_0(0x10001, 0x3 + global170, ...)` (stance table read) in 503;
`global143 = 0x1` written in 169. RX-78-2 was also read by hand (section 4).

## 3. Findings

### F1. The chain is one shape in every script (E2)

| Step | Shape | Count |
|---|---|---|
| Native result | `sys_0(0xb0001)`: 1 result C, 2 win, 3 lose, 4..8 retreat / explode | `0.c func_92` (Rebellion note) |
| Action hashes | win `0xF32AA1BA` (row 0x24), lose `0x900AB393` (0x25), result C `0x27786A84` (0x28), retreat `0x676ACA0B` (0x20) | 596 / 596 bind win, lose, result C; 443 bind retreat |
| Binding form | `func_241(hash, enter)` and `func_2(hash, enter, slot)` | win: both forms 190, `func_2` only 406; numeric pointers in 2 scripts |
| Win enter | `func_480`: `func_167(0x4000000)`, `sys_4A(0x2e,0,0,0)`, `sys_53(0x4, 0x8ca6cc45, 0x11170)`, `func_356(0x20)`, `func_69(0x34)`, `callFunc3(func_481)` | named `func_480` in 518 scripts |
| Lose enter | same with `0x8000000`, `sys_53(0x4, 0x3b3a60ac, 0x11170)`, slot `0x35` | ENTER clips identical in all 253 units with own ticks |
| Loop | `func_32(0)`, `func_72()` -> slot tick every frame | |
| Ticks | `sys_1(0x10001, 0x2, 0x34 / 0x35 / 0x36, tick)` per selector branch, in a function reached only from the script start `main -> func_1` (RX-78-2 `func_1059 <- func_1057 <- func_885 <- func_1`; AGE-2 `func_1211 <- func_1209 <- func_880 <- func_1`); see F3 | 253 units bind; 225 only on the start path |
| Motions | first tick frame `func_74(0x4e / 0x4f / 0x50)` -> `sys_0(0x10001, 0x3 + global170, slot)`; table 3 and table 4 both written per branch | 253 units |

### F2. 253 units have their own result performance, 343 have none (E2)

343 scripts register no slot 0x34 / 0x35 tick and no 0x4E / 0x4F motion; their `func_2` copies the
slot 1 tick into the empty result slots (`var4 = sys_0(0x10001, 0x2, 0x1)`). They are CPU-only units,
assists / strikers (5xx / 6xx / 7xx ids) and mission units (list at the end of the local report).

### F3. The selector is written every frame and frozen by the result phase (E2 shape, E0 timing)

- Key `0xB0004 / 1`. Writer: a unit function called from the per-frame `func_4` (RX-78-2:
  `func_4 -> func_886 -> func_1048`).
- 249 of 253 units write through the guard `!sys_0(0x400000, 5..8)` (247 as `!a && !b && !c && !d`,
  2 as `!(a || b || c || d)`); RX-78-2 also has a second setter gated by `sys_0(0x400000, 0x2) == 1`.
- Prediction (E0): the variant reflects the state on the last frame before the result phase.
- The tick is chosen when the slot 0x34 binding runs, and in 225 of 253 scripts that binding is
  reachable only from `main -> func_1`, the script start (E2, call graph of the decompiled corpus,
  2026-11-28). The selector is native storage (`sys_1 / sys_0(0xB0004, 1)`), the drivers are script
  globals. An awakening win (`global23`) can only be bound if the start path runs again after the last
  battle frame, so the result most likely restarts the unit script (E1 inference, not seen in game).
  Consequence for mods: a variant's tick must build its own form and loadout on its first frame, as
  AGE-2 `func_877` calls the mode 2 setup `func_1183` and the Phoenix win (§4.1) builds form 4.

### F4. What decides the variant (E2 for the globals, E1 per unit)

| Driver | Meaning (evidence) | Units |
|---|---|---|
| `global23` | awakening active: set to 1 right after `sys_4F(0x14, 0x1)` at the burst start (595 / 596); RX-78-2 clears it at the burst end together with `sys_52(0x1)` and `sys_4F(0x14, 0)` | 142 |
| `global143` | form / alternate shell mode (role map; written to 1 in 169 scripts) | 59 |
| `global170` / `global171` | stance: picks table 3 / 4 (503 scripts read `0x3 + global170`) and the loadout; RX-78-2 `func_894`: 0 = rifle in hand + shield + saber on the back, 1 = beam saber in hand with blade effect `0xe5e9618e`. `global171` is a second unit flag of the same family, meaning per unit | 57 |
| `sys_0(0x500000, n) > 0` | child counters (funnels / bits / children out; `S+0x240+4n`, FAUC note) | 31 |
| `sys_0(0xd0001, n) && !sys_0(0xd000b, n)` | assist ready (striker notes) | 15 |
| `global7xx` / `global9xx` / unit functions | unit-specific state (GP02 `global772 / 773`, Exia `global772`, Impulse `func_1191()`) | 77 |
| none | the selector is never written: only branch 0 can play | 4 |

So "shot win / melee win" is the stance driver, "awakening win" is `global23`, and units add form,
funnels-out and assist variants on top.

Most common rules (units, first example): `if (global23 != 0) -> 1 ; else -> 0` (38, 10001001
`010turnag_001turnag_001`); `if (global170 == 1) -> 1 ; else -> 0` (8, 1009001
`001gundam_009hmzk2r_001`); `if (global23 != 0) -> 2 ; else if (global170 == 0) -> 1 ; else -> 0`
(5, 1002001 `001gundam_002chrgel_001`); `if (global171 == 1) -> 1 ; else -> 0` (4, 12002001
`012pocket_002zak2fz_001`); `if (global143 == 1) -> 1 ; else -> 0` (4, 2016001
`002zgundm_016boundd_001`). Every other rule is shared by 3 units or fewer.

### F5. Variant counts (E1 per unit)

| Win ticks per unit | 1 | 2 | 3 | 4 | 5 | 6 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|
| Units | 2 | 108 | 91 | 36 | 7 | 5 | 2 | 2 |

Lose: 239 units one tick, 12 two, 2 three (multi-lose units: 1004001, 1008001, 12001001, 14001001,
14002001, 14007001, 15002001, 15009001, 22002001, 31002001, 33003001, 53004001, 56001001, 58001001).

### F6. Unreachable win variants (E1 static; native writes unknown, E0)

15 units register a win tick on a selector value their script never writes:

| Unit | Values never written |
|---|---|
| 14002001 014gndm00_002oogndm_001 | 3, 4 |
| 14007001 014gndm00_007rebons_001 | 2, 5 |
| 15003001 015gndmuc_003sinanj_001 | 2 |
| 17002001 017gyakch_002sazabi_001 | 2 |
| 18001001 018ggundm_001godgnd_001 | 2 |
| 26001001 026gnbelt_001hingnd_001 | 3, 4 |
| 29001001 029sstarg_001stnoir_001 | 2 |
| 30001001 030gsenti_001exsgun_001 | 2 |
| 33002001 033gndage_002gnage2_001 | 1 |
| 33004001 033gndage_004gagefx_001 | 3 |
| 4001001 004gunf91_001gunf91_001 | 3 |
| 5004001 005vgundm_004vgundm_001 | 1 |
| 59002001 059nextgn_002nextgx_001 | 4, 5, 6, 7, 8 |
| 59003001 059nextgn_003nextgv_001 | 3, 4, 5, 6, 7 |
| 59004001 059nextgn_004nextgs_001 | 4, 6 |

Either the engine writes these values (the Rebellion note left that open) or they are dead branches.

### F7. What one tick plays (E1 per tick, counted over 746 win / 282 lose / 244 result C ticks)

| Item | Call | Win | Lose | Result C |
|---|---|---|---|---|
| Camera clip | `sys_53(0x4, clip)` | 739 | 281 | 1 |
| Unit SE | `sys_58(0/1/3/4/6, cue)` | 645 | 139 | 0 |
| Pilot voice | `sys_58(0x9, situation)` | 10 | 6 | 0 |
| Bullet row fired | `sys_4F(0, slot, row)` | 118 (82 units) | 15 | 0 |
| Effect | `sys_4A(0, effect, ...)` | 405 | 161 | 1 |
| Model attached | `sys_4B(0x2, ...)` | 306 | 77 | 2 |
| Extra clip on the active shell | `X(global20, hash)` | 55 | 4 | 0 |
| Bone scale | `sys_47(0x12, ...)` | 231 | 95 | 3 |
| Stance write | `global170 = n` | 192 | 64 | 8 |
| EX cut-in | `sys_52` | 0 | 0 | 0 |

- Every camera clip named by a result function is in the `02winlose` catalog (0 missing).
- Pilot voice situations in result ticks: `0x61e3d0b1` (win 3, lose 1), `0x47d383b8` (win 2, lose 1),
  `0x3dc9b3e4` (win 2), `0x892157f` (lose 2, win 1), `0x2ea24676`, `0xdedad202` (1 each side).
  Pilot voice at the result, if the game plays any, does not come from most unit scripts.

### F8. Result motions (E2 naming, from the vanilla Motion packs)

One count per unit and clip, first name token with digits as `#`:

- win: `winbgn#` 474, `#winbgn#` 101, `winpose#` 44, `#winpose#` 10, `winloop#` 3, unit names
  (`#hildolfr`, `#raidtrans`, `...TR` transform clips);
- lose: `losepose#` 121, `losebgn#` 98, `loseloop#` 9, `losebgn` 9, `#losepose#` 8;
- result C: `kamae` 269 (+ `#kamae`, `kamaemt`, `kamae#bgn`).

Name = `<nn?><clip><nn>_<stance>_<gnd|air>_<dir>`. Stance token over all win table rows: `sht` 1001,
`stk` 185, unit modes (`ntd`, `swd`, `bra`, `zgk`, ...). 191 units have an `_air_` win clip.

### F9. Result C is the ready stance (E2 clip names, E0 trigger)

Result C ticks almost never play anything: 269 units put a `kamae` clip in slot 0x50 and the tick
restores the default loadout (RX-78-2 `func_884`: detach all, rifle / shield / saber back,
`func_74(0x50)`). Which match end produces `sys_0(0xb0001) == 1` is not proven.

### F10. Toolchain notes (E2)

- Two scripts print result function pointers as numbers (`func_2(0xf32aa1ba, 0x181d6, 0x34)`); the
  pointer is the logged function offset minus 0x30.
- Some scripts print `switch(arg0) {` on one line; brace tracking must accept a trailing `{` and a
  leading `}`.
- `ob_unit.json` hashes drop leading zeros (`0x6044d2` -> pack `0x006044D2.fhm2d`).
- The vanilla Motion packs in `dplcache_release` are encrypted; read names through `fhm2d_tool extract`.

### F11. How 0.c turns the result code into the result action (E2, 596 / 596 0.c)

- At its start (`func_92`) 0.c reads `sys_0(0xb0001)` once and stores one row of its own action table
  into a request global: `globalN = sys_0(0x10000, 0x1, 0x28)` (1, result C), `0x24` (2, win), `0x25`
  (3, lose), `0x20` (4..8, retreat). The per-frame `func_8` moves a nonzero request into the action it
  publishes (`sys_1(0x10000, 0, 0x10, ...)`) while its row 0x37 flag reads 0, then clears it.
- The shape is the same in every 0.c, but N differs: 57 (504 scripts), 58 (52), 59 (23), 60 (7), 61 (7),
  64 (2), 63 (1). In the compiled 0.bscex the three statements are big-endian `pushInt 0x10000` / push 1 /
  push row / `sys` (3 arguments, id 0) / `setVar` (scope 1 = global, u16 N): exactly one statement per
  row in all 596 files, all three into one global, so N can be read from the bytecode.
- The action table `sys_1(0x10000, 0x1, row, hash)` (`func_13`) is the same in every 0.c: row 0
  `0xc858da63`, row 1 `0x4cdc9902` (the neutral fallback `func_11` asks for; 2.c `func_47`), `0x24`
  `0xf32aa1ba`, `0x25` `0x900ab393`, `0x28` `0x27786a84`, `0x20` `0x676aca0b` (rows 0x1b, 0x26, 0x27 are
  set by one unit each).
- Pilot lines: almost no unit script requests a result voice (F7: 10 win ticks use `sys_58(0x9)`), but
  the pilot `.vot` holds result situations: in AGE-2's pilot `vo_0033_p02` situation `0xd81ac5a0` names
  `win_me_01 / win_01` (plus two other cues) and `0x31930c84` names `lose_me_01 / lose_me_02 / lose_01
  / lose_02`; `0x5a59cf41` / `0xf63f2e39` name the `win_near` / `lose_near` lines (E1, one pilot).

### F12. Where the bindings live, and a dry run of them (E2 IDA + offline run, 2026-11-28)

- `sys_1(0x10001, group, row, value)` (`sub_140694730`) writes
  `*(u32 *)(env[3] + 4 * (row + (group << 9)))`, 32 groups x 512 rows. 2.c's env
  comes from `sub_140636A90` (env[3] = task + 0x139C8), 0.c's from `sub_1406369E0`
  (task + 0x31C8); env[2] = task + 0x241C8 is the shared table 0x10000 and
  env[5] = task + 0x460 is the "unit" every handler reads, so the selector is
  `*(task + 0x2E18) + 0x130 + 4n` and the voice request record `*(task + 0x2E08)`.
- `sys_0(0x400000, n)` (the writer's freeze) compares the unit's battle phase
  (`sub_14068FC10`) with n.
- The interpreter `sub_14030E270` clears the push bit of `try` (0x2E) after
  pushing {push flag, frame base, return address} (`and r11b, 7Fh`, hidden in the
  decompile); a call's result is pushed when the return opcode or that flag
  carries the push bit. Float opcodes 0x38..0x49 only step their byte.
- A dry run of the binders (the functions `main` reaches by direct callFunc that
  hold `sys_1(0x10001, g, r, <push>)` for rows 0x34..0x36 / 0x4E..0x50), with the
  selector forced to 0..15 and every other syscall unknown, over all 615 compiled
  2.c in `E:\XB\mod\040msc`: 562 give their variants, 53 bind nothing, 0 stop on
  an unknown branch. RX-78-2: 1 -> `func_880` / `0xDBF4EAFE`, 2 -> `func_881` /
  `0xFC79A313`, else `func_879` / `0xBD610F40` (as its source). One unit (Zeong
  1004001) has a second binder of the same rows, off the start path (a form
  change).

## 4. Worked examples (E1)

| Unit | Rule | Win variants (tick -> clip) | Lose |
|---|---|---|---|
| RX-78-2 1001001 | `if (global23 != 0) -> 1 ; else if (global170 == 0) -> 2 ; else -> 0` | 1 awakening: `func_880` -> `winbgn01_sht_gnd_fr`, camera `0xba2fc468`, replays clip `0x5758e030` and fires bullet row `0x26990532` three times; 2 rifle: `func_881` -> `15winbgn01_sht_gnd_fr`, camera `0x5421a544`; 0 saber: `func_879` sets stance 1, saber blade effect, `winbgn02_sht_air_fr`, camera `0x232695d2` | `func_883` -> `losepose01_sht_gnd_fr`, camera `0xc758302d`, damage effect `0xda2b4a45` on 4 bones, bone scale |
| Turn A 10001001 | `if (global23 != 0) -> 1 ; else -> 0` | 1 `func_871` camera `0xcc01af70`; 0 `func_870` stance 1, camera `0x220fce5c` | `func_872` |
| Unicorn 15001001 | `if (global23 != 0) -> 1 ; else if (global143 == 1) -> 2 ; else -> 0` | 1 `37winbgn03_ntd_gnd_fr`; 2 `15winbgn02_sht_gnd_fr` (models, bone scale); 0 `winpose01_stk_gnd_fr` | `losebgn01_stk_gnd_fr`; result C `kamae_sht` / `kamae_ntd` by form |
| Wing Zero 16001001 | `if (global23 != 0) -> 1 ; else -> 0` | 1 `37winbgn03_sht_gnd_fr`, camera `0x1351b046`, stance 1; 0 `winbgn01_sht_gnd_fr`, camera `0xfd5fd16a` | `losepose01_sht_gnd_fr`, camera `0x8028252f`; result C `kamae_sht` (table 4 `kamae_stk`) |
| God Gundam 18001001 | `if (global23 != 0) -> 1 ; else if ((global24 & 0x4000) != 0 \|\| sys_0(0x500000, 2) > 0 \|\| sys_0(0x500000, 3) > 0) -> 3 ; else -> 0` | 1 `winpose01_stk`; 3 `51winbgn03_stk`, fires a bullet row; 0 `winbgn01_stk`; tick for 2 (`15winbgn02_stk`) is never selected by the script (F6) | `losepose01_stk` |
| Impulse 21005001 | `if (func_1191()) -> 3 ; else if (global143 == 0) {stance 0 -> 0, else -> 4} ; else if (global143 == 1) -> 1 ; else if (global143 == 2) -> 2` | per silhouette: `winbgn01_sht_air`, `winbgn01_swd_gnd` (Sword), `winbgn01_bra_gnd` (Blast), `winbgn02_sht_air`, `48winbgn03_sht_gnd` | `losebgn01_sht_gnd` |
| Exia 14001001 | form x awakening x `global772`: 6 values | `winbgn01`, `winbgn02_air`, `winpose03`, `winbgn04_air`, `15winbgn05_air` | `losebgn01` / `losepose02` by branch |

### 4.1 Applied: AGE-2 Phoenix form (mod, 2026-11-28, E1 static, unrun)

The mod's form 4 (Phoenix, `global143 == 4`) had no variant: the writer's `func_1178` admits form 4, so
it wrote selector 0 and the mode 1 tick `func_875` ran, whose `func_1182` turned the unit back into
mode 1 before the rifle win. Fix in `E:\XB\mod\040msc\033gndage_002gnage2_001\2.c`: the writer
`func_1190` writes 4 in form 4 (no AGE-2 script registers 4), the binding adds
`func_186() == 4 -> phoenix_result_win`, and form 4's row 0x4E (tables 3 and 4) is a new single-file
body clip `phoenix_age2_winbgn02_stk_air_fr` `0x8FE1A4BA`. That clip is the body track of AGE-2's
own melee win folder `0xBD67E2B4`, the never-selected `SEL 1` tick `func_876`. The mode 1 folders key
their tracks to `body_normal` `0x6ABAC5E0` and do not animate `body_px` `0x58505831`.
The tick builds form 4 (`phoenix_enter_form`), or ends an attack and docks the funnels when the form is
still up. It then plays the melee assembly, camera `0x53084E10` and `func_876`'s SE, without the
rifle detach and the shoulder-part turns. Lose and result C stay mode 1's (user decision). Details:
`units/33002001-age-2/phoenix-weapons/README.md`.

## 5. Open questions with pre-registered checks

```text
H1  the selector freezes on the last frame before the result phase
P1  RX-78-2: end the battle during the burst -> winbgn01 + three shots; end it with the saber in hand
    (just after a melee, no burst) -> winbgn02_sht_air; with the rifle -> 15winbgn01
F1  a different clip than predicted for any of the three
```

```text
H2  the engine never writes 0xB0004 / 1 (F6 branches are dead)
P2  God Gundam never plays 15winbgn02_stk; AGE-2 never plays its SEL 1 win
F2  any F6 branch plays in game
```

```text
H3  result C (kamae) is the draw / time-up result
P3  a time-up with equal results plays kamae on both sides
F3  kamae appears in another ending, or a time-up plays win / lose
```

Also open: where the pilot result voice comes from (not the unit scripts); whether a unit that ends
in the air plays a ground clip; what `global171` means per unit.

## 6. Reproduce

From the repo root (Python 3.11, Debug `fhm2d_tool.exe` built):

```text
python local-note/skills/ob-unit-mod-script/tools/winlose_survey.py
```

Defaults: `--corpus local-note/mbon-unit-port/ob-msc`, `--units tools/ob_unit.json`,
`--structures E:\XB\mod\040msc`, `--cameras tmp/camera-winlose/ob_winlose_packs.tsv`,
`--dplcache E:\OBHK0.3_v27\data\x64\dplcache_release`, `--scratch tmp/fhm2d-extract/winlose-motions`,
`--out local-note/winlose-survey`. Delete `motion_names.json` there to re-read the Motion packs.

## 7. Rules derived for modding (static; see the local skill for the checklist)

- Keep the template's four result bindings; never a new action hash, never a tick bound as ENTER.
- One selector rule in the per-frame writer behind the result-phase guard; every branch value a tick
  or a table row uses must be written by that rule.
- Every branch needs its tick and its rows in table 3 **and** table 4 (0x4E / 0x4F / 0x50) with this
  unit's own motions; cameras from `02winlose`; SE, effects, bullet rows, models and bones of this unit.

## Appendix A. Per-unit summary (253 units with their own result ticks)

Columns: win / lose = distinct ticks; drivers as in F4 (`children` = `sys_0(0x500000, n)`, `assist` =
`0xd0001 / 0xd000b`); bullet ticks = win ticks that fire a bullet row; win clips = first name token of
the table 3 win rows. Snapshot of 2026-11-28.

| Unit | Resource | Win | Lose | Drivers | Bullet ticks | Win clips |
|---|---|---|---|---|---|---|
| 1001001 | 001gundam_001gundam_001 | 3 | 1 | awakening + stance | 1 | winbgn01, 15winbgn01, winbgn02 |
| 1002001 | 001gundam_002chrgel_001 | 3 | 1 | awakening + stance | 0 | winbgn02, 15winbgn03, winbgn01 |
| 1003001 | 001gundam_003acguy0_001 | 3 | 1 | awakening + children | 1 | 37winbgn03, winbgn01, 15winbgn02 |
| 1004001 | 001gundam_004zeong0_001 | 3 | 2 | awakening + form | 1 | 37winbgn04, winbgn01a, headkamae |
| 1005001 | 001gundam_005gyan00_001 | 2 | 1 | awakening | 0 | 37winbgn03, winbgn01 |
| 1006001 | 001gundam_006gmecha_001 | 3 | 1 | form + global967 | 1 | winbgn01, winbgn02, 041gbull |
| 1007001 | 001gundam_007zaku2j_001 | 2 | 1 | awakening | 0 | winbgn01, 37winbgn02 |
| 1008001 | 001gundam_008charzk_001 | 2 | 2 | - | 0 | winpose01, winbgn02 |
| 1009001 | 001gundam_009hmzk2r_001 | 2 | 1 | stance | 0 | 15winpose02, winbgn01 |
| 1010001 | 001gundam_010hmzk2m_001 | 2 | 1 | stance | 1 | 15winpose02, winpose01 |
| 1015001 | 001gundam_015gcanon_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 1016001 | 001gundam_016gntank_001 | 2 | 1 | awakening | 2 | 012hildolfr |
| 1017001 |  | 2 | 1 | children | 1 | winbgn01, winbgn02 |
| 2001001 | 002zgundm_001zgundm_001 | 3 | 1 | awakening + assist | 0 | winbgn02, winbgn01, 15winbgn03 |
| 2002001 | 002zgundm_002hyaksk_001 | 3 | 1 | global172 + global772 | 0 | winpose01, winbgn03, winbgn04 |
| 2003001 | 002zgundm_003mesala_001 | 3 | 1 | awakening + global772 | 0 | 15winbgn02, winbgn01 |
| 2004001 | 002zgundm_004theo00_001 | 2 | 1 | awakening | 2 | winpose01, winpose02 |
| 2005001 | 002zgundm_005gunmk2_001 | 2 | 1 | form | 0 | winbgn01 |
| 2006001 | 002zgundm_006hambrb_001 | 2 | 1 | awakening | 0 | winbgn01, winbgn02a |
| 2012001 | 002zgundm_012methus_001 | 2 | 1 | stance | 0 | winbgn02, winbgn01 |
| 2013001 | 002zgundm_013marasi_001 | 2 | 1 | stance2 | 0 | winpose02, winbgn01 |
| 2014001 | 002zgundm_014gabtly_001 | 2 | 1 | children | 0 | winpose04, winbgn03 |
| 2015001 | 002zgundm_015hizack_001 | 2 | 1 | stance | 0 | winbgn02, winbgn01 |
| 2016001 | 002zgundm_016boundd_001 | 2 | 1 | form | 0 | 050bounddtr, winbgn02 |
| 2018001 | 002zgundm_018dijeh0_001 | 2 | 1 | awakening + form | 0 | winbgn01, winbgn02 |
| 3001001 | 003zzgndm_001zzgndm_001 | 4 | 1 | awakening | 0 | winbgn01, winbgn03 |
| 3002001 | 003zzgndm_002qubmk2_001 | 3 | 1 | awakening + children | 0 | winbgn01, 15winbgn03, winbgn02 |
| 3003001 | 003zzgndm_003qubely_001 | 3 | 1 | awakening + children | 2 | winbgn01, 15winbgn01, winbgn02 |
| 3004001 | 003zzgndm_004zak3cm_001 | 5 | 1 | global953 + global964 + global967 | 0 | winbgn03, winbgn02, 37winbgn04 |
| 3005001 | 003zzgndm_005acgyhm_001 | 4 | 1 | awakening + stance2 | 0 | 15winbgn02, winbgn02 |
| 3006001 | 003zzgndm_006zgndru_001 | 2 | 1 | awakening | 0 | 010zgunTR, 15winbgn03 |
| 3012001 | 003zzgndm_012zznrml_001 | 4 | 1 | awakening + global773 + children | 0 | winbgn01core, winbgn02 |
| 3013001 | 003zzgndm_013qub2bl_001 | 2 | 1 | awakening | 1 | winbgn01, winbgn02 |
| 3015001 | 003zzgndm_015dvnwlf_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 4001001 | 004gunf91_001gunf91_001 | 4 | 1 | form + global773 | 0 | winbgn02, 15winbgn03, 37winbgn03 |
| 4002001 | 004gunf91_002brggrs_001 | 2 | 1 | awakening | 0 | 15winbgn02, winpose01 |
| 4004001 | 004gunf91_004vignag_001 | 2 | 1 | awakening | 0 | winbgn01, winbgn02 |
| 5001001 | 005vgundm_001v2gndm_001 | 8 | 1 | form + global172 | 0 | winbgn02, winbgn03, 35winbgn04, 15winbgn04, winbgn01 |
| 5002001 | 005vgundm_002gunez0_001 | 3 | 1 | awakening + children | 0 | 15winpose02, 37winbgn03, winbgn01 |
| 5003001 | 005vgundm_003gotrtn_001 | 3 | 1 | global769 + stance | 0 | winbgn01, 37winbgn03 |
| 5004001 | 005vgundm_004vgundm_001 | 5 | 1 | form + global243 + global43 | 2 | winbgn01, winbgn02, winbgn03, winbgn05 |
| 5012001 | 005vgundm_012rigcnt_001 | 2 | 1 | assist | 0 | winbgn01, winbgn02 |
| 5013001 | 005vgundm_013gedlav_001 | 2 | 1 | awakening | 0 | winbgn01, winbgn02 |
| 7001001 | 007gundmx_001gndmdx_001 | 3 | 1 | global965 + global966 | 0 | winbgn01, 15winbgn03, winbgn02 |
| 7002001 | 007gundmx_002gnvscb_001 | 2 | 1 | global771 | 0 | 15winbgn02, winbgn01 |
| 7003001 | 007gundmx_003gunxdv_001 | 3 | 1 | form + children | 1 | 51winbgn03, winbgn01, winloop02 |
| 7004001 | 007gundmx_004gundmx_001 | 2 | 1 | children | 0 | winbgn01 |
| 7006001 | 007gundmx_006bertig_001 | 2 | 1 | children | 1 | winbgn02, winbgn01 |
| 8001001 | 008gndm08_001gndez8_001 | 4 | 1 | awakening + form | 4 | winbgn01, 15winbgn02 |
| 8002001 | 008gndm08_002goufcs_001 | 2 | 1 | global157 + sys_0(0x90000 | 0 | winbgn02, winbgn01 |
| 10001001 | 010turnag_001turnag_001 | 2 | 1 | awakening | 0 | winpose01, 15winbgn03 |
| 10002001 | 010turnag_002turnx0_001 | 3 | 1 | awakening + children | 0 | winbgn01, 15winbgn03, winbgn02 |
| 10003001 | 010turnag_003gdsumo_001 | 3 | 1 | awakening + children | 0 | winbgn01, 15winpose02, 37winbgn03 |
| 10004001 | 010turnag_004kapool_001 | 2 | 1 | global779 | 0 | 37winbgn05, 37winbgn04 |
| 10005001 | 010turnag_005crnkpl_001 | 2 | 1 | global201 | 1 | winpose03, winbgn02 |
| 10006001 | 010turnag_006ssumo2_001 | 2 | 1 | stance2 | 0 | winbgn01 |
| 12001001 | 012pocket_001gnt1fa_001 | 2 | 2 | form | 0 | winpose01, winbgn02 |
| 12002001 | 012pocket_002zak2fz_001 | 2 | 1 | stance2 | 0 | winpose01, 15winpose02 |
| 12004001 | 012pocket_004kampfr_001 | 2 | 1 | stance | 0 | winbgn01, winbgn02 |
| 13001001 | 013gndmsm_001gp01fb_001 | 2 | 1 | global3 + stance2 + sys_0(0x10000 | 0 | 15winbgn01, winbgn01 |
| 13002001 | 013gndmsm_002gngp02_001 | 4 | 1 | awakening + global772 + global773 | 0 | winbgn01, 15winbgn02 |
| 13003001 | 013gndmsm_003grbrtt_001 | 1 | 1 | form + global961 | 1 | winbgn01, winbgn02 |
| 13004001 | 013gndmsm_004gngp03_001 | 2 | 1 | awakening | 0 | winpose02, winbgn01 |
| 13006001 | 013gndmsm_006gmcnn2_001 | 2 | 1 | stance | 1 | winbgn02, winbgn01 |
| 13007001 |  | 2 | 1 | stance | 0 | winbgn02, winbgn |
| 14001001 | 014gndm00_001gnexia_001 | 6 | 2 | awakening + form + global772 | 0 | winbgn04, winpose03, winbgn02, 15winbgn05, winbgn01 |
| 14002001 | 014gndm00_002oogndm_001 | 6 | 3 | awakening + form + global174 | 0 | winbgn01, winbgn03, 15winbgn04, winbgn02 |
| 14003001 | 014gndm00_003susano_001 | 3 | 1 | form + global773 | 0 | winpose02, 15winbgn03, winpose01 |
| 14004001 | 014gndm00_004cherdm_001 | 3 | 1 | awakening + global173 | 1 | winbgn01, winbgn02, 15winbgn04, winbgn03 |
| 14005001 | 014gndm00_005archeg_001 | 2 | 1 | awakening | 0 | winbgn02, winpose01 |
| 14006001 | 014gndm00_006dynams_001 | 4 | 1 | awakening + stance | 0 | winbgn02, winbgn01 |
| 14007001 | 014gndm00_007rebons_001 | 9 | 2 | awakening + form | 0 | winbgn01, 45winbgn03, winbgn02 |
| 14008001 | 014gndm00_008thdrei_001 | 2 | 1 | awakening | 0 | winbgn02, winpose01 |
| 14009001 | 014gndm00_009ariosg_001 | 2 | 1 | awakening | 2 | 35winbgn02, 35winbgn01 |
| 14011001 | 014gndm00_011avaexa_001 | 4 | 1 | awakening + global969 | 0 | winbgn02, winbgn01 |
| 14012001 | 014gndm00_012oog7sg_001 | 4 | 1 | awakening + global966 | 0 | winbgn04, winbgn02, winbgn03, winbgn01 |
| 14014001 | 014gndm00_014titaoz_001 | 2 | 1 | children | 1 | winbgn02, winbgn01 |
| 14016001 | 014gndm00_016jagdac_001 | 3 | 1 | awakening + global955 | 0 | winbgn03, winbgn02, winbgn01 |
| 14017001 | 014gndm00_017kyrios_001 | 3 | 1 | awakening + global773 | 0 | winbgn02, winbgn03, winbgn01 |
| 14018001 | 014gndm00_018virtue_001 | 4 | 1 | awakening + form | 4 | winbgn02, winbgn01 |
| 14019001 | 014gndm00_019theins_001 | 2 | 1 | children | 1 | win02pose, winbgn01 |
| 14020001 | 014gndm00_020thzwei_001 | 4 | 1 | form + assist | 0 | winbgn02, winbgn01, 51winbgn03 |
| 14021001 | 014gndm00_021uflgcs_001 | 3 | 1 | global157 + stance2 | 0 | 45winbgn03, winbgn01, winbgn02 |
| 14025001 | 014gndm00_025garazo_001 | 4 | 1 | awakening + stance | 2 | winbgn01, winbgn02 |
| 14026001 | 014gndm00_026aheads_001 | 2 | 1 | children + assist | 2 | winbgn01, winbgn02 |
| 15001001 | 015gndmuc_001unigun_001 | 3 | 1 | awakening + form | 0 | 37winbgn03, 15winbgn02, winpose01 |
| 15002001 | 015gndmuc_002kshatr_001 | 3 | 2 | form + stance | 0 | 15winbgn02, winbgn01 |
| 15003001 | 015gndmuc_003sinanj_001 | 3 | 1 | assist | 2 | winbgn01, 35winbgn02 |
| 15004001 | 015gndmuc_004deltpl_001 | 2 | 1 | global776 | 1 | 37winbgn03, winbgn01 |
| 15005001 | 015gndmuc_005banshe_001 | 1 | 1 | awakening + form | 0 | winbgn01 |
| 15006001 | 015gndmuc_006rozenz_001 | 2 | 1 | awakening + children | 1 | 35winpose03, winbgn02, winbgn01 |
| 15008001 | 015gndmuc_008faunig_001 | 4 | 1 | awakening + form | 1 | winbgn01, winbgn02, winbgn03, 50winsource |
| 15009001 | 015gndmuc_009banorn_001 | 4 | 2 | awakening + form + global4 + stance | 1 | 50winsource, 51winbgn01, winbgn02, winbgn01 |
| 15010001 | 015gndmuc_010jesta0_001 | 2 | 1 | stance | 0 | winbgn02, win01 |
| 15011001 | 015gndmuc_011rezel0_001 | 2 | 1 | stance2 | 0 | winbgn01, winbgn02 |
| 16001001 | 016gundmw_001wgzero_001 | 2 | 1 | awakening | 0 | 37winbgn03, winbgn01 |
| 16002001 | 016gundmw_002hvarms_001 | 2 | 1 | global781 | 0 | winbgn01, 15winbgn02 |
| 16003001 | 016gundmw_003talgs3_001 | 3 | 1 | awakening + children | 1 | 37winbgn03, 15winbgn02, winbgn01 |
| 16004001 | 016gundmw_004dthell_001 | 2 | 1 | awakening | 0 | 15winbgn02, winbgn01 |
| 17001001 | 017gyakch_001newgun_001 | 6 | 1 | awakening + global157 + stance2 | 2 | 15winbgn03, winbgn01 |
| 17002001 | 017gyakch_002sazabi_001 | 3 | 1 | stance | 0 | 15winbgn01, winbgn02, winbgn01 |
| 17003001 | 017gyakch_003regz00_001 | 2 | 1 | awakening | 0 | winbgn01, winbgn02 |
| 17004001 | 017gyakch_004jgdoga_001 | 2 | 1 | stance | 0 | winbgn01, winbgn03 |
| 17006001 | 017gyakch_006newhws_001 | 3 | 1 | awakening + assist | 1 | winbgn02, winbgn03, winbgn01 |
| 17007001 | 017gyakch_007nglrff_001 | 3 | 1 | awakening + global4 | 0 | winpose01, winbgn02, winbgn03 |
| 18001001 | 018ggundm_001godgnd_001 | 4 | 1 | awakening + global24 + children | 1 | winpose01, 15winbgn02, 51winbgn03, winbgn01 |
| 18002001 | 018ggundm_002dragon_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 18003001 | 018ggundm_003master_001 | 4 | 1 | awakening + global772 + children | 0 | 15winbgn03, 37winpose03, winbgn01, winpose02 |
| 18004001 | 018ggundm_004spiegl_001 | 2 | 1 | awakening | 1 | winbgn01, winbgn02 |
| 18005001 | 018ggundm_005nobelg_001 | 3 | 1 | global959 | 0 | winbgn01, winbgn02, winbgn03 |
| 18006001 | 018ggundm_006shinig_001 | 3 | 1 | - | 0 | winbgn03, winbgn02, winbgn01 |
| 18007001 | 018ggundm_007rising_001 | 3 | 1 | global965 | 1 | winbgn03rising, winbgn01, winbgn02 |
| 18008001 | 018ggundm_008maxter_001 | 2 | 1 | awakening | 1 | winbgn01, winbgn02 |
| 20001001 | 020gnseed_001strike_001 | 6 | 1 | form + stance2 | 0 | 48winbgn05, winbgn02, 15winbgn05, winbgn04, winbgn03, winbgn01 |
| 20002001 | 020gnseed_002fobidn_001 | 4 | 1 | awakening + children | 2 | winbgn01, 48winbgn02, 48winbgn04 |
| 20003001 | 020gnseed_003prvdnc_001 | 3 | 1 | awakening | 1 | 15winpose02, 48winbgn03, winbgn01 |
| 20004001 | 020gnseed_004lagowe_001 | 3 | 1 | awakening + children | 1 | 37winbgn03, 48winbgn02, winbgn01 |
| 20005001 | 020gnseed_005freedm_001 | 5 | 1 | awakening + stance + assist | 0 | winbgn01, 37winbgn04, 48winbgn04, winbgn02, 37winbgn03 |
| 20006001 | 020gnseed_006duelas_001 | 4 | 1 | form + stance | 0 | 48winbgn04, 20winbgn01, winbgn02, winbgn01 |
| 20008001 | 020gnseed_008pstrik_001 | 3 | 1 | awakening + stance | 1 | winbgn01, winbgn02, 48winbgn03 |
| 20009001 | 020gnseed_009blitzg_001 | 3 | 1 | awakening + stance2 | 1 | winbgn02, 48winbgn03, winbgn01 |
| 20010001 | 020gnseed_010raider_001 | 3 | 1 | awakening | 0 | winbgn01, winbgn02, 060raidtrans |
| 20011001 | 020gnseed_011buster_001 | 3 | 1 | awakening + form | 2 | 48winbgn03, winbgn02, winbgn01 |
| 20012001 | 020gnseed_012aegis0_001 | 3 | 1 | awakening + form | 1 | winbgn01, 48winbgn03, 061aegis0TR |
| 20013001 | 020gnseed_013justic_001 | 2 | 1 | stance2 | 0 | winbgn01, winbgn02 |
| 20014001 | 020gnseed_014calamt_001 | 2 | 1 | global4 + children | 2 | winbgn01, winbgn02 |
| 21001001 | 021destny_001strkfr_001 | 3 | 1 | awakening + children | 2 | 15winbgn03, 48winbgn03, winbgn01 |
| 21002001 | 021destny_002injust_001 | 3 | 1 | awakening + stance2 | 0 | 37winbgn01, 48winbgn01, winpose01 |
| 21003001 | 021destny_003destny_001 | 4 | 1 | awakening + global172 | 0 | 48winbgn02, 48winbgn03, 48winbgn01, winbgn01 |
| 21004001 | 021destny_004gnzkwr_001 | 3 | 1 | awakening + stance | 1 | 48winbgn02, 48winbgn03, 48winbgn01 |
| 21005001 | 021destny_005impuls_001 | 5 | 1 | form + stance | 0 | winbgn01, winbgn02, 48winbgn03 |
| 21006001 | 021destny_006gaiagn_001 | 3 | 1 | awakening | 0 | winbgn01, winbgn02, 48winbgn04 |
| 21007001 | 021destny_007legend_001 | 3 | 1 | awakening + global4 + children | 1 | winbgn01, 48winbgn03, winpose02 |
| 21008001 | 021destny_008imp2lu_001 | 3 | 1 | form | 1 | 45winbgn01, winbgn01 |
| 21009001 | 021destny_009inj2la_001 | 2 | 1 | stance2 | 1 | winpose01, win02roop |
| 21011001 | 021destny_011gfignt_001 | 3 | 1 | global955 + assist | 0 | winbgn01, winbgn02, 48winbgn03 |
| 21012001 | 021destny_012stroug_001 | 3 | 1 | awakening + stance | 1 | 48winbgn03, winbgn02, winbgn01 |
| 21013001 | 021destny_013des2he_001 | 3 | 1 | awakening + assist | 0 | winbgn02, 55winpose03, 55winbgn01 |
| 21015001 | 021destny_015akatki_001 | 3 | 1 | awakening + form | 1 | winbgn02, 48winbgn03, winbgn01 |
| 22001001 | 022astray_001astred_001 | 3 | 1 | awakening + global771 | 0 | winpose01, 15winloop02, winbgn01 |
| 22002001 | 022astray_002astbsl_001 | 2 | 2 | global244 | 0 | winbgn02, winbgn01 |
| 22003001 | 022astray_003astgat_001 | 2 | 1 | awakening | 0 | winloop02, winpose01 |
| 22004001 | 022astray_004drednt_001 | 2 | 1 | global965 | 0 | winbgn02, winbgn01 |
| 22005001 | 022astray_005hyperi_001 | 2 | 1 | - | 1 | winbgn01, winbgn02 |
| 22006001 | 022astray_006astrki_001 | 4 | 1 | global955 + global957 + global964 | 0 | winbgn04, winbgn02, winbgn03, winbgn01 |
| 22008001 | 022astray_008astrdr_001 | 3 | 1 | global964 + stance | 0 | winpose03, winbgn02, winbgn01 |
| 22009001 | 022astray_009astgam_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 22010001 | 022astray_010astbfd_001 | 2 | 1 | global240 + global917 | 0 | winbgn02, winbgn01 |
| 22011001 | 022astray_011drednh_001 | 3 | 1 | awakening + stance | 2 | winbgn02, winbgn01 |
| 23001001 | 023crosgn_001crosx1_001 | 3 | 1 | awakening + form | 0 | winpose01, winbgn02, 15winbgn01 |
| 23002001 | 023crosgn_002crosfc_001 | 4 | 1 | awakening + form | 0 | winbgn01, 15winbgn01, winbgn02 |
| 23003001 | 023crosgn_003crosx2_001 | 4 | 1 | awakening + form | 0 | winbgn02, 15winbgn04, winbgn01 |
| 23004001 | 023crosgn_004crosx3_001 | 3 | 1 | awakening + form | 0 | winbgn02, winbgn03, winbgn01 |
| 23005001 | 023crosgn_005phantm_001 | 4 | 1 | - | 0 | winbgn03, 062phantmTR, winbgn01 |
| 23009001 | 023crosgn_009vigna2_001 | 2 | 1 | assist | 0 | winbgn01, winpose02 |
| 24001001 | 024bluede_001bldes1_001 | 2 | 1 | awakening + form | 1 | winbgn03, winbgn01 |
| 24002001 | 024bluede_002efrtcs_001 | 4 | 1 | awakening | 0 | winbgn01 |
| 25001001 | 025gigloo_001zudah0_001 | 2 | 1 | stance2 | 0 | 15winbgn01, winbgn01 |
| 25002001 | 025gigloo_002hildol_001 | 3 | 1 | awakening + stance2 | 2 | 012hildolfr |
| 26001001 | 026gnbelt_001hingnd_001 | 5 | 1 | global172 + global773 | 0 | winbgn02, 15winbgn03, winbgn01 |
| 26002001 | 026gnbelt_002nitngl_001 | 3 | 1 | awakening + stance | 0 | winbgn01, winbgn02, winbgn03 |
| 27001001 | 027gn00aw_001quanta_001 | 4 | 1 | awakening + form + global157 | 3 | winbgn03, winbgn02, 15winbgn04, winbgn01 |
| 27002001 | 027gn00aw_002raphel_001 | 3 | 1 | awakening + form | 0 | winbgn02, 15winbgn03, winpose01 |
| 27003001 | 027gn00aw_003bravct_001 | 3 | 1 | global975 + global976 | 0 | 035brctTR, winbgn01 |
| 27004001 | 027gn00aw_004quntfs_001 | 3 | 1 | awakening + global24 + stance | 0 | winbgn02, winbgn01, winbgn03 |
| 27005001 | 027gn00aw_005zabnya_001 | 3 | 1 | awakening + children | 3 | winbgn02, winbgn03, winbgn01 |
| 27006001 | 027gn00aw_006harute_001 | 6 | 1 | awakening + form + global966 | 2 | winbgn01, winbgn02, winbgn03 |
| 28001001 | 028gunwtv_001gunwtv_001 | 3 | 1 | global770 + global778 | 0 | winbgn01, winpose02, winbgn03 |
| 28002001 | 028gunwtv_002epyon0_001 | 3 | 1 | awakening + global202 + global771 + global785 | 0 | winbgn03, winbgn02, winbgn01 |
| 28009001 | 028gunwtv_009altrtv_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 28010001 | 028gunwtv_010sandtv_001 | 2 | 1 | stance2 | 0 | winbgn01, winbgn02 |
| 28011001 | 028gunwtv_011harmtv_001 | 3 | 1 | awakening + global781 | 0 | winpose03, winbgn01, winbgn02 |
| 28012001 | 028gunwtv_012dheltv_001 | 4 | 1 | global157 + global24 + global4 | 0 | winbgn02, winbgn01, winbgn03 |
| 28013001 | 028gunwtv_013talgs2_001 | 2 | 1 | awakening + global784 | 0 | winpose02, winbgn01 |
| 28014001 | 028gunwtv_014talges_001 | 2 | 1 | awakening | 1 | winbgn02, winbgn01 |
| 29001001 | 029sstarg_001stnoir_001 | 3 | 1 | global956 + global959 | 0 | winbgn01, winbgn02 |
| 29002001 | 029sstarg_002stgazr_001 | 2 | 1 | - | 0 | win02pose, winbgn01 |
| 30001001 | 030gsenti_001exsgun_001 | 3 | 1 | awakening + form | 0 | winbgn01, winbgn02 |
| 31001001 | 031gnhath_001xigndm_001 | 2 | 1 | form + children | 1 | winbgn01, winbgn02 |
| 31002001 | 031gnhath_002penelp_001 | 3 | 2 | awakening | 1 | winbgn01, winbgn02, winbgn03 |
| 33001001 | 033gndage_001gnage1_001 | 3 | 1 | form | 0 | winbgn01 |
| 33002001 | 033gndage_002gnage2_001 | 3 | 1 | - | 1 | winbgn01, winbgn02, winbgn03 |
| 33003001 | 033gndage_003gnage3_001 | 3 | 3 | global20 | 0 | winbgn02, winbgn03, winbgn01 |
| 33004001 | 033gndage_004gagefx_001 | 4 | 1 | global975 | 1 | winbgn04, winbgn03, winbgn02, winbgn01 |
| 33005001 | 033gndage_005zeydra_001 | 2 | 1 | form | 0 | winbgn02, winbgn01 |
| 33006001 | 033gndage_006farsia_001 | 2 | 1 | global965 | 1 | winbgn01, winbgn02 |
| 33007001 | 033gndage_007legils_001 | 3 | 1 | awakening + global780 | 0 | winbgn03, winbgn02, winbgn01 |
| 33008001 | 033gndage_008drkhnd_001 | 2 | 1 | awakening | 0 | 056drkhndTR, winbgn02 |
| 33010001 | 033gndage_010ageflg_001 | 2 | 1 | global954 | 0 | winbgn02, winbgn01 |
| 33011001 | 033gndage_011ffrsia_001 | 2 | 1 | form + stance | 0 | winbgn03, winbgn01 |
| 34001001 | 034extgun_001execli_001 | 4 | 1 | form + global971 | 1 | winbgn01, winbgn02 |
| 34002001 | 034extgun_002exxeno_001 | 3 | 1 | form + global787 | 0 | winbgn01, winloop01 |
| 34003001 | 034extgun_003exaios_001 | 3 | 1 | form + global775 | 1 | winbgn01 |
| 34004001 | 034extgun_004exleos_001 | 3 | 1 | global956 + global978 | 2 | winbgn03, winbgn01, winbgn02 |
| 34005001 | 034extgun_005exexel_001 | 3 | 1 | awakening + stance | 0 | winbgn03, winbgn02, winbgn01 |
| 42001001 | 042grecon_001gself0_001 | 3 | 1 | form | 3 | winbgn01, winbgn02, winbgn03 |
| 42002001 | 042grecon_002macmsk_001 | 2 | 1 | awakening | 1 | winbgn02, winbgn01 |
| 42003001 | 042grecon_003pself0_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 42004001 | 042grecon_004garcan_001 | 3 | 1 | awakening + global172 | 0 | winbgn03, winpose04, winbgn01 |
| 42005001 | 042grecon_005mntero_001 | 2 | 1 | global959 | 0 | winbgn02, winbgn01 |
| 42006001 | 042grecon_006glucif_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 42007001 | 042grecon_007kabakl_001 | 2 | 1 | awakening | 1 | winbgn02, winbgn01 |
| 42008001 | 042grecon_008dahack_001 | 2 | 1 | awakening + global960 | 0 | winbgn01, winbgn02 |
| 42009001 | 042grecon_009hecate_001 | 2 | 1 | global4 + assist | 0 | winbgn01, winbgn02 |
| 43001001 | 043orphan_001gnbarb_001 | 3 | 1 | awakening + stance | 0 | winbgn02, winbgn03, winbgn01 |
| 43003001 | 043orphan_003gsonre_001 | 2 | 1 | global22 | 0 | winbgn02, winbgn01 |
| 43004001 | 043orphan_004kmrtrp_001 | 2 | 1 | - | 0 | winbgn02, winbgn01 |
| 45002001 | 045mising_002pridgh_001 | 2 | 1 | form | 0 | winbgn02, winbgn01 |
| 45003001 | 045mising_003gelghm_001 | 2 | 1 | stance | 0 | winbgn01, winbgn02 |
| 45004001 |  | 2 | 1 | awakening | 0 | winbgn01, winbgn02 |
| 45005001 | 045mising_005efrtsn_001 | 2 | 1 | stance | 1 | winbgn02, winbgn01 |
| 45006001 | 045mising_006tdsrtr_001 | 3 | 1 | form + assist | 0 | winbgn02, winbgn01 |
| 46001001 | 046tnbolt_001fagndm_001 | 3 | 1 | global778 + stance | 0 | winbgn03, winbgn02, winbgn01 |
| 46002001 | 046tnbolt_002psyczk_001 | 2 | 1 | global783 | 0 | winbgn02, winbgn01 |
| 46003001 | 046tnbolt_003atlasg_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 46004001 | 046tnbolt_004acgytb_001 | 2 | 1 | children | 1 | winpose, winbgn01 |
| 49001001 | 049orphn2_001brlups_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 49002001 | 049orphn2_002gsonrf_001 | 3 | 1 | form + stance | 0 | 50winpose03, winbgn02, winbgn01 |
| 49003001 | 049orphn2_003gnbael_001 | 2 | 1 | awakening | 0 | winbgn01, winbgn02 |
| 49004001 | 049orphn2_004barrex_001 | 3 | 1 | awakening + form | 1 | 50winbgn01, winbgn02, winbgn01 |
| 49005001 | 049orphn2_005kmrvdr_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 49006001 | 049orphn2_006flaurs_001 | 2 | 1 | awakening | 0 | 072flaurstr, winbgn01 |
| 51001001 | 051buildf_001bldstr_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 51002001 | 051buildf_002zakamz_001 | 3 | 1 | awakening + form | 0 | winbgn03, winbgn02, winbgn01 |
| 51003001 | 051buildf_003gnxmao_001 | 3 | 1 | global4 + global954 | 0 | winbgn02, kakhbk21a, winbgn01 |
| 51004001 | 051buildf_004wgfenc_001 | 2 | 1 | form | 0 | winbgn02, winbgn01 |
| 51005001 | 051buildf_005stabld_001 | 4 | 1 | awakening + global953 + global973 | 0 | winpose04, winbgn03, winbgn02, winbgn01 |
| 51006001 | 051buildf_006sengok_001 | 4 | 1 | awakening + global953 | 0 | winbgn01, winpose02, winpose03, winpose04 |
| 52001001 | 052bldtry_001hotscr_001 | 4 | 1 | awakening + global781 | 0 | winbgn01, winbgn02 |
| 53002001 | 053gbftry_002trybng_001 | 2 | 1 | awakening | 1 | winbgn02, winbgn01 |
| 53003001 | 053gbftry_003ltngfb_001 | 2 | 1 | awakening | 0 | winbgn02, winbgn01 |
| 53004001 | 053gbftry_004strwin_001 | 2 | 2 | - | 0 | winbgn02, winbgn01 |
| 53005001 | 053gbftry_005tsient_001 | 4 | 1 | awakening + global955 + assist | 2 | winpose04, winpose03, winbgn02, winbgn01 |
| 55001001 | 055sdgaid_001kntgnd_001 | 2 | 1 | - | 0 | winbgn02, winbgn01 |
| 56001001 | 056gndmnt_001narrtv_001 | 3 | 2 | awakening + form | 1 | winbgn01, winbgn03, winbgn02 |
| 56002001 | 056gndmnt_002sinast_001 | 2 | 1 | stance | 0 | winbgn02, winbgn01 |
| 56003001 | 056gndmnt_003phenex_001 | 3 | 1 | awakening + global958 | 0 | winbgn02, winbgn03, winbgn01 |
| 57001001 | 057buildd_001oodvac_001 | 3 | 1 | global4 + stance | 1 | winbgn03, winbgn02, winbgn01 |
| 57002001 | 057buildd_002zeromr_001 | 3 | 1 | awakening + global966 + children | 6 | winbgn03, winpose02, winbgn01 |
| 57003001 | 057buildd_003oosky0_001 | 4 | 1 | awakening + form + global4 | 0 | winbgn01, winbgn02, winbgn03, winbgn04 |
| 58001001 | 058vlprgs_001overon_001 | 3 | 2 | form | 1 | winbgn01, winbgn02, winbgn03 |
| 59001001 | 059nextgn_001nextge_001 | 5 | 1 | awakening + global951 + stance | 0 | winbgn02, winbgn03, winbgn04, winbgn05, winbgn01 |
| 59002001 | 059nextgn_002nextgx_001 | 9 | 1 | awakening + global4 + stance + children | 2 | winbgn04, winbgn03, winbgn02, winbgn01 |
| 59003001 | 059nextgn_003nextgv_001 | 8 | 1 | awakening + form | 0 | 075nextgvtr, winbgn02, winbgn01 |
| 59004001 | 059nextgn_004nextgs_001 | 5 | 1 | awakening + stance | 1 | winbgn01, winbgn02, winbgn03 |
| 62001001 | 062blddrr_001earthr_001 | 4 | 1 | form + global961 | 0 | winbgn02, winbgn03, winbgn04, winbgn01 |
| 66001001 | 066suisei_001aerial_001 | 3 | 1 | awakening + global956 + assist | 0 | winbgn01, winbgn03, winpose02 |
| 66002001 | 066suisei_002pharct_001 | 3 | 1 | awakening + stance | 0 | winbgn03, winbgn02, winbgn01 |
| 66003001 | 066suisei_003dabald_001 | 3 | 1 | awakening + children | 0 | winbgn03, winbgn02, winbgn01 |
| 68001001 | 068freedm_001risfre_001 | 3 | 1 | awakening + children + assist | 0 | winbgn03, winbgn02, winbgn01 |
| 68002001 | 068freedm_002inj2nd_001 | 4 | 1 | awakening + form | 1 | winbgn02, winbgn03, winbgn04, winbgn01 |
| 514025001 |  | 4 | 1 | - | 0 | winbgn01, winbgn02 |
| 715011001 | 715gndmuc_011jesta0_001 | 2 | 1 | stance | 0 | winbgn02, win01 |
