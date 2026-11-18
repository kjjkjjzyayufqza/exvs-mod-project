# AGE-2 body_px phoenix textures

Status: applied (2026-10-23)
Pack: `E:\XB\mod\002chara\033gndage_002gnage2_001`
Model: `models/033gndage_002gnage2_001_body_px`
Skill: `.cursor/skills/exvs-unit-body-px-pack/SKILL.md`

`pbr1Mtl` keeps the original AGE-2 `033gndage_002gnage2_001_pbr1_*` paths.
Only a material label containing `phx` (`PHX_hg.002`, arms and `body_px_phx_shin`) uses the phoenix maps. `DiffuseCubeMap` stays `../../../share/textures/barispecular00_cubemap`.

## Source PNGs

Zip: `E:\research\blender\phoenix\textures\TextureMaps_2048x2048.zip`

Renamed next to that zip:

| Zip entry | PNG |
|---|---|
| `AlbedoMap_2048x2048_ThiagoCarneiro.com.png` | `phx_hg_basecolor.png` |
| `DiffuseColorMap_2048x2048_ThiagoCarneiro.com.png` | `phx_hg_diffuse.png` |
| `NormalMap_2048x2048_ThiagoCarneiro.com.png` | `phx_hg_normal.png` |
| `RoughnessMap_2048x2048_ThiagoCarneiro.com.png` | `phx_hg_roughness.png` |
| `AOMap_2048x2048_ThiagoCarneiro.com.png` | `phx_hg_ambientocclusion.png` |
| `MetallicMap_2048x2048_ThiagoCarneiro.com.png` | `phx_hg_metallic.png` |
| `EmissionMap_2048x2048_ThiagoCarneiro.com.png` | `phx_hg_emissive.png` |
| `HeightMap_…` / `BumpMap_…` | `phx_hg_height.png` / `phx_hg_bump.png` (identical) |
| `EdgeMap_…` | `phx_hg_edge.png` |
| `alphaMap_…` | `phx_hg_alpha.png` |
| `PackedTextureMap_…` | `phx_hg_packed.png` |

`phx_hg_packed.png` is an ORM pack: R = AO, G = roughness, B = metallic, A = 255. Those channels are already bound on their own ParamIds, so the pack is not the `Texture1` file.

Height, bump, edge, alpha, and the packed PNG have no `vsngCharaBasic` slot on this body. They stay as source PNGs and are not nutexb files.

## Nutexb

Directory: `E:\XB\mod\002chara\033gndage_002gnage2_001\textures`

Written by `pack_body_px --textures-only` through `card_icon_replace_from_png_with_dds_format`.

| File | PNG | Format | Why this format |
|---|---|---|---|
| `phx_hg_basecolor.nutexb` | albedo × 0.82 | `BC7Srgb` | Same as `pbr1_basecolor` |
| `phx_hg_specular.nutexb` | darkened base color | `BC7Srgb` | Nust `SpecularMap`. Same format as `pbr1_specular` |
| `phx_hg_diffuse.nutexb` | diffuse color | `BC7Srgb` | Same as `pbr1_diffuse` |
| `phx_hg_emissive.nutexb` | emission | `BC7Srgb` | Color map |
| `phx_hg_normal.nutexb` | normal | `BC7Unorm` | Same as `pbr1_normal`. Not sRGB |
| `phx_hg_metallic.nutexb` | metallic | `BC7Unorm` | Linear so the painted mask is the value the shader samples. Stock `pbr1_metallic` is `BC3Srgb`; that sRGB view crushes low metal values |
| `phx_hg_roughness.nutexb` | roughness | `BC4Unorm` | Same as `pbr1_roughness` |
| `phx_hg_ambientocclusion.nutexb` | AO | `BC4Unorm` | Same as `pbr1_ambientocclusion` |
| `phx_hg_roughnessandmask.nutexb` | roughness | `BC7Unorm` | `Texture1`. Same format as `pbr1_roughnessandmask`. The roughness image is the `Texture1` source, matching `docs/exvs2-custom-model-pbr-map-calibration.md` |

The normal PNG is almost flat (RGB std about 5.5 / 5.3 / 1.0 around 127, 127, 254). It faces the same way as AGE-2 `pbr1_normal` (blue channel stays near 255). It was not inverted and not amplified.

## Level match against AGE-2 pbr1 (2026-10-23)

Decoded `pbr1_basecolor`, `pbr1_roughness`, `pbr1_metallic`, `pbr1_specular`, and `pbr1_roughnessandmask` and compared them with the phoenix PNGs.

| Map | Compared with AGE-2 | Change |
|---|---|---|
| Metallic | Bright armor was metal 0. AGE-2 bright panels are about 67. The authored metal image correlates -0.96 with paint brightness, so it was the reverse of the suit. | Invert, then scale so bright armor lands on 67 |
| Roughness | Same polarity as AGE-2 (darker = smoother). White phoenix panels were smoother (median 51) than AGE-2 white armor (median 79). | Histogram-match onto `pbr1_roughness`. Not inverted |
| RoughnessAndMask | AGE-2 RGB follows roughness. Alpha is the opposite of that RGB (mean about 115). The packed file had alpha 255. | RGB = matched roughness. Alpha = inverse roughness, matched to the AGE-2 alpha |
| Base color | Brighter than AGE-2 white panels (luminance p95 about 255 vs about 207). | RGB × 0.82. Hue kept |
| Specular | Nust was using the full base color. AGE-2 specular is a darker copy of the paint (about 0.76 of base luminance). | New `phx_hg_specular` from the darkened base color × that ratio |
| Normal | Same facing as AGE-2. | Unchanged |
| AO | Both suits are mostly white in the crevice map. | Unchanged |

Authored PNGs before this pass are in `E:\research\blender\phoenix\textures\authored`.

## Numatb slots

Both profiles are the existing `body_px` files. `pbr1Mtl` is unchanged.

Nust `PHX_hg.002` (`vsngCharaBasic`):

| ParamId | Path |
|---|---|
| `DiffuseMap` | `../../textures/phx_hg_diffuse` |
| `NormalMap` | `../../textures/phx_hg_normal` |
| `SpecularMap` | `../../textures/phx_hg_specular` |
| `AmbientOcclusionMap` | `../../textures/phx_hg_ambientocclusion` |
| `Texture1` | `../../textures/phx_hg_roughnessandmask` |
| `RoughnessMap` | `../../textures/phx_hg_roughness` |
| `DiffuseCubeMap` | `../../../share/textures/barispecular00_cubemap` |
| `BaseColorMap` | `../../textures/phx_hg_basecolor` |
| `MetallicMap` | `../../textures/phx_hg_metallic` |
| `EmissiveMap` | `../../textures/phx_hg_emissive` |

Nust `SpecularMap` is `phx_hg_specular`, a darker copy of the base color at the AGE-2 specular-to-paint ratio. Maya `SpecularMap` stays on `phx_hg_metallic`, which is how stock AGE-2 maya is wired.

Nust `UseEmissiveMap` is set to 1 on the phoenix entry only. `pbr1Mtl` stays 0. The emission PNG is mostly black with a small orange signal (mean about 15, 6, 0).

Maya `PHX_hg.002` (empty shader label):

| ParamId | Path |
|---|---|
| `DiffuseMap` | `../../textures/phx_hg_basecolor` |
| `SpecularMap` | `../../textures/phx_hg_metallic` |
| `NormalMap` | `../../textures/phx_hg_normal` |
| `Texture1` | `../../textures/phx_hg_roughnessandmask` |
| `RoughnessMap` | `../../textures/phx_hg_roughness` |
| `AmbientOcclusionMap` | `../../textures/phx_hg_ambientocclusion` |

## Structure

`033gndage_002gnage2_001_structure.json`

The old `phx_hg_atlas` SubFileData row (index 161) now points at `phx_hg_basecolor.nutexb`. The other phoenix nutexb files are new SubFileData rows. Both `body_px` texture containers (`unk3=32`, `unk5=1`) list the original `pbr1` maps the untouched material still uses, plus the phoenix maps that profile samples. One file, one `fileIndex`, even when both containers list it.

`phx_hg_atlas.nutexb` is no longer referenced. The model folder count stays 8.

## Refresh

Debug only:

```text
cargo run --manifest-path src-tauri/Cargo.toml --example pack_body_px -- --textures-only
```

That rewrites the eight nutexb files and both numatb files. It does not reconvert the FBX, skeleton, mesh, jnttbl, or nuhlpb. A full `pack_body_px` run assigns the same slots when it rebuilds the materials from `body_normal`.

Repack after the level match: `ok files=177 bytes=34635643` to `tmp/body-px/0xDDD3E2A3.fhm2d`. The packer printed no error. The output name follows structure `HashName` `0xDDD3E2A3`.
