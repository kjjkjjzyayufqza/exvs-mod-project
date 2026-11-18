# Vernier table and native ground dust

**Evidence:** OB27 IDA and current-target resources establish E2 ABI evidence.
AGE-2 phoenix: the author confirmed on 2026-10-24 that calf jets are gone,
stick movement no longer plays timed footsteps, and float idle shows the
continuous common ground dust. Addresses below refer to OB27 only.

## Field names are not a native specification

`exvs2-json` supports lossless vernier inspect/edit. Its historical names need
these qualifications, pinned by `sub_140678CD0` and `sub_14064E7E0`:

| JSON field / command | Native role |
|---|---|
| `hitgroupRef` / `0xEDD1C108` | Owning SHLL model ID; not a hitgroup row |
| `boneHash` / `0xD32D39ED` | Joint key in that model's joint table |
| `effectId` / `0x49672094` | Slot 0 effect id |
| `effectModelHash` / `0x0FDBD536` | Slot 1 effect id |
| Other 27 boolean commands | Membership in vernier groups 0..26 |

The group order is `VERNIER_GROUP_FIELD_HASHES` in
`src-tauri/src/format/vernier_table.rs` (flag table `0x141FB0890`).
`isWorldSpace`, `isEnabled`, and `lifetimeType` are groups 0, 1, and 8.
Inspect writes those indexes to `vernierGroups` and lists each row in
`vernierRows`. Do not infer coordinate space, overall enable/disable, or
lifecycle from the historical names. `isEnabled == 0` does not make a row
inert when another group includes it.
`sub_14064ECA0` selects one group; repeated requests for the same state do not
rebuild all effects. Preserve unused fields and original row bytes with the
existing lossless builder; don't hand-write the table for a few changed fields.

## Close the controller lifecycle

Rows alone do not activate a controller. Compare the working reference's actual
start wrapper, idle entry, movement writers and stop wrapper, including reverse
transitions. On AGE-2, `func_351` requests `sys_4A(3, state, scale)`, starts
native dust 9, then marks `global471`. `func_352`/`func_353` pair the corresponding
stops. Other units can use different wrapper numbers: Harute uses `func_494`.
Do not transfer conclusions about a same-number function in another unit.

Add startup at the appropriate one-shot action/phase/idle entry. Do not place
effect spawning in an unconditional tick, freeze native movement/attack writers,
or add a new action scheduler. Clean up before form exits overwrite the old
discriminator; retain the existing action-reset, hit/down and respawn ownership.

Dust uses a separate native controller. `sys_4A(5,9)` routes through
`sub_14064B2B0`/`sub_14064C740`/`sub_14064B350`/`sub_14064A810`. The engine
chooses stationary/moving ground effects, projects onto ground and rejects
effects away from the ground using its height threshold. A generic follow-bone
effect is not equivalent. Preserve native stop pairing and height/terrain logic.

## Check current dependencies

For a new body, verify rows actually bind its selected shell ID, then resolve
each referenced joint by name in that skeleton. Do not copy donor joint hashes
without checking the target. Effects also need registration in currently loaded
common/own packs: a file on disk or an effect available only when the donor is
also selected does not prove target availability. Effect resource keys are in
FHM2D `Item.unk3`, unlike the motion Item convention.

[tools/check_vernier_bindings.py](../../../../tools/check_vernier_bindings.py)
checks unsigned row ordering, selected shell registration, missing/ambiguous
joint keys and both nonzero effect references. It uses the existing exvs2-json
inspector and reads effect-pack metadata only; it writes no assets. Example:

```text
python tools/check_vernier_bindings.py <vernier.bin> --model-id 0x58505831 --shell <shell.shl> --jnttbl <body_px.jnttbl> --effect-pack <loaded-common.fhm2d> --effect-pack <own-effect.fhm2d> --json
python tools/check_vernier_bindings_test.py
```

Supply the joint table for the selected model and the packs actually loaded by
the target. The tool proves asset references; it does not prove MSC startup,
correct plume direction, ground dust presentation, or E3 success.

In [the AGE-2 case](../../../../docs/agent-sessions/2026-10-24-age2-phoenix-vernier-dust.md),
the original 19 rows stay byte-identical. The four px calf rows were removed
after the in-game look; do not put them back unless asked. Harute hover idle
uses `func_494(0, 2)`, the same pair as AGE-2 `func_351`: vernier group plus
dust mode 9. The continuous ground dust is that dust controller, not a file
that exists only in Harute's effect pack. `sub_14064A810` case 9 picks a
stationary or moving effect from `dword_141FB0640` by planar speed and terrain.
Those ids are common `000common_001` items `911.efxbn`, `912.efxbn`, `913.efxbn`,
`914.efxbn`, and `916.efxbn` (`0x4D6717CD`, `0xD46E4677`, `0x547C268C`,
`0xCD757736`, `0x7F51754F`). The author confirmed this dust reads correctly
on phoenix float idle after `sys_4A(5, 9)` and after the calf rows were removed.

AGE-2 in-game split, so do not treat them as one effect:

- `func_351` requests a vernier group and dust mode 9 together. Group 0 also
  includes `body_db` and `wep_hand_goo00l` rows, so it is a poor phoenix-only group.
- `func_73` calls `func_352` on the next phase, which clears the controller.
  Run begin `func_851` and run loop `func_852` do not request vernier again.
- `func_349` and `func_350` emit the timed `sys_4A(5, 2)` footstep puffs. Those
  are separate from dust mode 9. Phoenix hover skips them. Mode 1 and 2 do not.
