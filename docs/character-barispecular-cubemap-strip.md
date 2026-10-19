# Character cubemap strip turns a transplanted body dark

Status: asset mismatch measured on an XB character extract (2026-10-19).
Not an OB exe proof. Uniform names used below are the OB map in
`docs/numatb-character-material-params.md`. Footer fields are the v1.2
nutexb layout in `src-tauri/crates/gvs/src/nutexb.rs`.

## What went wrong

`002zgundm_002hyaksk_001` body materials were placed on
`023crosgn_009vigna2_001_body_normal`. The gold body read very dark.

The `__nust__.numatb` color values were not the cause. After the file was
re-saved into the destination body, every entry still had
`CustomColor0` = `(0, 0, 0, 0)`. That is the identity lerp for
`GBufferDiffuseMultiply` (weight in the fourth component is 0). Shader
labels stayed `vsngCharaBasic`. Texture paths still named the hyaksk maps.

The gold entries are the ones whose environment map changed shape:

| Entry | `DiffuseCubeMap` | `CustomFloat2` (`ReflectionScale`) |
|---|---|---|
| `pbr1Mtl`, `pbr2Mtl` | `../../../share/textures/barispecular00_cubemap` | `1` |
| `pbr1bMtl`, `pbr2bMtl` | `../../../share/textures/barispecular00_gld_cubemap` | `3` |

`pbr1bMtl` and `pbr2bMtl` are the reflective gold shell. Their albedo
multiply does not paint the gold. The gold cube does. A cube sampler
pointed at a file that is no longer six faces returns an empty
reflection, and those two entries go dark.

The re-save also changed `DiffuseSampler` `FilteringType` from `1`
(`Default2`) to `0` (`Default`). That flag is not this failure.

## The two nutexb files

Both character folders carried a copy of each cube. The source copies
are cubes. The copies sitting next to the destination body are a
vertical strip.

| File | Source (`002hyaksk` textures) | Copy next to `009vigna2` |
|---|---|---|
| `barispecular00_gld_cubemap.nutexb` | 512×512, 6 layers, format `0x4D7`, 2,097,808 bytes | 512×3072, 1 layer, format `0x4E5`, 2,097,376 bytes |
| `barispecular00_cubemap.nutexb` | same 6-layer cube | same 1-layer strip |

512×3072 is six 512×512 faces stacked into one image. `layer_count` is
1, so it is not a cubemap. The `__nust__` path is still
`../../../share/textures/…`. Packing the strip under that name, or
under the character `textures` name the extractor wrote, is what the
gold materials sample.

Keep the 6-layer `0x4D7` files. Do not replace them with the 1-layer
`0x4E5` strip.

## Separate failure: mesh names

Swapping only the `.numshb` into the destination body also binds
nothing, which draws the mesh black. That is independent of the cube.

The source `.numdlb` has one mesh object, `SHAPE_ROOTShape`, and five
subindexes:

| Subindex | Material |
|---|---|
| 0 | `emiMtl` |
| 1 | `pbr1Mtl` |
| 2 | `pbr1bMtl` |
| 3 | `pbr2Mtl` |
| 4 | `pbr2bMtl` |

The destination `.numdlb` has three different object names
(`SHAPE_ROOTShape.001`, `SHAPE_ROOTShape__sub1.001`,
`SHAPE_ROOTShape__sub2`) and no `SHAPE_ROOTShape` entry. The destination
`.numshb` in the compared folder was still the vigna mesh (1,758,952
bytes). The hyaksk mesh is 2,345,088 bytes and its five objects are all
named `SHAPE_ROOTShape`.

A body transplant has to take the source `.numshb` and the source
`.numdlb` together, and it has to keep the 6-layer cubes.
