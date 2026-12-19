# GVS unit sound effects: which tone does what

How to tell what each tone of a GVS unit's sound bank is for, from data, not from
tone names (a unit bank names its tones `SE_CHR_<unit>_001_01`, `_02`, ...). Worked
on the GVS Gafran (GVS 733005001, OB port 1733005001) for the AGE story chapter
(2026-12-09).

## Where a tone is played from

A sound cue id is `crc32(UPPER(tone name))` in OB and GVS alike. Search every
place a unit names a cue for that value:

| Source | How it names a cue | Read it with |
|---|---|---|
| MSC (`2.dscex`) | `sys_58(channel, cue)` plays, `sys_58(4)` stops a loop | `mscdec` (the cue sits in the decompile as a hex literal) |
| bulletparam | column `sound_name_crc32` (`0x4D6BF281`): the bullet's own sound | `exvs2_json inspect` |
| `charaseparamtable` (`090sound`) | one row per unit id: `se_walk` (`0x0E437672`), `se_run` (`0x51FF44D7`), `se_hover_loop` (`0xDD14A3B4`), `id` (`0xBF396750`), the down-landing and special-use cues | `exvs2_json inspect --type param-table` |

Column names were recovered by CRC32 (`se_walk`, `se_run`, `se_hover_loop`,
`id`); the others are named by the common cues they hold. OB's table has 789
rows, GVS's 574. GVS ports into OB (ids 1e9 + GVS id) have no row in OB's table.

The GVS param pack holds the same tables as OB's in another slot order; extract
it with `--type character_param` (members are named by content since 2026-12-09)
and check `exvs2_json`'s detected type, never the file name.

## The Gafran's four tones

| Tone | Length | Played from | Role |
|---|---|---|---|
| `_01` | 0.76 s | `charaseparamtable` `se_walk` | walking |
| `_02` | 1.58 s | MSC, once at the start of a melee action, with a lasting effect attached to `ATH_GRAPPLE_R` | right-hand claw lighting up |
| `_03` | 2.46 s, steady loop | MSC `sys_58(3, cue)` once per volley (15 shots, 3 frames apart), stopped by `sys_58(4)` | main shot (rapid fire) |
| `_04` | 3.32 s | bulletparam `sound_name_crc32` of bullet `0xB1541DD5` (one shot, separate action) | single big beam |

Its boost and hover are common grunt cues (`SE_BTL_01_ZAKO_RUN_DASH`,
`SE_BTL_01_ZAKO_HOVER_LOOP`, `SE_BTL_01_ZAKO_DOWN_LAND_001`); its bank holds no
flight or eye sound. The story bank's `age_gafran_main_shot` is the first 0.85 s
of `_03` (24 kHz, peak -0.3 dBFS like the bank's masters), one volley long.

GVS dump: `E:\shadps4\PKG\GundamV` (`gvs_tool index` lists the archives;
`090sound` tables = archive `8C428AF2`, `charaseparamtable` is its member 2).
