# ALE shaders (MB) and the PS Vita reference set

How MB draws ALE particles: where the shader programs live, how a shader is chosen from the
element's render flags, and what each shader computes. Evidence grades as in
`aleo-format.md`.

## 1. Where the programs are

| Item | Value |
|---|---|
| Pack | `13EF382B` (base data only; no patch replaces it) |
| Layout | FHM → one nested FHM → 69 `NSP3` containers |
| Programs | 874 shader ids, each a vertex + fragment `CgBinaryProgram` (profiles `0x1B5B` / `0x1B5C`, revision 6) |
| ALE programs | 39 ids `0x3F00xxxx` (particles, models) and the `0x3100000x` family (strips), all in `NSP3` #62 |
| Disassembler | Cell SDK `sce-cgcdisasm.exe` (`C:\usr\local\cell\host-win32\Cg\bin`) |

`NSP3` (big-endian): `"NSP3"`, `u32 size`, header to `0x20`, then entries
`{u32 shader_id, u32 program_count, offsets…, +0x18 u32 entry_size}` holding the Cg
programs. The ELF itself embeds only 16 UI/debug programs.

Local tools: `local-note/olea-research/tools/mb_shader_scan.py`, `nsp3_extract.py`,
`ale_shader_table.py`; disassembly in `local-note/olea-research/mb/shaders/ale_disasm/`.

## 2. Shader id = `0x3F000000 | feature bits` (code + disassembly)

The uniform cache `sub_D27A0` binds `ale_*` uniforms per id from fixed id tables
(`0xF68A40`…); the uniforms present in each disassembled program give the bit meanings:

| Bit | Feature | Evidence in the programs |
|---|---|---|
| `0x0010` | base: `texture A × vertex colour` | every id |
| `0x0002` | screen refraction: framebuffer sampled at a distorted screen UV | `ale_framebuffer`, `ale_distortion_uv` |
| `0x0004` | soft particle: fade by scene depth | `ale_depthbuffer`, `ale_soft_offset`, `ale_z_distance`, `_depth_factor` |
| `0x0008` | vertex lighting (ambient + one directional light) | `cEffectAmbLightCol`, `cEffectDirLightCol0/Dir0` in the vertex program |
| `0x0020` | texture B | `ale_texture_B` |
| `0x0040` | UV distortion of texture A by a scrolled distortion map | `ale_uvofs_texture_A`, `ale_uvscr_dist` |
| `0x0080` | UV distortion of texture B | `ale_uvofs_texture_B` |
| `0x0100` | output ×2 | fragment `MADH_m2` on the final colour |
| `0x0200`, `0x0300`, `0x0400`, `0x0500` | view-angle alpha fade (models), see below; the name `ale_specular_param` is misleading, nothing is added to the colour | `ale_specular_param` |
| `0x0800`, `0x0900` | environment map | `efx_envmap` |
| `0x1000` | alpha blend done in the shader in decoded HDR space (reads the framebuffer, writes alpha 1) | `ale_framebuffer`, no distortion |

Every fragment program ends with the same two-section HDR encode into the 8-bit target:
`out = sat((c − 0.1)/(1.3 − 0.1))·0.85 + sat((c − 1.3)/(3 − 1.3))·0.15`
(`cutValue_*`, `encodeValue_*` defaults). OB renders HDR natively, so a port drops this
step and keeps the linear colour (colour values above 1.0 are intentional brightness). The
OB effect shaders' ×0.5 is not compensated either (`aleo-to-efxbn.md` §5, research log
session 10): VSTG's OB versions of MB effects never carry it, and with it a ×2 element whose
keys are all above 127 saturates to white.

Strip family (kinds 6, 8): `0x31000001` base, `0x31000101` (×2), `0x31000002`
(refraction), `0x31000005` / `0x31000105` (soft), `0x31000006` (refraction + soft).

Vertex programs of the model family (disassembly `3F000110`, `3F000310`, `3F000410`, `3F000510`,
`3F000218`; `c[35]` = `ale_specular_param` = (power, eye), `c[42]` = `ale_color`):

```text
c      = |dot(normalize(worldPos - eye), normalize(worldNormal))|
fade   = 1                  ; base programs
       = c ^ power          ; 0x200, 0x300 (w76 & 0x10000)
       = saturate(1 - c ^ power) ; 0x400, 0x500 (w76 & 0x100000)
r0.a   = vertex.a * fade * ale_color.a
out    = (vertex.rgb, r0.a) * ale_color        ; ale_color.a applies twice
```

So a model draws its alpha key squared, and the "specular" bits fade the silhouette (`0x10000`) or
the part facing the camera (`0x100000`) instead of adding a highlight. Corpus (MB packs + Extreme
Gundam Mk-II + MBON common): the bits appear only on models, 1,152 and 16 elements, never together;
the power is 1..10. OB counterpart: `actionFlags & 0x2000000` with `blurFadePower`
(`aleo-to-efxbn.md` §5). MBON's PS4 programs were not disassembled; the two games share the ALE
data and the VSTG pairs below agree. Evidence for OB: the six MB packs paired by name with VSTG's OB
packs use that bit on these elements (Gyan `shield_001`, `muzzle_002`; Unicorn `aura_001`; Wing
Zero `wing_001`; God Gundam `slash_001`, `exp_001`), with `blurFadePower` 0.2..2.

## 3. Render flags → shader id (code: material builder `sub_A54F0`)

`w76` (`+0x130`) is the render-flag word. For Model elements (kind 5) the key is:

| Condition | Key bits |
|---|---|
| `w82 ≤ 1` (one texture) | `0x10`, or `0x50` when `w76 & 0x1000` (UV distortion of A) |
| `w82 == 2` (two textures) | `0x30`, or `0xF0` when `w76 & 0x1000` |
| `w76 & 0x2000` | `| 0x08` (lit) |
| `w76 & 0x8000` | `| 0x100` (×2) |
| `w76 & 0x200` | `| 0x02` (refraction) |
| `w76 & 0x400` | `| 0x04` (soft) |
| `w76 & 0x10000` / `0x100000` / `0x200000` | `| 0x200` / `| 0x400` / `| 0x800` (specular, specular 2, env map); `w18` (`+0x48`) supplies the specular power (env map: `w18 / 100`) |
| `w76 & 0x400000` | `| 0x1000` (in-shader HDR blend) |

Strips: `w76 & 0x600 == 0x600` → `0x31000006`; `& 0x200` → `0x31000002`;
`& 0x400` → `0x31000005` (`0x31000105` with `0x8000`); otherwise `0x31000001`
(`0x31000101` with `0x8000`).

Other `w76` bits read by the same function: `0x10` / `0x20` / `0x4000` choose one of three
view/projection matrix sets (`sub_5C6CC` copies matrices from manager `+4944/+5136/+5328`
by index) and the draw-layer index stored at material `+0x30`; `0x20000` / `0x40000`
compare the camera distance with `w14` (`+0x38`, typically 5.0) to switch that choice near
the camera; `0x80` keeps the emitter position out of the per-draw constants; `0x1200`
enables the emitter-level UV offset. Billboard corners use `w22` / `w23`
(`+0x58/+0x5C`, −1..1) as the pivot offset, and `w76 & 0x2000` swaps the billboard basis
(`sub_67234`). The point/billboard path (`sub_68954` → `sub_D37D0`) binds textures from
texture records `+0x20` / `+0xA0`; its exact key composition is the next item to trace.

## 3a. Render state (code: `sub_A6730` emitter, `sub_71E08` particle)

The emitter state word (`+344`, copied into the draw material `+0x28`) and the particle
state word (`+320`):

| Source | State bits | Meaning |
|---|---|---|
| `w75` (`+0x12C`) = 0 / 1 / 2 | `0xB001` / `0xB002` / `0xB003` | blend mode; corpus: 0 = alpha blend (smoke, explosions; 6,986 elements), 1 = additive (nozzles, muzzles, beams, flashes; 11,466), 2 = subtractive (dark balls, diffusion; 45). Labels from data, the GCM consumer is not traced. |
| `w76 & 0x2` clear | `| 0x100` | depth test on (bit set = off) — hyp; `w76 & 2` is never set in the corpus |
| `w76 & 0x4` (or emitter flag 8) | `| 0x200` | depth write — hyp; `w76 & 4` is never set, so only secondary-camera effects (header `+0x0C`) write depth |
| `w76 & 0x80` | `| 0x400` if `w76 & 0x100`, else `| 0x800` | face culling choice — hyp; set on 69 of 18,497 elements (34 models, 9 strips, 26 billboards) |
| `w76 & 0x8` | `| 0x1000000`, material `+0x50 = w77` | alpha test, reference `w77` (`+0x134`) |
| texture record `+0x20` = 1 / 2 / 3 | emitter `+340` = `0x22` / `0x11` / `0x66` | texture addressing, both axes: 1 clamp, 2 mirror, 3 border (0 = wrap); `aleo-format.md` §6 |

The emitter state word and sampler code are OR-ed into the draw batch built by `sub_D37D0`
(batch `+0x28` state, default `0x50020`; `+0x34` sampler, default 0; `+0x2C` shader id;
`+0x30` texture; `+0x50` alpha-test reference) and the batch is queued by `sub_D2094`. The
global pass presets (`sub_B9834`, cull presets `sub_BA084`) use the GL-style wrappers
`sub_D5A4xx` (`0xD5A448` cull face 1028 / 1029, `0xD5A458` cull enable, `0xD5A4D8` depth mask,
`0xD5A528` depth test); the per-batch consumer of `+0x28` was not traced, which is why the
depth and culling rows stay hyp. The port does not need them (`aleo-to-efxbn.md` §5).

## 4. PS Vita EXVS-Force reference shaders

`D:\vita3k\gundam解包\shader\` keeps the same feature set with readable names:
776 fragment bundles `.pp` (each a table of GXP variants) and 177 vertex programs `.vo`
(standard `GXP` with readable parameter names). Name tokens:

| Token | Meaning | PS3 equivalent |
|---|---|---|
| `C` | vertex colour | base |
| `T1`, `T2` | texture A / B | `0x10`, `0x20` |
| `TCs1`, `TCs2` | texture-coordinate scroll | `ale_uvscr` |
| `Dist` | UV distortion | `0x40` / `0x80` |
| `TM1p`, `TM2p` | texture mode per texture (not decoded) | — |
| `FOG` | fog | — |
| `SFT` | soft particle | `0x04` |
| `ATEqual/Greater/Less` | alpha test | — |
| `MDLPNC…`, `FOFF`, `LGT` | model vertex programs: position/normal/colour, fall-off (rim) colour, lighting | `0x08`, specular group |

Vertex parameters seen: `ViewMatrix`, `ProjectionMatrix`, `WorldMatrix`,
`OffsetPosition`, `DiffuseColor`, `FalloffParameter`, `FalloffColor`; fragment:
`ColorScale`. The Vita set confirms the feature list; PS3 Cg disassembly is the authority
for the maths.

## 5. What this means for EFXBN

Each ALE element becomes one EFXBN effect whose material must reproduce: blend preset
(from `w75`), texture A (+ B), UV scroll, optional distortion map,
soft-particle fade, ×2 intensity, refraction, and for models lighting/specular/env map.
The OB-side equivalents (EFXBN shader/material ids, texture parameter blocks) are mapped
next in `aleo-to-efxbn.md`.
