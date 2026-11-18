# GVS RX-78 body load crash

Scope: InRepoWork on the author's GVS unit `001gundam_001gundam_001`
(CUSA08379, archive `7C45E54C`). The body is
`models/001gundam_001gundam_001_body_normal` with a TAUC backpack added in
Blender. No later-than-OB title was researched. The in-game check is the
author launching shadPS4; this session did not launch the game.

The log never names the container. Every failure below is
`resourceSub` plus either `0xc0000005` or `std::out_of_range`, then
`Unreachable code` / `0xa0020008`. Several real file defects produced that
same `out_of_range` line. Only the last one was confirmed by the crash
stopping.

## Confirmed cause

The runtime Nust profile used Smash/ssbh parameter ids that this body's
`vsngCharaBasic` set does not use:

| Written id | Number | Stock RX-78 slot |
| --- | --- | --- |
| `UseMetallicMap` | 360 | `UseSpecularMap` (48) |
| `BaseColorMap` | 361 | `DiffuseMap` (30) |
| `MetallicMap` | 363 | `SpecularMap` (31) |

Stock `body_normal` Nust stops at `CustomFloat9` (201). `pbr3Mtl` already
binds `NormalMap`, `RoughnessMap`, `Texture1`, and `AmbientOcclusionMap`, so
those ids are in range. `BaseColorMap` / `MetallicMap` are not on any stock
entry of this body. The loader indexes the character parameter table by
`param_id`. 360 is past the end of that table, so `resourceSub` throws
`std::out_of_range`.

The ids were renamed on the Nust file only (Maya did not carry them), the
texture strings were left as they were, and the unit was repacked at
2026-11-11 00:10:17 to
`E:\shadps4\PKG\GundamV\mod\7C\7C45E54C.bin` (121,828,479 bytes, sha256
`f40f8427dd9cd85b4072fdf30e828736abebc460e2c2f6021cb5d903797a6fe7`). The
author then reported that the game no longer crashed.

Do not copy an Over Boost or Smash Ultimate character template onto a GVS
body. GVS stage ports do use `BaseColorMap`; this character body does not.
`ssbh_data` `MatlData::write_to_file` promotes MATL 1.5 to 1.6. GVS body
materials stay 1.5 through `Matl::V15` (`write_gvs_material` in
`src-tauri/src/gvs/model_preview.rs`).

## Where the files are

| Role | Path |
| --- | --- |
| Loose package | `E:\XB\gvs_mod\002chara\001gundam_001gundam_001` |
| Body folder | `...\models\001gundam_001gundam_001_body_normal` |
| Packed mod | `E:\shadps4\PKG\GundamV\mod\7C\7C45E54C.bin` |
| shadPS4 log | `E:\shadps4\user\log\shad_log.txt` |
| Stock extract | `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001/00/00` |
| Open scene | `D:\output\gvs\gvs_gundam_body_replaced.blend` |
| Backpack source | `D:\output\exvs2\TAUC_BACKPACK\TAUC_BACKPACK.blend` |

`mod/XX/HASH.bin` missing in the log is the patched loader falling back to
`archives/XX/HASH.bin`. Those lines are not the crash. The crash is the
thread that has just closed `mod/7C/7C45E54C.bin`.

## Debug sequence

### 1. Whole-body glow

The first packed body was described as super-bright. The Nust profile had
been filled from an Over Boost `vsngCharaBasic` fixture. Maps that did not
exist were pointed at the roughness texture, `UseEmissiveMap` was true, and
`EmissiveScale` was 4. Roughness was therefore sampled as the emissive map.

Stock GVS `body_normal` Nust, from the extract above:

- `pbr1Mtl` / `pbr3Mtl`: `UseEmissiveMap` false, no `EmissiveScale`. `pbr1`
  binds only `DiffuseCubeMap` and `DiffuseMap`. `pbr3` binds normal,
  roughness, diffuse, specular, `Texture1`, AO, and the cubemap.
- `emiMtl`: `UseEmissiveMap` true, `EmissiveScale` 10, cubemap only. No
  `EmissiveMap` texture. `CustomFloat0` 0, `CustomFloat1` 0.6,
  `CustomFloat2` 2.5, `CustomFloat8` 1.
- Maya binds the real emissive image. Nust for the eyes does not.

The glow rewrite turned emissive off for `pbr1`, `pbr3`, and `bpk1`, and
left `emi` able to emit. It did not change `BaseColorMap` / `MetallicMap`
back to `DiffuseMap` / `SpecularMap`. That leftover is pit 6.

### 2. Access violation after `../../textures/`

2026-11-10 22:45, `resourceSub`, `0xc0000005` at `0x5cd4ad7`.

Body texture strings had been rewritten to `../../textures/<stem>`. The mod
stores body nutexb files under
`textures/001gundam_001gundam_001_body_normal/0/<stem>.nutexb`, and backpack
maps as `textures/TAUC_BACKPACK_*.nutexb`. The following rewrite used bare
stems. `docs/mbon-gvs/gvs-unit-model-editor.md` says the canonical GVS
identifiers are `../../textures/<name>`, `../../../share/textures/<name>`,
and `/002chara/share/textures/<name>`, and that the manifest resolves them
even when the extract is nested. The 22:45 crash is the run that used the
relative form. It was not retested in isolation after the parameter-id fix,
so do not treat bare names as a new rule. The cubemap stays the shared
`barispecular00_cubemap` path.

### 3. `.numdlb` material list shortened to one file

2026-11-10 23:02 and again after a later pack: `std::out_of_range`, then
`0xa0020008`.

Stock `material_file_names` is a pair, and the order is the contract in
`docs/numatb-character-material-params.md`:

1. `nusubf/001gundam_001gundam_001_body_normal__maya__.numatb`
2. `./nusubf/001gundam_001gundam_001_body_normal__nust__.numatb`

The game reads slot 1 for the runtime profile. One entry makes that read
throw `std::out_of_range`.

`dae_to_ssbh.rs` writes a single `{base}__nust__.numatb`. GVS full replace
(`src-tauri/src/gvs/unit_model_modding/models.rs`) copied that list and
replaced the pair. Mesh-only replace already kept the old list. A 23:27
editor pack did it again after a manual repair at 23:05. The on-disk pair
was restored at 23:34. `models.rs` now keeps a non-empty target list on full
replace and, when a Maya file is on disk but missing from the list, inserts
`nusubf/<stem>__maya__.numatb` in front of `./nusubf/<stem>__nust__.numatb`.
The running editor does not have that until it is rebuilt.

This pit is real. It is not the crash that remained after the pair was
inside `7C45E54C.bin`. The 23:36 archive contained both strings once each
and still crashed at 23:37:19.

### 4. Seven backpack arms exported with no skin

`gvs_gundam_body_replaced.fbx` (22:21) had 55 `Skin` deformers and 62
meshes. `SARM_DOWN`, `SARM_DOWN.001`–`.003`, `SARM_UP`, and
`SARM_UP.001`–`.002` were plain meshes. In the open scene those objects had
every vertex in `ATH_SHIELDBACK` and no Armature modifier. Blender writes an
FBX skin cluster only from that modifier. `fbx_import.rs` reads
`mesh.skin_deformers` only, so the numshb had `riggingBoneCount` 0 and an
empty `parent_bone_name`.

`docs/agent-sessions/ssbh-lib-ida-audit/mesh.md`: vertex skinning uses the
rigging group; a mesh with skinning off is placed by `parent_bone_name`.
Both empty is not a bone in the 58-bone skeleton.

The 22:26 numshb was that export. Adding Armature modifiers, exporting
again (23:24 FBX, 62 skins, body vertex 0 unchanged at
`(0, 17.1265, 1.21917)`), and repacking produced a 23:27 numshb where all
seven arms weight to `ATH_SHIELDBACK`. The 23:37 crash still happened. The
missing modifier is a real export bug. It was not the remaining
`out_of_range`.

Armature scale in this scene is 0.01. Parenting must save `matrix_world`,
parent, then assign that matrix. Setting the world matrix to identity after
parenting shrinks the mesh. Linking `TAUC_BACKPACK.blend` and parenting onto
that armature also corrupted the linked mesh cache (tiny vertices after
reload). Do not re-append those datablocks to repair them.

### 5. Extra `colorSet0` — tested and rejected

Stock body `SHAPE_ROOTShape` and stock `wep_ball00` are Mesh 1.8. Buffer 1
is UV `sub 0`, `ColorSet` `sub 1`, and on most objects `HalfFloat2` `sub 0`.
Stride 32. Submesh 2 of the body drops `HalfFloat2` (stride 16). There is
no color slot 0. `dae_to_ssbh.rs` always emitted `colorSet0` and
`colorSet1`. The replaced body had both, and buffer 1 stride was 40.

Mesh 1.8 stores usage plus subindex, not the name. A readback of
`colorSet0` means color slot 0.

On 2026-11-11 00:06 the color slot 0 attribute was removed from all 62
objects. Readback was color slot 1 only, stride 32 or 16. The converter was
changed to emit only `colorSet1`. Repack size 121,828,479, sha256
`ec4d462baffc5036156ea7d1164eb789477a68b66c78c5646c1c8264b4cf13f5`.

The 00:07:43 log opened that exact size from `mod/7C/7C45E54C.bin` and
threw `std::out_of_range` at the same unwind `0x80a200eb`. Color slot 0 is
not the cause. The converter change still matches the stock body and was
left in place. It did not stop the crash.

### 6. Parameter ids 360 / 361 / 363 — confirmed

After pits 3, 4, and 5, the mesh, the two material filenames, and the arm
weights had all changed, and the log had not. The Nust bytes from 22:59 had
not. Dumping `ParamId` against the stock Nust showed the three ids in the
table above on `emiMtl`, `pbr1Mtl`, `pbr3Mtl`, and `bpk1Mtl`.

They were rewritten to `DiffuseMap`, `SpecularMap`, and `UseSpecularMap`.
Maya had none of the high ids. A second repack at 00:10:17 kept the same
length and changed the hash to `f40f8427…`. The author confirmed the game
no longer crashed.

`EmissiveMap` (33) is a normal id. Stock `emiMtl` does not bind that
texture; binding it was not what the successful run had to remove.

## Blender scene is not the latest backpack

`gvs_gundam_body_replaced.blend` (saved 2026-11-10 23:24) has no library
link to `TAUC_BACKPACK.blend` (saved 23:23). All 59 backpack meshes are
local. Later saves of the TAUC file do not update this scene.

Vertex hashes of local coordinates:

- The seven `SARM_DOWN` / `SARM_UP` objects match TAUC (`SARM_DOWN`
  `800a792c8a2e`, `SARM_UP` `06b864a03269`), including scale
  `(100, 74.8515, 100)`.
- The other 52 objects have the same vertex counts and the same atlas
  material, and different coordinates. `part1_baseColor__part0` is local
  size `(0.02087, 0.07173, 0.05872)` at scale 100 in TAUC, and
  `(0.20872, 0.50719, 1.53511)` at scale `(10, 10, 5)` in the GVS scene.

The FBX update only added Armature modifiers on the copies already parented
to the RX-78 armature and weighted to `ATH_SHIELDBACK`. It did not replace
those mesh datablocks from TAUC. That is why the packed body can match the
scene and still not match the latest backpack file.

## What to check before the next GVS body pack

1. Nust `param_id` values stay in the stock set. No `BaseColorMap`,
   `UseBaseColorMap`, `MetallicMap`, or `UseMetallicMap`.
2. `.numdlb` `material_file_names` has Maya at 0 and Nust at 1, using the
   `nusubf/` and `./nusubf/` strings above.
3. MATL version stays 1.5.
4. Every skinned mesh has an Armature modifier before FBX export. Vertex
   groups alone do not export a skin.
5. Color attributes are slot 1 only, matching `wep_ball00` and the stock
   body. Slot 0 was not this crash; do not treat it as one.
6. Replacing the model from the editor rebuilds the `.numdlb` material list
   from the converted source. Until the editor binary includes the
   `models.rs` guard, pack the repaired folder directly instead of running
   Convert model for replace again.
7. The GVS blend is not a live link. Copy mesh data from
   `TAUC_BACKPACK.blend` on purpose when the backpack itself changes.
