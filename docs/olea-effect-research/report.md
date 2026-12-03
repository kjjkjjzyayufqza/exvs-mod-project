# ALE (ALEO / OELA) → OB EFXBN — research report

Status date: 2026-10-19. Scope: the PS3-era ALE effect system of Maxi Boost (MB, arcade PS3)
and Maxi Boost ON (MBON, PS4), and its conversion into Over Boost (OB) EFXBN effects. All
three titles are inside the scope of `ACCEPTABLE_USE.md`; OB is the target.

This report is the entry point. Field-level detail lives in the files it cites:
`aleo-format.md` (byte layout), `aleo-runtime.md` (behaviour), `aleo-shaders.md` (MB
shaders and render state), `aleo-to-efxbn.md` (OB target and field map),
`common-resources.md` (MB common → OB common), `plan.md` (remaining work), `research-log.md`
(process).

**Direction (kjjkjjzyayufqza, 2026-10-19):** the goal is a port with minimal changes, not a faithful
recreation of the PS3 look. Converted effects may mix with OB effects; MB common resources
are replaced by OB common ones; MB resources without an OB equivalent are decided with
kjjkjjzyayufqza.

## 1. Summary

- **The ALE file format is fully accounted for.** Every byte of the 5,312 distinct MB ALEO
  files is assigned to a structure (0 unexplained bytes, 0 overlaps); the block order and
  the 32-byte alignment rule hold on every file. MBON's little-endian, 64-bit-offset variant
  resolves completely on the available samples.
- **Every element word has a meaning**, almost all of them tied to the MB function that
  reads it. Four fields have no reader in the MB effect code and can be ignored.
- **The OB target is fully named.** The 880-byte EFXBN block is the GPU structure
  `SEfxElementData`; DXBC reflection names every member, and the compute shaders plus the
  OB CPU code give the behaviour of every field the converter needs.
- **A conversion table exists for every ALE field**, with exact rules where the two systems
  match and stated approximations where they do not (§6).
- **Common resources:** 76 % of MB effects use the MB common pack; OB unit effects reference
  the OB common pack by hash, so swaps cost nothing. 10 MB common textures have the same art
  in the OB boot common package (44 % of all common-texture uses), 16 more swap by kjjkjjzyayufqza
  decision; models and the rest go into one shared pack (`common-resources.md`).
- **The converter exists and converts the whole MB corpus** (`ale_port`, §7): 336 unit /
  stage packs and the common pack, 5,308 EFXBN files, every one rebuilt byte-for-byte from
  its parse and every texture / model reference resolved. The in-game test is kjjkjjzyayufqza's.

## 2. Sources and method

| Source | Use |
|---|---|
| MB PCB dump (`EXMB.psarc` + 24 patch versions) | 337 effect packs, 5,340 ALEO definitions in the latest data, 18,497 elements |
| MB `GAME_final.elf` (PPC64 BE), isolated IDA copy | loader, relocators, emitter/particle classes, spawners, draw submit |
| MBON `CUSA15006` mapped ELF (x86-64), isolated IDA copy | RTTI class tree, spawn-shape function in readable form, OELA samples |
| MB shader pack `13EF382B` (69 `NSP3`, 874 Cg programs) | ALE shader features, render flags |
| OB `vsac27_Release.exe`, isolated IDA copy | EFXBN load, normaliser, key arrays, blend / rasterizer presets, drawer shader key |
| OB EFX compute-shader pack (44 DXBC shaders) | `SEfxElementData` and every runtime struct by reflection; exact behaviour by disassembly |
| OB `006effect` corpus (4,201 EFXBN, 36,737 blocks) | value distributions per element type |
| descatal FBRepacker / BoostStudio; PS Vita EXVS-Force data | MBON → FB pointer list; names only (Force uses IBMB, not ALE) |

Method, in short: structure from the loaders and relocators; semantics from the consumers
(decompiled where Hex-Rays copes, raw PPC scans where it does not); every claim checked
against the corpus. Local tools (not tracked, `local-note/olea-research/tools/`):

| Tool | Purpose |
|---|---|
| `aleo_layout.py <mb\|mbon>` | byte-coverage walker: claims every structure, reports gaps / overlaps |
| `element_xref.py` | element-word reads in decompiled MB functions, with alias tracking |
| `ppc_disp_scan.py`, `ppc_chain_scan.py`, `ppc_flag_masks.py`, `ppc_window.py` | raw PPC scans: displacements, pointer chains, flag masks, capstone windows |
| `dxbc_rdef.py`, `dxbc_asm_annotate.py` | DXBC reflection; disassembly annotated with field names |
| `efxbn_corpus_stats.py` | per-type flag / enum statistics over the OB corpus |
| `ppc_imm_scan.py` | immediate operands in PPC code (GCM method headers) |
| `mb_common_usage.py`, `ob_common_xref.py` | MB common-pack census; OB cross-pack references |
| `common_texture_dump.py`, `common_texture_match.py`, `common_model_match.py` | MB / OB common resources decoded and matched |
| `mb_effect_names*.py` | effect-name recovery (5,070 of 5,218 hashes named) |

## 3. ALE file format

### 3.1 Containers

An effect pack is an FHM node: one `EIDX` index (effect / texture / model lists, owner and
shared names), then the effect definitions, `NTP3` textures and `NDP3` (NUD) models. Effects
are addressed by CRC-32 of the upper-case `EFF_*` name; textures and models by CRC-32 of the
lower-case file name.

### 3.2 File layout

```
header            0x60 (MBON 0x6C)
element array     count × 0x1F8 (MBON 0x26C)
per element, in word order: key arrays, force records + blocks, child records,
                  colour / alpha keys, LOD records, texture records + their key arrays,
                  spawn-shape block + curves, emitter transform curves, Null child records
texture names     count × 32
model names       count × 32 (only when present)
```

MB: every block starts on a 32-byte boundary, gaps are zero. MBON: the same order; gaps hold
exporter leftovers. No block is shared between elements.

### 3.3 Header

File size, tag `ALEO` (MBON stores the same word little-endian: `OELA`), version 108/109,
effect scale (`+0x1C`, copied to every emitter), effect loop flag (`+0x20`), effect life ±%
(`+0x24/+0x28`), secondary-camera flag (`+0x0C`, five UI-like files), counts and offsets of
elements / texture names / model names. `+0x2C..+0x38` (preview distance, scale, flags,
background colour) and `+0x10..+0x18` are not read by the game.

### 3.4 Element (126 words)

| Group | Words |
|---|---|
| Kind | `w0`: 0 Point, 1 Line, 2 Free, 3 Billboard, 4 BillboardY, 5 Model, 6 Strip, 7 Null, 8 StripBillboard |
| Emitter timing | spawn count keys `w7→w8` ± `w9`, interval `w10±w11`, duration `w12±w13`, start delay `w20±w21`, flags `w16`, distance LOD `w80→w81` |
| Emission | shape `w89→w90`; directed mode `w66`; direction angles `w62→w64`, `w63→w65`; spread `w58→w60`, `w59→w61`; emitter offset / rotation / scale curves `w91..w108` |
| Particle life and end | life `w2±w3`, end mode `w17`, fade length `w19` |
| Motion | velocity curves `w34..w36→w37..w39` ± `w40..w42`; force curves `w67→w68` (gravity, local acceleration); rotation `w43..w45±w46..w48`; angular velocity `w49..w51`; orbit `w55..w57±w52..w54` |
| Size | base width / size `w24±w26`, base height / strip width `w25±w27`, multipliers `w28..w30→w31..w33` |
| Look | colour keys `w71→w72`, alpha keys `w73→w74`, blend `w75`, render flags `w76`, alpha-test ref `w77`, specular power `w18`, soft constant `w79`, pivot `w22/w23`, billboard depth offset `w1`, camera offset `w78`, near fade `w123` |
| Textures | set A (colour) `w84→w85`, set B (UV distortion) `w86→w87`, Model texture count `w82`, active record `w83` |
| Strip | history length `w4`, cross-section vertices `w5`, subdivision `w6` |
| Hierarchy | emitter child records `w69→w70`, Null child records `w124→w125`, child-only flag `w110`, transform slot `w88`, inherited transform parts `w109` |
| Model | `.nud` name `w111..w118` (CRC at load) |
| Culling | bounding sphere `w119..w122` |
| Legacy | `w14` (also the render-set distance), `w15` |

### 3.5 Sub-blocks

- Key arrays: `(u32 frame, f32)`, `(u32 frame, s32)`, colour `(frame, R, G, B)` 0..255,
  alpha `(frame, A)`; linear, clamped; particle curves are authored over the nominal life
  `w2`, emitter curves over emitter frames.
- Force records `{kind, block}`, blocks `{n, keys}`: kind 1 gravity, kind 2 acceleration
  along the particle's local axis.
- Child records (20 bytes): child element, mode (0 on owner end, 1 repeat, 2 once),
  interval, delay, attach.
- LOD records `(distance, percent, extra interval)`.
- Shape blocks: 1 segment, 2 sphere shell (two radius curves), 3 ring, 4 box.
- Texture records (0x80): file name → CRC, addressing, flips, four corner UVs in pixels,
  texture size, UV mode (scroll / cell sequence / random cell / static), scroll speed /
  wrap / angle, cell keys, model UV-scroll keys, emitter UV-offset keys.

## 4. ALE runtime model

- **Emitter**: waits `w20` frames, spawns `curve(w8)` particles every `w10 + 1` frames for
  `w12` frames, loops with `w16 & 0x10`, bursts once with `& 0x20`; transform from the curves
  `w91..w108` times the effect scale; children of `w69` start with it.
- **Spawn**: the shape gives a position; the direction is random, or with `w66 = 1`
  `Rx(A)·Ry(B)` with `A = w62 + U(±w58)`, `B = w63 + U(±w59)`; the particle leaves along +Y of
  that frame. With `w16 & 1` the particle stays in the emitter's space.
- **Particle**: velocity curves `w37..w39` (× random ratio × effect scale) integrated into the
  position each frame; force curves add to the velocity; rotation += angular velocity;
  Model and Line particles also orbit by `w55..w57`. Size = base (`w24/w25` ± %) ×
  multiplier curves (`w31..w33`). Colour and alpha from keys over life.
- **End**: `w17 & 3` decides when the emitter ends its particles (never / at emitter end or on
  stop / on stop only), `w17 & 4` kills instead of fading for `w19` frames, `w17 & 8/0x10..0x40`
  choose what the fade scales. The game's stop request (`sub_9C004`) carries modes 1–3.
- **Classes**: one constructor and one update per kind (table in `aleo-runtime.md` §4); the
  billboard family shares one update.
- **Draw**: shader id from `w76` and the texture count (`aleo-shaders.md`); blend from `w75`;
  depth / alpha test / culling from `w76`.

## 5. OB EFX target

- EFXBN = header + `effectCount × 0x370` blocks + control lookup (`{f32 key%, f32 value}`) +
  `SEfxTextureParameter` blocks (`0xB8`). A block is `SEfxElementData` minus its first 8
  bytes.
- Key arrays `{size, curveIndex}`: size 1 inlines the value, size > 1 registers a curve that
  the GPU samples as 16 evenly spaced points over the life.
- Time: one update = one frame; random spreads are relative `(1 ± r)` like ALE's ± %.
- Element types: 9 emitter (spawns its first child only), 1 billboard, 3 model, 5 strip,
  6 null, 8 light, 10 post effect, 11 field effect.
- Behaviour bits (`actionFlags`, `delete_settings`, `extraFlags`), billboard modes, follow-
  parent bits, blend presets (0 opaque, 1 alpha, 2 additive, 3 subtractive, 4 premultiplied),
  culling (0 none, 1 back, 2 front), texture parameters and the drawer shader key are
  documented with the shader / OB addresses that prove them (`aleo-to-efxbn.md` §6–§9).

## 6. Conversion rules

### 6.1 Exact or near-exact

| ALE | EFX |
|---|---|
| frames | frames (no rescale of time units) |
| ± p % | relative random `p / 100` |
| curve over nominal life `w2` | key `% = 100 · frame / w2` (emitter curves: `/ w12`) |
| colour / alpha 0..255 | ÷ 255, split channels |
| blend 0 / 1 / 2 | `blendState` 1 / 2 / 3 |
| kind 0 / 3 → camera-facing quad, 2 → free quad, 4 → Y-axis billboard | billboard (`actionFlags` 0 / `0x80` / `0x20`) |
| kind 5 / 6 / 8 / 7 | model / strip / strip / null |
| shape 0..4, directed `w66` | `spawnFormType` 0..4, directed 5 / 6 / 7 / 8 |
| direction / spread curves | `spawnFormKeyArrayInfo[2..3]`, `spreadX/Y` (emitter life %) |
| loop, no re-delay, burst | `actionFlags 0x1`, `0x200`, single spawn |
| base size ± %, size multipliers | `sizeBase`, `sizeRandom`, `scaleBaseX/Y/Z` |
| rotation, angular velocity | `rotationBase/Random`, `rotationSpeed` |
| texture corners, size, modes, flips | `SEfxTextureParameter` fields of the same meaning |
| texture addressing 0 wrap / 1 clamp / 2 mirror / 3 border | `addressing_mode`, same values |
| soft range `w79` | `softParticleRange` (same fade formula) |
| env-map strength `w18` (percent) | `reflectionPower` (percent) |
| child records | child elements with delay / interval / follow bits |
| end modes | `delete_settings` + `fadeTimeBase` + fade targets |
| depth test on, depth write off (corpus) | `zTestEnable = 1`, `zWriteEnable = 0` |

### 6.2 Converted with arithmetic

- **Velocity**: EFX multiplies speed by its scale curve, so each EFX speed sample = ALE
  velocity ÷ ALE size multiplier at the same life point.
- **Forces**: ALE and EFX both add the force curve to the per-frame displacement; the value
  copies (× effect scale) and is divided by the EFX scale Y / Z curve.
- **Effect scale** (header `+0x1C`): multiplied into sizes, speeds, shape extents and fade
  distances.
- **Curves**: EFX resamples every curve to 16 points; ALE curves with sharper detail are
  pre-resampled so the error is visible to the converter.
- **Strips**: EFX keeps at most 32 segments, so `stripSegmentInterval = ceil(w4 / 32)` with
  `stripSegmentLife = w4`.
- **Output × 2** (`w76 & 0x8000`): colour keys × 2.
- **Common textures**: OB size / MB size applied to the pixel corners; rotated matches permute
  the four corners (`common-resources.md` §3).

### 6.3 No EFX equivalent (dropped or approximated)

Orbit (`w55..w57`, 70 elements), PS3 render-set / layer selection (`w76` bits, `w14`),
transform slot ids (`w88`), strip cross sections above two vertices (`w5`), emitter transform
curves (folded into a static offset where flat), emitter-level UV offset curves, mode-1 "end
with the emitter", near fade by eye distance (EFX fades by plane distance), screen
refraction (`w76 & 0x200`), in-shader HDR blend (`w76 & 0x400000`), the specular exponent
(`w18` with `w76 & 0x10000 / 0x100000`; OB uses a fixed-roughness GGX), and the front / back
choice of `w76 & 0x100` (69 elements set `0x80`; they get back-face culling). The MB alpha
test (`w76 & 8`, reference 1) needs no field: OB effect shaders discard alpha below 0.01.

## 7. Converter design

Built as `src-tauri/src/ale_port/` with the CLI `ale_port` (`inspect`, `port`, `import`);
design, layout and gate results in `converter-design.md`. The steps:

1. **Read**: EIDX + ALEO with the MB or MBON profile of `aleo_layout.py`; reject anything
   the walker does not fully claim. Apply the registrar's skip rule to the `EIDX` records
   (`aleo-format.md` §2): a texture or model the game never registers converts the way the
   game draws it (unbound colour map; a model element becomes a null particle).
2. **Tree**: top-level elements (`w110 = 0`) become type-9 emitters with one particle child;
   child records become nested emitters; Null particles keep their per-particle children.
3. **Fields**: apply §6 per element; collect every curve into the control lookup and every
   texture record into `SEfxTextureParameter` blocks.
4. **Resources**: MB common files resolve through the match table of `common-resources.md`
   (OB common hash, no copy) or the shared pack; the rest: NTP3 → nutexb; NUD → effect model
   folder (NUMDLB / NUMSHB / NUSKTB / JNTTBL) through the MBON stage-port model path; hashes =
   CRC-32 of the converted stems.
5. **Write**: EFXBN header, blocks, control lookup, texture parameters; register textures
   before models before EFXBN in the pack (white-texture rule in
   `docs/efxbn-current-analysis-summary.md`).
6. **Gates**: re-parse the written EFXBN and rebuild it byte for byte; key-array rules
   (2..16 keys, 0 → 100, increasing); every reference resolves in the staged files or the
   boot common package with the shared pack; every approximation is a manifest note per
   element; kjjkjjzyayufqza tests in game.

## 8. Corrections made during the research

| Earlier reading | Correct reading | Evidence |
|---|---|---|
| `w37..w39` are particle scale | velocity curves | every class update integrates them into the position |
| `w28..w33` are per-class unknown curves | size multipliers (width / height / model X-Y-Z) | class constructors and updates |
| `w55..w57` are a second rotation | orbital angular velocity | Model / Line updates rotate the position |
| `w62/w63` are a speed range | direction angles | MBON `sub_AC8220` |
| `w16 & 1` is an extra transform update | particles stay in the emitter's space | spawners and updates |
| `w69→w70` are unknown 20-byte records | emitter child records | `sub_A4F1C` |
| set B is the Model's second texture | UV-distortion textures; the second colour texture is set-A record 1 | data (`w82 = 2 ⇔ w84 = 2`), `sub_A6730` |
| EFX `cullingType` 0 = back culling | 0 = no culling, 1 = back, 2 = front | nu → D3D11 table `0x141AA7C88` |
| ALE force curves act on the velocity (EFX curve = running sum) | they act on the position: a per-frame displacement, the same quantity as EFX gravity / direction curves | `sub_765A0` receives particle `+0x20` from every class update |

## 9. Open items

Settled in session 5: texture addressing (§6.1), soft range and env-map strength (§6.1),
depth / culling defaults (§6.3), frame step (1.0 per frame), strip limits (§6.2), the
common-resource match (`common-resources.md`). Settled in session 6: kjjkjjzyayufqza's
common-resource decisions, the converter (§7), stale `EIDX` records, NUD vertex-colour range.
Left (`plan.md`):

1. Visual fidelity. kjjkjjzyayufqza's in-game test (MB African Desert, session 8 delivery): the packs
   load and the effects play, but they look about 10% like MB. No converted effect has been
   compared with an MB render yet (`in-game-tests.md`, `plan.md` B8).
2. Triggers: how MB starts unit effects (unit scripts, bullet depiction) and the OB
   equivalents. Stage placements are mapped (MB `eff` lines → OB EFFECT rows, `int` repeats
   as a variant EFXBN; `aleo-runtime.md` §5a, `aleo-to-efxbn.md` §8a).
3. An MBON corpus run (the profile is implemented, the MB corpus is the one converted).
4. The default textures the two engines bind for an unbound colour map are not identified
   (MB `**(*(dword_1546C90 + 4) + 8)`, OB texture pool `+0x260` vtable slot 10); the converter
   relies on both being the engine's neutral texture. It matters for 2 elements of the MB
   corpus.

## 10. Evidence index

MB `GAME_final.elf`: loader `0x98C90`, element relocator `0x98054`, texture-record relocator
`0x97B94`, EIDX registrar `0x66190`, emitter start / update `0xA4F1C` / `0xA7754`, spawn by
kind `0xA71F4`, spawn shape `0xD7FCE8`, base particle constructor / update `0x6DC3C` /
`0x6C020`, force curves `0x765A0`, child nodes `0xA97A4` / `0xA98E4` / `0xA95B8`, stop API
`0x9C004`, draw submit `0xA54F0` / `0xA6730`, class updates `0x79C78` `0x792CC` `0x7B35C`
`0x77B4C` `0x77120` `0x704DC` `0xA8CF0`, draw batch `0xD37D0` / queue `0xD2094`, soft-range
upload `0xD44C8`, sampler translation `0x4A8F1C` with table `0xF71D60`, frame step init
`0x605A8` (manager `+0x1070 = 1.0`), effect tick `0x11438` → `0x5EBAC` → `0x9BAD8`.

MBON: OELA loader `AA4D30`, relocator `ABE210`, factory `AC4130`, spawn shape `AC8220`.

OB `vsac27_Release.exe`: block load `0x140145DF0`, normaliser `0x140146590`, key arrays
`0x1401466E0`, curve evaluation `0x14016C6E0`, drawer resources `0x140174B30`, blend presets
`0x1401774B0` / `0x140085A50`, rasterizer preset `0x140177660`, nu → D3D11 tables
`0x141AA7C80` / `0x141AA7C88` / `0x141AA7CD8` / `0x141AA7D18`, drawer shader key
`0x1401470F0`, sampler preset `0x1401777A0` → nu → D3D11 sampler `0x140086C30`. OB effect
pixel shaders (soft range, env map, highlight): `ps-2C838870E9437EC4`, `ps-C42E569AA2D75424`
in the local graphics research dump.
