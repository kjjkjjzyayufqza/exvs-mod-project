# GVS vernier_table: thruster effects on unit bones

What the GVS `vernier_table` rows point to, how the game loads them, and how
to give custom bones their own thruster flames. Facts come from the GVS
RX-78 package (`001gundam_001gundam_001`, archive `7C45E54C`), the common
effect archive, and the GVS eboot in IDA (image base 0). The worked example
is [`../agent-sessions/2026-11-11-gvs-rx78-backpack-vernier.md`](../agent-sessions/2026-11-11-gvs-rx78-backpack-vernier.md).

## Where the table lives

- Member `vernier_table_<unit>.bin` at the root of the unit's `002chara`
  archive. Field table (magic `A9 B8 AB CD`), 36 fields of 4 bytes, entry size
  144. Schema: `src-tauri/src/format/vernier_table.rs`.
- Editors: the GVS session opens it in the param modal (GVS keeps it in the
  param group). CLI: `exvs2_json inspect|edit <file> --type vernier-table`
  (`copyParamEntry`, `setParamField`, `upsertParamEntry`, `deleteParamEntry`).

## What each row field points to

The JSON names are historical; the right column is what the value is.

| JSON field | Meaning | Resolves against |
| --- | --- | --- |
| `entryId` | Row id | Free choice. Rows must stay sorted by id (the loader binary-searches). This project uses CRC-32 of `<unit>_<bone>_<effect>`. |
| `hitgroupRef` | Owning model id | The model id of a `shell_<unit>.shl` record. RX-78: record 0, body, `0x46EA22FB`. |
| `boneHash` | Joint id | The id column of that model's `.jnttbl`, not the bone index. Stock ids are not CRC-32 of the bone name; ids this project generates for custom bones are CRC-32 of the bone name. |
| `effectId` | Effect A (slot 0) | Effect id = CRC-32 of an `.efxbn` effect name |
| `effectModelHash` | Effect B (slot 1) | Effect id = CRC-32 of an `.efxbn` effect name (not a model hash) |
| `particleSize2` | Effect A scale | |
| `particleSize1`, `zDistance`, `spawnOffsetY` | Effect A offsets | Axis order not proven |
| `effectScale` | Effect B scale | |
| 27 group fields | Group membership | Value > 0 puts the row in group b (`VERNIER_GROUP_FIELD_HASHES[b]`) |

Effect ids are resolved in the common effect archive `1587139A`
(`006effect/chara_000common_000common_000common_001`) or the unit's own
`006effect` archive. In the extracted package each `.efxbn` member is a
numbered file (`models/715.efxbn`); its node `link` field in
`<package>_structure.json` is the CRC-32 of the effect name.

| Effect | Id | Common member |
| --- | --- | --- |
| `eff_000common_000common_001_vernier_001` | `0x596E1D7F` | `models/714.efxbn` |
| `eff_000common_000common_001_vernier_002` | `0xC0674CC5` | `models/715.efxbn` |
| `eff_000common_000common_001_vernier_003` | `0xB7607C53` | `models/716.efxbn` |
| `eff_000common_000common_001_vernier_004` | `0x2904E9F0` | `models/717.efxbn` |
| `eff_000common_000common_001_vernier_011` | `0x40752C3E` | `models/718.efxbn` |
| `eff_000common_000common_001_vernier_012` | `0xD97C7D84` | `models/719.efxbn` |
| `eff_000common_000common_001_vlight_001` | `0x3AA86061` | `models/722.efxbn` |
| `eff_000common_000common_001_vstrip_001` | `0xA5550F37` | `models/723.efxbn` |
| `eff_000common_000common_001_boost_001` | `0x70C05068` | `models/433.efxbn` |
| `eff_000common_000common_001_boost_011` | `0x69DB6129` | `models/434.efxbn` |

The `vernier_00N` effects use the same-named models of that archive. At scale
1 the `vernier_002` flame cone is 0.47 units in radius and 4.9 units long.

## Loader (GVS eboot `sub_7A3360`)

- Walks the entry-id array in file order; finds each row and each field by
  binary search, so entry ids and field hashes must be ascending.
- A row is kept only if all nine data fields are present. They go to a fixed
  array at `this + 8`, 36 bytes per row: model id, joint id, effect A,
  effect B, effect A scale, effect B scale, then three offsets.
- 27 group lists start at `this + 4616` (32 bytes each); the group field ids
  come from `qword_410EED0`. A row index is appended to group b when its group
  field is non-zero.
- No bound check: `(4616 - 8) / 36` = **128 rows** at most. More rows overwrite
  the group lists.

## Flame direction: bone +X

The flame runs along the bone's local +X axis.

| Stock bone | +X (model space) | Flame |
| --- | --- | --- |
| `ATH_V_MUNE_L/R/N` (backpack) | (0, -0.793, -0.609) | down and back |
| `ATH_V_ASHI_L` (sole) | (0, -1, 0) | straight down |

Blender keeps the same frame: the edit bone's `x_axis` equals the SSBH +X
after FBX export and import (primary bone axis Y, secondary X). The bone
origin (head) is the emitter, so it must sit at the nozzle exit centre.

## RX-78 stock rows

| Bone | Effect B | Effect A | Groups |
| --- | --- | --- | --- |
| `ATH_V_MUNE_L`, `ATH_V_MUNE_R` | `vernier_002` | | 0, 3 |
| `ATH_V_MUNE_L`, `ATH_V_MUNE_R` | `vernier_001` | | 7 |
| `ATH_V_MUNE_N` | | `vlight_001` | 0, 3, 7 |
| `ATH_V_MUNE_N` | | `vstrip_001` | 7 |
| `ATH_V_ASHI_L`, `ATH_V_ASHI_R`, `ATH_V_ASHI_L1`, `ATH_V_ASHI_R1` | `vernier_003` | | 1, 3 |
| `ATH_V_ASHI_L`, `ATH_V_ASHI_R`, `ATH_V_ASHI_L1`, `ATH_V_ASHI_R1` | `vernier_002` | | 7 |
| `ATH_V_ASHI_L1N`, `ATH_V_ASHI_R1N` | | `vlight_001` | 1, 3, 7 |

All scales are 1.0 and all offsets 0. Backpack rows use groups 0 and 3, foot
rows groups 1 and 3, and group 7 holds every nozzle. Which game state raises
each group is not proven; new nozzles copy the backpack rows so they fire
together with the stock backpack.

## Adding thrusters to custom bones

1. The bone is in the skeleton and the joint table has one row per bone
   (validation enforces it). Custom bones get CRC-32 ids; read them with
   `exvs2_json inspect <jnttbl> --type jnttbl`.
2. The bone head is at the nozzle exit centre and +X points along the
   exhaust. Fix it in Blender (roll and position) and re-import. The mesh
   does not change when the bones carry no skin weights.
3. Copy the two backpack rows per nozzle (`copyParamEntry` from the
   `vernier_002` [0, 3] row and the `vernier_001` [7] row), then set
   `boneHash` and `effectScale`. Keep `hitgroupRef` (the body model).
4. Stay at 128 rows or fewer, with unique ids; the CLI keeps them sorted.
5. `gvs_tool validate-unit`, `gvs_tool repack-unit <package>
   <out>/7C/7C45E54C.bin --source-root <game>`, copy to `<game>/mod/7C/`.

Sizing: the stock backpack nozzles (exit radius about 0.3) use scale 1.0.
Scale the flame roughly with the exit radius.

## Plan: readable vernier editing (not implemented)

Requested by the author on 2026-11-11: show model id, joint id and effect id
instead of `hitgroupRef` / `boneHash` / `effectModelHash`, link them, and
explain them in the editor.

1. Names. Rename the labels in `VERNIER_TABLE_COMMAND_POOL`:
   `hitgroup_ref` -> `model_id`, `bone_hash` -> `joint_id`, `effect_id` ->
   `effect_a_id`, `effect_model_hash` -> `effect_b_id`, `particle_size_2` ->
   `effect_a_scale`, `effect_scale` -> `effect_b_scale`, the three offsets ->
   `effect_a_offset_*`, and the 27 group fields -> `group_00` .. `group_26`.
   The hashes and the binary stay the same. The CLI rejects old names with an
   error naming the new one. Update `docs/command_mapping.md`,
   `docs/exvs2-json-cli.md` and the CLI tests.
2. Resolver. A Tauri command reads one GVS unit package and returns, per row,
   the SHL record and model name for the model id, the bone name for the joint
   id (through that model's `.jnttbl` and `.nusktb`), and the effect name for
   each effect id (unit `006effect` package, then common `1587139A`). An id
   that does not resolve is an error, not a blank.
3. Editor. In the GVS param modal the vernier view shows those names next to
   the ids, with a bone picker for the joint id and an effect picker for the
   effect ids. Clicking a name opens the SHL editor, the joint table editor at
   that row, or the Effect tab at that member. Tooltips give the meaning,
   scale and offset rules. The 27 group columns become one group chip list.
4. Validation. `crates/gvs/src/model_validation.rs` checks every row: model id
   in the SHL, joint id in that model's joint table, effect ids in the unit or
   common effect archive, ids sorted and unique, at most 128 rows.
5. Tests: label round trip, resolver on the real package (env-gated), editor
   component tests for the links and pickers.
