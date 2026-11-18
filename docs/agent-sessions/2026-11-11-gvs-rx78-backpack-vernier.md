# GVS RX-78 backpack: thruster flames on Boost_1..7

Scope: InRepoWork on the author's GVS unit `001gundam_001gundam_001`
(CUSA08379, archive `7C45E54C`): RX-78 body with the TAUC backpack. Goal: the
seven custom nozzle bones `Boost_1`..`Boost_7` emit thruster flames; 1 and 2
large, 3 medium, 4 to 7 small. Follows
[`2026-11-11-gvs-model-ingame-audit.md`](2026-11-11-gvs-model-ingame-audit.md).
Format reference: [`../mbon-gvs/gvs-vernier-table.md`](../mbon-gvs/gvs-vernier-table.md).

Inputs:

| What | Path |
| --- | --- |
| Unit package | `E:\XB\gvs_mod\002chara\001gundam_001gundam_001` (+ `_structure.json`) |
| Blender scene | `D:\output\gvs\gvs_gundam_body_replaced.blend` |
| FBX | `D:\output\gvs\gvs_gundam_body_replaced.fbx` |
| Material template | `D:\output\gvs\gvs_gundam_body_replaced.numatb-template.json` |
| Game | `E:\shadps4\PKG\GundamV` (mod folder `mod\7C\7C45E54C.bin`) |

Scratch work is under `tmp/gvs-vernier/` (gitignored), helper scripts in
`tmp/gvs-vernier/tools/`.

## 1. Read the current state

```powershell
$exe = "src-tauri\target\debug\exvs2_json.exe"
$pkg = "E:\XB\gvs_mod\002chara\001gundam_001gundam_001"
$body = "$pkg\models\001gundam_001gundam_001_body_normal"
& $exe inspect "$pkg\vernier_table_001gundam_001gundam_001.bin" --type vernier-table --pretty --summary
& $exe inspect "$body\001gundam_001gundam_001_body_normal.jnttbl" --type jnttbl --pretty
& $exe inspect "$body\001gundam_001gundam_001_body_normal__maya__.nusktb" --type nusktb
```

- `vernier_table`: 16 rows, all on the body (`hitgroupRef` `0x46EA22FB`), all
  on stock `ATH_V_MUNE_*` / `ATH_V_ASHI_*` bones.
- `shell_001gundam_001gundam_001.shl` record 0 (32-byte records after a
  16-byte header) is model `0x46EA22FB`, type 0, folder 0: the body. So
  `hitgroupRef` is the SHL model id.
- Body `jnttbl`: 67 rows for 67 bones (the earlier fix). The nine custom bones
  already have rows with CRC-32 ids: `TAUC_BACKPACK_MAIN` `0xF0200CC7`,
  `stick` `0x4FBB2AD2`, `Boost_1` `0xEAB76862`, `Boost_2` `0x73BE39D8`,
  `Boost_3` `0x04B9094E`, `Boost_4` `0x9ADD9CED`, `Boost_5` `0xEDDAAC7B`,
  `Boost_6` `0x74D3FDC1`, `Boost_7` `0x03D4CD57`. No joint table change was
  needed. `tools/joint_map.py` maps every id to its bone name and every
  vernier row to its bone.

## 2. What the effect ids are

`effectModelHash` was assumed to be an efxbn id. Checked:

```powershell
src-tauri\target\debug\gvs_tool.exe extract E:\shadps4\PKG\GundamV\archives\15\1587139A.bin tmp\gvs-vernier\common_effect
python -I tmp\gvs-vernier\tools\effect_links.py tmp\gvs-vernier\common_effect_structure.json <candidate names>
```

Every effect value in the table is the CRC-32 of an `.efxbn` effect name in
the common effect archive, for both slots: `vernier_001` / `002` / `003` in
`effectModelHash`, `vlight_001` and `vstrip_001` in `effectId`. The member's
node `link` carries that CRC-32. Ids and members are listed in the format
reference.

Scale usage in the Over Boost corpus (42 tables, `tools/vernier_corpus.py`):
`vernier_002` mostly 1.0, also 0.8 to 1.5; `vernier_011` up to 15 and
`vlight_001` up to 100 for special rows.

## 3. Engine checks (IDA, `ida-19880`, GVS `eboot.elf`)

Byte search for the field hashes (`ED 39 2D D3` bone, `36 D5 DB 0F` effect B,
`B6 B5 94 E6` effect B scale) led to the loader `sub_7A3360`:

- binary search over entry ids and field hashes: ids must stay ascending;
- nine data fields per row into a fixed array (`+8`, 36 bytes per row), group
  lists at `+4616`: at most 128 rows, unchecked.

## 4. Bone problems found

The flame runs along the bone's +X (stock backpack +X points down and back,
sole +X straight down). The seven Boost bones failed two ways:

- **Origin on the rim.** All seven bones are 1.885 long (Blender's default)
  and were snapped by their median, so the bone midpoint is the nozzle exit
  centre and the head (the emitter) sits about 0.94 off centre.
- **Wrong roll.** Only `Boost_1` had +X along the exhaust. `Boost_2` and
  `Boost_3` pointed 180° wrong (into the backpack), `Boost_4`..`Boost_7` about
  90° wrong (down or sideways).

Measured in the live Blender scene (read-only first). Nozzle meshes:
`Boost_1` `SARM_UP`, `Boost_2` `SARM_UP.001`, `Boost_3` `SARM_UP.002`,
`Boost_4`/`5` `SARM_DOWN`/`.001`, `Boost_6`/`7` `SARM_DOWN.002`/`.003`.
Exhaust direction: 2000 rays from the bone midpoint (`scene.ray_cast`, 30
units); the mean of the free directions, projected perpendicular to the bone
(the bone lies in the exit face). Centre nozzles were set to x = 0, side pairs
mirrored. Exit radius: median in-plane ray hit just inside the exit: about
1.1 to 1.75 (`Boost_1`), 0.74 to 0.9 (`Boost_2`), 0.76 to 1.09 (`Boost_3`),
0.25 to 0.5 (`Boost_4`..`7`); stock `ATH_V_MUNE_*` 0.13 to 0.32.

## 5. Fix in Blender

The scene was in armature edit mode. Edit bones were changed in place: head to
the old midpoint, same direction and length, roll so that +X is the exhaust.
The Blender bone frame is right-handed (x × y = z), so aligning z to
`exhaust × y` gives x = exhaust.

```python
import bpy
from mathutils import Vector
arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
eb = arm.data.edit_bones
exhaust = {
    "Boost_1": Vector((0.0, -0.196, -0.981)),
    "Boost_2": Vector((0.0, -0.306, -0.952)),
    "Boost_3": Vector((0.0, -0.233, -0.972)),
    "Boost_4": Vector((0.2125, -0.0665, -0.975)),
    "Boost_5": Vector((-0.2125, -0.0665, -0.975)),
    "Boost_6": Vector((0.212, -0.7655, -0.6075)),
    "Boost_7": Vector((-0.212, -0.7655, -0.6075)),
}
for name, e in exhaust.items():
    b = eb[name]
    y = (b.tail - b.head).normalized()
    length = (b.tail - b.head).length
    mid = (b.head + b.tail) / 2
    e = (e - y * e.dot(y)).normalized()
    b.head = mid
    b.tail = mid + y * length
    b.align_roll(e.cross(y))
```

| Bone | Old head | New head | Old +X | New +X |
| --- | --- | --- | --- | --- |
| `Boost_1` | (-0.015, 14.027, -17.179) | (-0.015, 13.103, -16.994) | (0, -0.196, -0.981) | (0, -0.196, -0.981) |
| `Boost_2` | (-0.003, 7.687, -15.740) | (0.004, 8.585, -16.028) | (0, 0.306, 0.952) | (0, -0.306, -0.952) |
| `Boost_3` | (0.011, 15.891, -9.860) | (0.007, 16.808, -10.079) | (0, 0.233, 0.973) | (0, -0.233, -0.973) |
| `Boost_4` | (0.646, 10.576, -16.626) | (1.566, 10.642, -16.430) | (0, -0.948, 0.319) | (0.212, -0.066, -0.975) |
| `Boost_5` | (-0.646, 10.580, -16.628) | (-1.566, 10.646, -16.432) | (0, -0.948, 0.319) | (-0.212, -0.066, -0.975) |
| `Boost_6` | (0.234, 7.595, -5.934) | (1.153, 7.717, -5.767) | (0, -0.809, 0.588) | (0.212, -0.766, -0.608) |
| `Boost_7` | (-0.234, 7.599, -5.937) | (-1.153, 7.720, -5.770) | (0, -0.809, 0.588) | (-0.212, -0.766, -0.608) |

No vertex is weighted to these bones and no motion animates them, so only
the skeleton changes.

Export (object mode, then back to edit mode), same settings as the earlier
FBX (no smoothing layer, no animation stack, leaf bones):

```python
bpy.ops.object.mode_set(mode="OBJECT")
bpy.ops.wm.save_as_mainfile(filepath=r"D:\output\gvs\gvs_gundam_body_replaced.boost-fix.blend", copy=True)
bpy.ops.export_scene.fbx(filepath=r"D:\output\gvs\gvs_gundam_body_replaced.fbx", use_selection=False,
    apply_unit_scale=True, apply_scale_options="FBX_SCALE_NONE", axis_forward="-Z", axis_up="Y",
    mesh_smooth_type="OFF", add_leaf_bones=True, primary_bone_axis="Y", secondary_bone_axis="X",
    armature_nodetype="NULL", bake_anim=False, path_mode="AUTO")
bpy.ops.object.mode_set(mode="EDIT")
```

The open `.blend` was not saved; the fixed scene is the copy
`gvs_gundam_body_replaced.boost-fix.blend`. The previous FBX is in
`tmp/gvs-vernier/backup/`.

## 6. Convert and replace the body

The real-data test converts the FBX with the app's stage and replace code on a
scratch copy of the package. `GVS_REPLACE_MATERIAL_TEMPLATE` (added here)
takes the Maya and Nust profiles and the numdlb material labels from the app's
template JSON instead of the package.

```powershell
Copy-Item -Recurse E:\XB\gvs_mod\002chara\001gundam_001gundam_001 tmp\gvs-vernier\pkg\
Copy-Item E:\XB\gvs_mod\002chara\001gundam_001gundam_001_structure.json tmp\gvs-vernier\pkg\
cd src-tauri
$env:GVS_REPLACE_PACKAGE = "E:\TAURI_PROJECT\tmp\gvs-vernier\pkg\001gundam_001gundam_001"
$env:GVS_REPLACE_FBX = "D:\output\gvs\gvs_gundam_body_replaced.fbx"
$env:GVS_REPLACE_MATERIAL_TEMPLATE = "D:\output\gvs\gvs_gundam_body_replaced.numatb-template.json"
cargo test --test gvs_static_mesh_stage_test real_body_fbx_replacement_follows_gvs_game_rules -- --nocapture
```

First run: blocked with `Target joint binding has no original GVS name/hash
proof: Boost_7`. Defect: the joint table written by the first replace holds
generated ids for custom bones, and a second replace demanded original-archive
proof for every target row, so no model with custom bones could be replaced
twice. Fix in `src-tauri/src/gvs/unit_model_modding/models.rs`: a target row
whose bone the original archive does not name and whose id equals the
generated id (`generated_joint_id`, CRC-32 of the name) is accepted; the bone
gets the same id again, or loses its row with the bone. Regression test
`custom_bone_joint_ids_survive_a_second_replace` in
`tests/gvs_unit_model_modding_test.rs` (failed before the fix, passes after).

Second run: 62 objects, 84093 vertices, 67 bones, no validation errors.
Against the user package only `..._body_normal__maya__.nusktb` changed;
`numshb`, `jnttbl`, `numdlb` and both `numatb` came out byte-identical, so the
template is the package's current material setup. The new skeleton matches
the Blender table above, and the Boost joint ids did not change.

## 7. vernier_table rows

Two rows per nozzle, copied from the stock `ATH_V_MUNE_L` rows (`0x71236A93`
`vernier_002` groups 0, 3 and `0x68385BD2` `vernier_001` group 7), then
`boneHash` and `effectScale` set. Row id = CRC-32 of
`001gundam_001gundam_001_<bone>_<effect>`.

```powershell
# tmp/gvs-vernier/vernier_boost_edit.json: 7 x (copyParamEntry + 2 setParamField) per effect
& $exe edit tmp\gvs-vernier\pkg\001gundam_001gundam_001\vernier_table_001gundam_001gundam_001.bin `
  --request tmp\gvs-vernier\vernier_boost_edit.json --output tmp\gvs-vernier\vernier_table_boost.bin --type vernier-table
```

Request shape (one nozzle, one effect):

```json
{"type": "vernier_table", "operations": [
  {"op": "copyParamEntry", "fromEntryId": 1898146451, "newEntryId": 2857682370},
  {"op": "setParamField", "entryId": 2857682370, "field": "boneHash", "value": 3937888354},
  {"op": "setParamField", "entryId": 2857682370, "field": "effectScale", "value": 3.0}
]}
```

| Bone | Size | Scale | `vernier_002` row (groups 0, 3) | `vernier_001` row (group 7) |
| --- | --- | --- | --- | --- |
| `Boost_1` | large | 3.0 | `0xAA54C5C2` | `0x335D9478` |
| `Boost_2` | large | 3.0 | `0x179EA90C` | `0x8E97F8B6` |
| `Boost_3` | medium | 2.0 | `0xCA087089` | `0x53012133` |
| `Boost_4` | small | 1.2 | `0xB77B76D1` | `0x2E72276B` |
| `Boost_5` | small | 1.2 | `0x6AEDAF54` | `0xF3E4FEEE` |
| `Boost_6` | small | 1.2 | `0xD727C39A` | `0x4E2E9220` |
| `Boost_7` | small | 1.2 | `0x0AB11A1F` | `0x93B84BA5` |

Scales follow the exit radii against the stock backpack (radius about 0.3 at
scale 1.0) and the requested tiers. The table now has 30 rows, ascending ids,
2976 -> 5048 bytes. The 16 stock rows are unchanged. To tune a flame, change
`effectScale` of both rows of that bone.

## 8. Validate, repack, deploy

```powershell
Copy-Item tmp\gvs-vernier\pkg\001gundam_001gundam_001\models\001gundam_001gundam_001_body_normal\001gundam_001gundam_001_body_normal__maya__.nusktb $body\
Copy-Item tmp\gvs-vernier\vernier_table_boost.bin $pkg\vernier_table_001gundam_001gundam_001.bin
src-tauri\target\debug\gvs_tool.exe validate-unit $pkg
src-tauri\target\debug\gvs_tool.exe repack-unit $pkg tmp\gvs-vernier\out\7C\7C45E54C.bin --source-root E:\shadps4\PKG\GundamV
Copy-Item tmp\gvs-vernier\out\7C\7C45E54C.bin E:\shadps4\PKG\GundamV\mod\7C\7C45E54C.bin
```

- `validate-unit`: valid, no errors. `repack-unit` needs the output named
  after the original archive (`7C45E54C.bin`).
- Deployed archive: 121699479 bytes, sha256 `a9c7030d…eef820` (previous
  `3a628cba…c3fdc7`, +2072 bytes = the vernier table growth).
- The game was running but not in the foreground and did not hold the archive
  open; it reads the new file the next time it loads the unit.

Backups in `tmp/gvs-vernier/backup/`: previous FBX, template, package body
model folder and vernier table, previous archive `7C45E54C.before-vernier.bin`.

## 9. Follow camera a little higher and farther

The backpack reaches about 30 units behind the body and its cannons about
y = 45, while the battle follow camera sat 41 behind and 8.4 high. The author
asked for the camera "a little" higher and farther.

The follow camera is set in `param/characterparam.bin` (not MSC): six fields,
the same as Over Boost
(`docs/param-research/2026-09-20-unit-third-person-camera-owner.md`). The GVS
eboot reads all six hashes in one reader (byte hits `0x6AD277` to
`0x6AE13D`). RX-78 has one row (`entryId` 454209149), so no script row swap
applies. A first build raised each value about 10 % (sha256 `f57e9d85…`);
the author then asked for about 50 %, so the final values are the originals
times 1.5:

| Field | Original | +10 % (superseded) | Final (+50 %) |
| --- | --- | --- | --- |
| `targetRelativeCameraBackDistanceNormalElevation` | 41 | 45 | 61.5 |
| `targetRelativeCameraBackDistanceHighElevation` | 15 | 16.5 | 22.5 |
| `targetRelativeCameraHeightNear` | 8.4 | 9.2 | 12.6 |
| `targetRelativeCameraHeightFar` | 5.2 | 5.7 | 7.8 |
| `targetRelativeCameraHeightHighElevation` | 4.0 | 4.4 | 6.0 |
| `cameraVerticalHeightCorrection` | 0 | 0 | 0 (unchanged) |

```powershell
# tmp/gvs-vernier/camera_edit.json: five setParamField ops on entryId 454209149,
# applied to the original file (backup) so the factor is relative to stock.
& $exe edit tmp\gvs-vernier\backup\characterparam.before-camera.bin --request tmp\gvs-vernier\camera_edit.json `
  --output tmp\gvs-vernier\characterparam.camera.bin --type characterparam
Copy-Item tmp\gvs-vernier\characterparam.camera.bin $pkg\param\characterparam.bin
```

Only those five fields differ (whole-row comparison). Then section 8 again:
`validate-unit` valid, `repack-unit`, deploy. Archive 121699479 bytes,
sha256 `8aebb4b8…c965aa` (supersedes `a9c7030d…` and `f57e9d85…`). Backup:
`tmp/gvs-vernier/backup/characterparam.before-camera.bin`. To tune further,
change the same fields; distance moves the camera back, the heights raise it.

Special-move and win/lose cut-in cameras are a different path: MSC
`sys_53(0x4, clip hash)` plus the shared camera tables (GVS Camera tab,
`002chara/000common_000common_001` members 27-30). The GVS script call is not
checked.

## 10. Not verified

- No battle was run: the flames, their size and which states fire groups 0, 3
  and 7 are not seen in game yet. If a flame looks too large or small, edit
  `effectScale` of that bone's two rows; if one points wrong, fix the bone
  roll in Blender and repeat sections 5 to 8.
- The new follow camera framing is not seen in game either.
- The readable-field editor plan is in the format reference, not built.
