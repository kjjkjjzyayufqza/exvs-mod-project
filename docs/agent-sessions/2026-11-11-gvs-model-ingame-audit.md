# GVS replaced body: in-game audit and fixes

Scope: InRepoWork on the author's GVS unit `001gundam_001gundam_001`
(CUSA08379, archive `7C45E54C`). Follows
`2026-11-11-gvs-rx78-body-load-crash.md`. The game was run in shadPS4 and
the GVS eboot was read in IDA (image base 0).

## Why the packed body crashed

The 01:28 pack crashed in `CBattleManager_InitializeThread` at eboot
`0xDCB28B` (`sub_DCB1E0`), which indexes the skeleton bone array through the
joint table rows.

- Replaced body `jnttbl`: declared 67 bones, 58 rows. The nine new backpack
  bones (`TAUC_BACKPACK_MAIN`, `Boost_1`..`Boost_7`, `stick`) had no row.
- All 31 stock `jnttbl` files of the package: declared = rows = skeleton bones,
  bone indices form a permutation.
- Code cause: `joint_bytes` in `src-tauri/src/gvs/unit_model_modding/models.rs`
  wrote `bone_count` from the skeleton but rows only for bones with a known
  game hash.
- Fixed: one row per bone. Id order: the replaced model's own id, the source
  model's id when the source is a proven original, the single id the original
  archive uses for that bone name, else CRC-32 of the bone name. Ambiguous ids,
  generated ids in `0..=0xFF` (engine joint slots) and collisions are errors.
- In game (2026-11-11): title screen and main menu load the rebuilt unit
  without a crash.

## Other defects found and fixed

| Defect | Evidence | Fix |
| --- | --- | --- |
| `colorSet1` written as zeros | Stock `colorSet1` equals `TextureCoordinate0` on every object: GVS RX-78 body 13577/13577, 58/58, 2672/2672, bazooka 683/683; OB ZZ body 8026/8026, 4343/4343 | `dae_to_ssbh.rs` copies UV0 into `colorSet1` |
| Color slot written as 0 | Mesh 1.8 stores usage + slot; ssbh_data numbers each usage by list position, so a lone `colorSet1` became slot 0 | Shared `restore_v8_attribute_slots`; the converter and `write_gvs_mesh` restore slots from attribute names |
| FBX import never welded | Key contained the FBX vertex index; exporters that write one vertex per corner imported unwelded (30465 vertices, stock 13577) and tangents were per face | `fbx_import.rs` keys corners by exact weight list instead of vertex index |
| Material texture outside its link folder | Crash `0xc0000005` at eboot `0x7B4AD7` (`sub_7B4AC0`, null resource in the material parameter binder) when a Maya entry referenced the cubemap that its kind 0x20 folder did not list | New validation error |

Validation (`crates/gvs/src/model_validation.rs`) now also rejects a joint
table whose rows do not bind every bone once, a joint table whose bone count
differs from its model skeleton, and a non-1.5 MATL (`sub_505E60` requires
`MATL` version `0x50001`). Unchanged original members only get a preservation
notice.

Corner normals of the author's FBX differ slightly at shared vertices (median
dot 0.9992), the Blender custom-normal precision loss. Exact-key welding
therefore merges only part of the body (30465 to 29575 vertices).

## Not a defect

GVS menus render units in a cold, pale-teal tone. The author confirmed this is
normal; do not chase it.

## Model group loader (IDA)

`ModelDataSet` setup `sub_DA3D70` walks a model folder by node kind: 0x10
skeleton (`sub_505320`), 0x20 texture link folder, 0x21 material
(`sub_505E60`), 0x30 mesh (`sub_507D30`, Mesh 1.7 to 1.9), 0x40 model
(`sub_508030`), 0x50 joint table. The material builder cuts each texture
string after its last `/` and compares the name with the model's textures.

## Remaining

1. FBX export (`src/page/SceneEdit/utils/fbxExportService.ts`,
   `src/components/ssbh-model-preview/meshFromSsbh.ts`): skinned preview
   geometry is de-indexed, so the GVS export writes one vertex per corner; the
   `uv2` layer comes from `HalfFloat2` instead of `colorSet1`.
2. GVS export writes V as `1 - V` but the import default is `flipUv: false`;
   a GVS round trip must tick the flip option.
3. Welding with a small normal tolerance would merge Blender round trips fully.
4. A real battle load was not tested; title and menu use the same battle
   manager thread that crashed before.

Follow-up: backpack thruster flames, the skeleton fix for the Boost bones and
the second-replace joint id fix are in
[`2026-11-11-gvs-rx78-backpack-vernier.md`](2026-11-11-gvs-rx78-backpack-vernier.md).

## Test loop

- Launch: working directory `E:\shadps4`, executable
  `E:\research\shadps4\Build\x64-Clang-Release\shadps4.exe --game E:/shadps4/PKG/GundamV\eboot.bin`.
  Log `E:\shadps4\user\log\shad_log.txt`.
- The title screen loads the unit about 20 s after launch. Keys posted with
  `WM_KEYDOWN` / `WM_KEYUP` work without focus; `k` then `l` reaches the main
  menu. `PrintWindow` with `PW_RENDERFULLCONTENT` captures frames.
- Scripts (gitignored): `tmp/gvs-fix/tools/gvs_drive.py`, `ida_dump.py`.
- Real-data regression: `GVS_REPLACE_PACKAGE=<scratch package copy>
  GVS_REPLACE_FBX=<fbx> cargo test --test gvs_static_mesh_stage_test
  real_body_fbx_replacement_follows_gvs_game_rules`.

## State on disk

- Deployed `E:\shadps4\PKG\GundamV\mod\7C\7C45E54C.bin`: sha256
  `3a628cba…c3fdc7`, the rebuilt body. Superseded by the vernier build
  (`a9c7030d…eef820`, see the follow-up).
- `E:\XB\gvs_mod\002chara\001gundam_001gundam_001`: body `jnttbl` and `numshb`
  replaced by the rebuilt ones; validation passes. Previous files are in
  `tmp/gvs-fix/backup/user-package-20261111`, the previous archive in
  `tmp/gvs-fix/backup/7C45E54C.user-20261111-0128.bin`.
