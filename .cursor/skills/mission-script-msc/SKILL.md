---
name: mission-script-msc
description: >-
  Edit EXVS2 OB and GVS mission scripts (.c / .mismsexc): sys_0(0x40e) map,
  sys_0(0x33f) BGM, sys_0(0x400) unit slots, boss target flag, coordinates,
  facing, and win/lose globals. Use when the user mentions 任务脚本, mission
  MSC, mismsexc, triad battle, scene script, 0x400 spawn, 0x40e, 0x33f, or
  a 051mission script.
---

# Mission script MSC

Operational guide for arcade / trial mission scripts. Unit `0.c` / `2.c`
actions are a different profile. Do not apply this skill to those files.

## Load with the MSC gates

Mission edits are MSC. Fast-path rules do not apply.

1. Load `.cursor/skills/msc-research-index/SKILL.md` and
   `.cursor/skills/msc-ingame-audit/SKILL.md`.
2. `python tools/msc_research_catalog.py --match "mission script sys_0 0x400"`.
   Read that cluster's `read_first`. Owner note:
   `docs/mission-research/exvs2-ob-triad-mission-architecture.md` sections 9.4
   and 9.5. Reuse its `settled` / `do_not` list.
3. Grep every `globalN` and syscall you will change in
   `docs/msc-research/msc-falsified-negatives-registry.md`.
4. Reading the `.c` is E1. Slot field meanings below are OB handler E2.
   A new coordinate or facing is untested until the user runs it (E0 for that
   placement).

## Identify the call before renaming a hash

| What the user sees | Where it actually is | Do not look in |
|---|---|---|
| Map | `sys_0(0x40e, hash)` in the config function | BGM table |
| BGM | the hash passed to `sys_0(0x33f, ...)` after `sys_0(0x453, 1)` | stage list |
| Unit spawn | `sys_0(0x400, ...)` then `sys_0(0x203, slot)` | the `0x40e` argument |

On GVS, `0x40e` is the **stage list row id**, not the model-archive word at
row `+0x04`. A hash that is only a BGM-table row id will be absent from the
stage list. That is not a missing stage.

Do not copy `globalN` roles across templates. OBHK moved win / lose / BGM
from `global14` / `global15` / `global17` to `global16` / `global17` /
`global19`. Find them in **this** file:

- Map: the `sys_0(0x40e, ...)` argument.
- BGM: whichever global is passed to `sys_0(0x33f, ...)`.
- Win / lose: the globals tested as `globalN & 0x1`, `& 0x2`, `& 0x4` in the
  win and lose functions.
- `global12` is the target count. `global13` increments when
  `sys_0(0x40a, slot)` is true and the victim is not the player's team.
  `global10` / `global11` are the ally important-unit loss limit and count.

Win flag bits: `0x1` enemy cost gone, `0x2` `global13 >= global12`, `0x4`
time. Official pairs are `(0x1, 0x5)` annihilation and `(0x2, 0x5)` target
hunt. Lose `0x5` is cost wipe or time. If you add boss slots under a `0x2`
win and leave `global12` at 1, the first boss kill ends the mission. Set
`global12` to the number of `0x40a` targets that must die.

## `sys_0(0x400)` — count the arguments first

`P0` is the first argument after `0x400`. The opcode is not `P0`.

OB calls have **51** arguments (`P0`..`P50`). The editor constants in
`src-tauri/src/format/mission_script_config.rs` (`slot_param`) are this
layout. GVS trial scripts decompile to **50** arguments: `P0`..`P18` match
OB, and OB `P20` onward sits **one index earlier**. Confirm by counting the
call you are editing. Never apply the shift to a 51-arg call, and never
insert a dummy argument to "fix" a 50-arg call.

| Meaning | OB index (51 args) | GVS index (50 args) |
|---|---:|---:|
| Slot. 0 player, 1 CPU partner, 2+ everyone else | 0 | 0 |
| Unit id | 2 | 2 |
| Team. 0 ally, 1 enemy | 3 | 3 |
| CPU partner. Official data: 1 only on slot 1 | 5 | 5 |
| Boss / target. `sys_0(0x40a)` returns this byte | 6 | 6 |
| Show pilot name | 7 | 7 |
| Pilot name. `0` plus show-pilot lets the mode fill the unit default | 8 | 8 |
| External coord table. **0** uses the inline position | 33 | 32 |
| Position X, Y, Z | 34, 35, 36 | 33, 34, 35 |
| Intro action. 0 stay, 2 fly along facing | 37 | 36 |
| Facing degrees | 38 | 37 |
| Intro frames | 39 | 38 |

Dead on the OB handler, so do not tune them: `P9` `P10` `P12` `P15` `P18`
`P19` `P22` `P23` `P24` `P40` `P41`.

Facing: stock scripts use `0 / 45 / 90 / 135 / 180 / 225 / 270 / 315`. Read
the player slot's facing. Enemies placed on the opposite Z side of a
player facing `0` use `180` (`0xb4`) to face that player. `60` (`0x3c`) in
these calls is the intro frame count, not a facing.

If the external-coord argument is non-zero, the inline X/Y/Z are not what
the handler spawns. Set it to `0` before writing a position.

Spawn at battle start by calling the existing deploy helper (the function
that does `sys_0(0x203, slot)` when `sys_0(0x403, slot)` is true) from the
function that waits on `sys_0(0x454) == 1`. Do not invent a second spawn
path. Removing a slot means deleting its `sys_0(0x400)` and not deploying
that slot. Later `sys_0(0x403)` checks on a missing slot are already no-ops.

## Unit id

`P2` is `mst_mobile_suit_id`. Player and partner placeholders are replaced
by the mode's selected unit. Enemy slots keep the id you write.

On GVS, confirm the archive exists before using an id from a name table.
`1xxxxxx` is the playable pack. `6xxxxxx` is the boss pack of the same
machine (example: playable Big Zam `101002001`, boss Big Zam `601002001`).
Use the boss id when the slot is a mission boss.

## Edit rules

- Wrap every changed region with the AI block in
  `docs/msc-research/msc-ai-edit-block-rule.md`. Comments in English.
  Checker: `python tools/check_msc_ai_blocks.py "<file>.c"`.
- Do not retune the map hash, BGM, player slot, or partner slot unless the
  user asked. A map change the user already made stays.
- Do not compile into `.mismsexc` or repack the mission package unless the
  user asked. Say so when the `.c` and the packed script can diverge.
- A stock script must still pass `mission_round_trip_status` before an
  untouched rebuild is written back. An intentional edit will not
  byte-match the original. Do not describe that compile as verified.
- One in-game variable per test. Placement, unit id, and `global12` are
  three variables. Say which one a failure would implicate.

## Minimal boss row

Start from an existing boss `sys_0(0x400)` in the same file so the unread
arguments stay in their stock positions. Change only slot, unit id, the
external-coord flag, X/Y/Z, and facing. Leave argument 6 at `1`.

```c
// AI decision (YYYY-MM-DD): one boss opposite the player slot.
// sys_0(0x400) arg 6 stays 1 so sys_0(0x40a) counts the kill toward global13.
// Arg 32 is 0 on a 50-arg GVS call so args 33/34/35 are X/Y/Z. Arg 37 is facing.
// Origin: AI-assisted MSC edit; source is OB mission architecture section 9.5.
sys_0(0x400, /* slot, unit, team, ..., boss flag 1, ..., x, y, z, action, facing, frames, ... */);
// End, origin is AI-assisted MSC edit; source is OB mission architecture section 9.5.
```
