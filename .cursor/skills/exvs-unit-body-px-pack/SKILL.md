---
name: exvs-unit-body-px-pack
description: Wire a body_px or repeated attached part in an OB unit pack, including SHLL instances, independent model/helper order, locator motion ownership, bind scale, and MSC restoration.
---

# EXVS2 unit body_px — FBX into an existing character pack

Use this skill when an exported character FBX must become a new model folder
inside an already extracted EXVS2 Over Boost unit pack (`models/`, `nuhlpb/`,
`textures/`, `shell_*.shl`, `*_structure.json`), then be repacked.

AGE-2 worked example (2026-10-23):

| Item | Path |
|------|------|
| FBX | `D:\output\exvs2\gundam_age2\033gndage_002gnage2_001_body_px.fbx` |
| Pack root | `E:\XB\mod\002chara\033gndage_002gnage2_001` |
| Structure | `E:\XB\mod\002chara\033gndage_002gnage2_001_structure.json` |
| Phoenix PNG dir | `E:\research\blender\phoenix\textures` (`phx_hg_*.png`) |
| Converter | `src-tauri/examples/pack_body_px.rs` |
| Repack proof | `tmp/body-px/0xDDD3E2A3.fhm2d` (177 files, 34635643 bytes, no packer error) |

That is a historical export proof, not the current pool count. Read the current
sidecar before editing; later integration had 176 files, then 183 after the
funnel import. Historical pool counts are not validation constants.

## Trigger

- User exported `*_body_px.fbx` and wants it in the AGE-2 / unit character folder
- User says convert FBX to SSBH / numatb / nutexb and update nuhlpb, structure JSON, and shell
- User says repack the character pack and report errors
- User says select the existing px body on a form transition or exclude an inherited part

## Do this

1. Inspect the existing shell/structure first. For runtime selection of an already
   converted model, skip conversion and texture regeneration; continue at Shell and
   Runtime integration below. Preserve the user's existing unpacked workspace.
2. For a new/changed FBX, use a debug build only. The converter writes the model
   folder, phoenix nutexb files, both numatb files, jnttbl, and nuhlpb:

```text
cargo run --manifest-path src-tauri/Cargo.toml --example pack_body_px
```

Texture-only refresh (do not reconvert the FBX):

```text
cargo run --manifest-path src-tauri/Cargo.toml --example pack_body_px -- --textures-only
```

3. Confirm the folder
   `models/033gndage_002gnage2_001_body_px/` contains:

- `…_body_px__maya__.nusktb`
- `…_body_px__maya__.numshb`
- `…_body_px__maya__.numatb`
- `…_body_px__nust__.numatb`
- `…_body_px.numdlb`
- `…_body_px.jnttbl`

4. Confirm `nuhlpb/033gndage_002gnage2_001_body_px.nuhlpb` and these
   `textures/phx_hg_*.nutexb` files: `basecolor`, `diffuse`, `normal`,
   `metallic`, `ambientocclusion`, `roughness`, `roughnessandmask`, `emissive`.
5. If the structure JSON and shell were not updated for this FBX, update them
   as below, then repack:

```text
cargo run --manifest-path src-tauri/Cargo.toml --example repack_fhm2d -- "<structure.json>" "tmp/body-px/033gndage_002gnage2_001.fhm2d"
```

A clean run prints `ok files=… bytes=…` and no `eprintln` error. The packer
renames the output to `0xDDD3E2A3.fhm2d` because the structure `HashName` is
`0xDDD3E2A3`.

## What the converter already does

`pack_body_px` calls `convert_fbx_file` (`YUp`, scale `1`). This AGE-2 FBX
reports `up=NoConversion`, 5 meshes, 99 bones. Mesh material labels were
`pbr1Mtl` and `PHX_hg.002`.

On-disk names differ from the converter's single base name. The example
rewrites `.numdlb` to:

- skeleton `…__maya__.nusktb`
- mesh `…__maya__.numshb`
- material files `…__maya__.numatb` then `…__nust__.numatb`

`flip_uv` is true (`v = 1 - v`).

Both numatb files are clones of `body_normal`. `pbr1Mtl` keeps the original
AGE-2 texture paths. A material label containing `phx` (the arm meshes and the
split shin mesh `body_px_phx_shin`) gets one nutexb per slot. Paths containing
`cubemap` or `barispecular` stay
`../../../share/textures/barispecular00_cubemap`. Shin triangles are the
body faces whose three vertices are dominated by `ATH_S_SUNEL` or
`ATH_S_SUNER`. Nust `shader_label` stays `vsngCharaBasic`. Maya
`shader_label` stays empty.

Slot assignment, color space, and the AGE-2 level match are in
`docs/age2-body-px-phoenix-textures.md`. Color maps are `BC7Srgb`. Normal,
metallic, and `Texture1` are linear. Roughness and AO are `BC4Unorm`.
Nust `UseEmissiveMap` is set on the phoenix entry only.

The authored metal map was the reverse of the paint. `pack_body_px` does not
invert it again. The PNGs already on disk are the matched versions. Originals
are in `textures/authored` next to those PNGs.

PNG to nutexb uses `card_icon_replace_from_png_with_dds_format`. The nutexb
lives in the pack `textures/` folder, not inside the model folder.
`body_normal` is the same: its structure texture containers point at
`textures\*.nutexb`.

## Structure JSON

Append `body_px` as the last child of the `models` folder (the folder whose
first model child is `body_normal`). Do not insert in the middle. Existing
shell `folder_index` values stay valid only if the new model is last.

One model child is this tree. `folderCount` counts direct children, so the
model folder count is 8:

```text
Folder count=8
  Item nusktb          unk2=10000000
  Folder unk3=32 unk5=1
    original pbr1 maps used by maya, then phx_hg_basecolor,
    phx_hg_metallic, phx_hg_normal, phx_hg_roughnessandmask,
    phx_hg_roughness, phx_hg_ambientocclusion
  EndMark endMarkCount=1
  Item maya numatb     unk2=21000000
  Folder unk3=32 unk5=1
    original pbr1 maps used by nust, the shared cube, then the
    phoenix maps including phx_hg_diffuse and phx_hg_emissive
  EndMark endMarkCount=1
  Item nust numatb     unk2=21000000
  Item numshb          unk2=30000000
  Item numdlb          unk2=40000000   Name=<model folder name, no .numdlb>
  Item jnttbl          unk2=50000000   fileType ".bin"
EndMark endMarkCount=1
```

The same phoenix nutexb uses one `SubFileData` index in both containers.
Do not leave `phx_hg_atlas` in either container after the split maps exist.

An `EndMark` is only `{"type":"EndMark","endMarkCount":1}`. Texture containers
are the folders with `unk3=32` and `unk5=1`.

The `.numdlb` Item `Name` must be the model folder name with no extension,
`033gndage_002gnage2_001_body_px`, same as `body_normal`. The Unit Model
editor uses that `Name` as `models\<Name>`. A `Name` ending in `.numdlb`
makes every file in the group look misplaced, and the open dialog says
"This looks like an older Unit Model extract."

Also append one `nuhlpb` Item (`unk2=00000000`, fileType `.nuhlpb`) as the last
child of the `nuhlpb` folder. Bump both parent `folderCount` values by 1
(AGE-2 went from 17 to 18). Add `SubFileData` rows at the next free `index`,
with `fileIndex` and `originalFileIndex` equal to that index. Set
`Fhm2dTotalCount` to the new `SubFileData` length.

`fileUrl` form: `.\033gndage_002gnage2_001\models\<folder>\<file>`.

## nuhlpb

`shell.slot_index` indexes the `nuhlpb/` list independently of model
`folder_index`. Older AGE-2 model/helper ordering differs; compare the original
archive before changing old indices. New px/funnel resources happen to use
matching model/helper slots 17/18 respectively.

Copy `nuhlpb/033gndage_002gnage2_001_body_normal.nuhlpb` onto
`…_body_px.nuhlpb` when the new skeleton still contains the bones named inside
the constraints (`SAKOTSU_*`, `KATA_*`, `MOMO_*`, `HIZA_*`, `ASHI_*`,
`ATH_IP_*`, `ATH_X_*`, `KOSHI`).

`nuHelperBoneRotateInterp*` strings are constraint names, not skeleton bones.
Do not treat them as missing bones and do not replace the file with an empty
`HlpbData` for that reason.

## jnttbl

`body_normal.jnttbl` is JNTT version 1, flag 1. Each record is
`(hash_id u32, bone_index u32)`. `hash_id` is the game bone-name hash.
`bone_index` is the index in that skeleton.

Rebuild by bone name: keep each `body_normal` hash, and set `bone_index` to
the index of that name in the new `.nusktb`. Drop hashes whose bone is gone.
For bones that exist only on `body_px` (the 14 `PHX_funnel*`), the real hash
function is not in this repo. `pack_body_px` writes `0xF0000000 | index`.
Those values are placeholders so the table can be packed. Do not describe
them as the game hash.

## Shell

`shell_033gndage_002gnage2_001.shl` is `SHLL`, version 100. Header 16 bytes:
version at `+4`, reserved at `+8`, record count at `+0xC`; then 32-byte records.
File size is `16 + count * 32` with no trailing bytes. Reading `+8` as the count
incorrectly rejects a valid shell; the vernier checker has a regression for this.

Append one record. Do not renumber older records.

| Field | body_px value |
|-------|----------------|
| model_type | 0 (main body) |
| folder_index | index of the new model in structure model order (17 when it is the 18th) |
| slot_index | same number, matching the new nuhlpb list index |
| unk1 | 0 |
| reserved | 0 |

Separate an authoring-name hash from a registered runtime model key. OB27 native
shell lookup (`sub_14062A3E0`, main map `sub_1405E9580`) resolves the SHLL key;
it does not require that key to equal a proprietary folder-name hash. Thus an
existing `model_id = 0x58505831` can be selected with `sys_4B(0, id)` once its
type/model/helper registration is verified. For a new key, check collision and
wire the same key in shell, MSC and model-bound tables. Do not block selection
while searching for a name-hash algorithm. This corrects the earlier skill's
claim that selection had to wait for a real name hash.

A custom registered JNTT key differs from a canonical bone-name hash. Values
explicitly mapped to existing bones can be used as lookup keys; do not pass raw
bone indices or claim the proprietary hash function produced them. AGE-2's
`0xf0000055`–`0xf0000062` map to the fourteen PHX locators; runtime presentation
still needs in-game confirmation.
See [runtime body wiring](../../../docs/agent-sessions/2026-10-24-age2-phoenix-body-px.md)
and `docs/agent-sessions/unit-model-editor/shl-format-analysis.md`.

## Runtime integration and inherited parts

Load `msc-research-index` and `msc-ingame-audit` for a script-coupled model change.
Verify ENTER, ACTIVE, EXIT, INTERRUPT and RESPAWN, including partial entry.

- Select the main shell and synchronize `global20` before starting model-bound
  effects/motions. Existing normal-form setup may be needed before px selection;
  a later inherited setup call can overwrite the body again.
- Audit common bone reset helpers and body-ID comparisons in return paths.
  Replace a hardcoded normal body only where the helper intentionally supports
  both forms; do not bulk-replace all normal-body literals.
- Preserve inherited joint IDs by matching bone names in each skeleton. AGE-2 px
  retains all 84 normal-body hashes, but small numeric joints can mean different
  bones on `body_tr`; matching the number alone is not compatibility proof.
- Excluding a part at transform entry is insufficient when shared equipment
  assembly or an attack mounts it again. Resolve every shell alias for the model,
  inspect direct `sys_4B` mounts plus dependent effect/part-motion calls, and guard
  those calls for the alternate form. Keep original-form resources and detach
  cleanup. AGE-2's normal shoulders required both common assembly and
  `func_1173`'s direct attack path; see the
  [shoulder exclusion record](../../../docs/agent-sessions/2026-10-24-age2-phoenix-no-katanomal.md).
- Stop alternate model-bound controllers before an exit overwrites the old form
  discriminator. Rebuild the destination body's original assembly on exit and
  respawn. Do not infer successful presentation from a clean packer run.
- A px model and inherited joints do not implement funnels. Keep new PHX joint
  placeholders and funnel models outside scope when the user defers that work.

Run the [FHM2D structure checker](../../../tools/check_fhm2d_structure.py) on the
source and staged pack. For vernier/model/bone dependencies, use
[the vernier check](../../../tools/check_vernier_bindings.py) and the
[controller reference](../msc-research-index/references/vernier-dust.md).

## Repeated parts and moving locators

Read the [funnel case](../../../docs/agent-sessions/2026-10-24-age2-phoenix-funnels.md).

- Distinct runtime instances require distinct SHLL keys, not model/helper
  copies. Keep the template as one instance and append thirteen aliases with
  identical remaining fields. Count is at `+0xC`; preserve previous records.
- `sys_4B(2, childId, parentJointKey, attachMotion, parentModelId)` takes the
  **parent's** JNTT key. Prove all references in the current target assets.
- Mount after equipment reconstruction: AGE-2 `func_891` covers all nine assembly
  variants. Original restores clear parts on exit/respawn. Avoid tick spawning.
- Check locator parents against mesh skinning owners. AGE-2 locators followed
  `MUNE1`, while pods follow `ATH_IP_KARM_L/R`. Reparent only the locators using
  `newLocal = inverse(newParentWorld) * oldWorld`; preserve world bind poses,
  original bones, indices, meshes and JNTT. Test a synthetic arm rotation, and
  retain/reapply this derived skeleton change after future body FBX exports.
- Compare raw mesh positions and root bind transform with FBX bone-local scale.
  The funnel root has 100x scale and axis rotation. An identity root attachment
  track maps vertices through inverse bind into authored locator space; verify
  bounds against FBX instead of guessing from Blender world dimensions.
- The common weapon clip has root offsets and uppercase names; the funnel uses
  `PX_GBL_RT`/`stick`. Use a matching static Anim 1.2 part clip. The installed
  Python library reads 1.2 but cannot write it: use the project writer or a
  checked stock-template edit, never substitute 2.0. Preserve funnel assets.
- A new attachment clip requires the motion pack as well as character and MSC.
  Validate/deploy all coupled packages. Mounting does not authorize firing logic.

### Blender source scale precedent

The source `phx_funnel.blend` originally had rig scale 1 and mesh world length
9.586212, while `age2_phoenix_mix.blend` uses rig scale 0.01 under the same
metric unit scale 1. This makes their authored local units differ by 100 in
world space. The 2026-10-24 source correction scales only the funnel's root rig
by 0.01; its parented mesh follows, giving length 0.09586212. Local geometry,
weights, bone rest matrices and topology stay unchanged. Do not scale both the
parent and child, or alter scene units as a substitute for resizing objects.
Back up both the saved file and any dirty live scene before saving the result;
reopen the saved blend in a background Blender to verify dimensions and binding.
An existing FBX is unchanged until explicitly exported again. This source-level
resize is separate from the previously installed game assets and their static
attachment action; do not add another guessed runtime scale compensation.

## Custom normal orientation on the funnel source

The 2026-10-24 funnel gray-back case was present in the source blend's custom
corner normals, not just in the converted numshb. Base-color-only views showed
the correct orange/gold on both sides. Mesh winding recalculation changed zero
faces, but 646 of 1039 nondegenerate triangles opposed their averaged custom
corner normals. Applying `(nx, -ny, -nz)` to the custom normals reduced that count
to zero, with median alignment 0.9977. The saved blend was reopened and checked;
geometry, topology, UVs, sharp edges, weights, bones, materials and scale matched
the pre-edit invariant signature. In-game results after manual export remain
untested.

Inspect source corner normals before blaming the converter. Face Orientation
and Shift+N concern winding; they alone do not prove custom shading normals are
correct. Preserve intentional smooth/sharp normals when a measured rigid-axis
correction suffices. The Y/Z sign change is specific to this case, not a general
normal-map inversion or an export preset. Back up saved and dirty live states;
when the user will export manually, save only the blend and do not replace FBX
or installed game assets.

## Arm mesh scale, if the user is still editing the blend

`PHX_arm_shoulder_*` and `PHX_arm_pod_*` in `age2_phoenix_mix.blend` have object
scale `(1,1,1)` and origin at the armature origin. Vertex positions are in
armature space. Change size by moving vertices around the bind bone head, by
the same factor as the size:

- shoulder L/R: `ATH_S_KATAL` / `ATH_S_KATAR`
- pod L/R: `ATH_IP_KARM_L` / `ATH_IP_KARM_R`
- shins inside `body_px`: `ATH_S_SUNEL` / `ATH_S_SUNER` (443 vertices each)

Object Mode scale leaves the weights unchanged and moves the mesh off the bone.
The 130% R then L pass used factor `1.3` around those bone heads. Thigh and
knee groups were not scaled.

## Do not

- Rebuild the whole structure from scratch. Append one model and one nuhlpb.
- Insert a new model in the middle, or move existing px after later additions.
- Point a cubemap slot at a 2D phoenix map.
- Encode `phx_hg_normal` as sRGB. The shader would treat the normals as color.
- Point every phoenix 2D slot at one atlas. Unmodified `pbr1Mtl` stays on
  `033gndage_002gnage2_001_pbr1_*`.
- Use `vsngCharaBasic` rules from the stage color-only skill. This is a
  character body.
- Claim the shell id or the `0xF0000000` joint hashes are the game's name hash.
