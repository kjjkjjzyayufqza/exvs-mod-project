# ALE (ALEO) → OB EFX (EFXBN) mapping

The OB effect system ("EFX 3rd", namespace `VDK::ENG`) is a GPU-compute successor of the
ALE system. Its per-element block is the structured-buffer type `SEfxElementData`
(880 bytes = the `0x370` EFXBN effect block), and the shader reflection names every field.
Many EFX concepts are one-to-one descendants of ALE fields (spawn shapes, key arrays,
life/interval with random spread, pivot, child arrays).

## 1. Evidence for the target layout

| Evidence | Where |
|---|---|
| `SEfxElementData` member names and offsets (DXBC RDEF reflection) | EFX compute shader pack `005renderinfo/shader/efx/vsng_shader_efx_list_3rd.nushdb` (44 compute shaders, e.g. `efxSpawnParticleCommon3rd`, `efxKineticParticleBillboard3rd`), parsed by `local-note/olea-research/tools/dxbc_rdef.py` |
| Struct size 880 = EFXBN block `0x370`; runtime offset = raw block offset + 8 | `docs/efxbn-current-analysis-summary.md` (OB `sub_140145DF0` copies `0x370` blocks into `0x410` runtime slots) |
| OB code agrees with the names: normaliser `sub_140146590` defaults runtime `+0x1FC` (= `softParticleRange`) to 8.0 and, for type 5, `+0x25C/+0x260` (= `stripTaleAlphaRate` / `stripHeadAlphaRate`) to 0.3; the 18 control references sit exactly on the 18 `EfxElementKeyArrayInfo` members | same summary; OB `vsac27_Release.exe` RTTI has `CShaderResourceScopedAccessor<SEfxElementData>` |
| Field semantics | 3Dmigoto HLSL of the compute shaders, annotated with field names (`tools/nushdb_decompile.py`, `tools/hlsl_annotate.py`; outputs local) |
| Exact loads and stores | Microsoft disassembly of the same shaders with every structured-buffer access named from the shader's own binding table (`tools/dxbc_asm_annotate.py`; 3Dmigoto's HLSL drops the source operand of stores) |
| CPU side (normaliser, key arrays, blend presets, shader key) | OB `vsac27_Release.exe` isolated IDB copy (`local-note/olea-research/ida/ob/`), functions listed in §9 |
| Value distributions | `tools/efxbn_corpus_stats.py` over the 4,201-file `006effect` corpus (per element type: flag bits, enum values) |

All offsets below are runtime offsets (`SEfxElementData`); the EFXBN raw offset is 8 less.

## 2. `SEfxElementData` (880 bytes)

| Off | Field | Off | Field |
|---|---|---|---|
| `0x000` | `level` | `0x16C` | `fadeTimeBase` |
| `0x004` | `childIndexSize` | `0x170` | `cullingType` |
| `0x008` | `childIndexArray[8]` | `0x174` | `zWriteEnable` |
| `0x028` | `elementType` | `0x178` | `zTestEnable` |
| `0x02C` | `lifeTimeBase` | `0x17C` | `blendState` |
| `0x030` | `lifeTimeRandom` | `0x180` | `drawRepositoryIndex` |
| `0x034` | `intervalBase` | `0x184` | `instanceAmountType` |
| `0x038` | `intervalRandom` | `0x188` | `drawAmountIndex` |
| `0x03C` | `numEmit` | `0x18C` | `enableSoftParticle` |
| `0x040` | `actionFlags` | `0x190` | `positionOffset` (float4) |
| `0x044` | `spawnFormType` | `0x1A0` | `delayEmitTimeBase` |
| `0x048` | `spawnFormLength[4]` | `0x1A4` | `emitAreaType` |
| `0x058` | `spawnFormKeyArrayInfo[4]` | `0x1A8` | `enableZSort` |
| `0x078` | `spreadX` | `0x1AC` | `deleteEffectId` |
| `0x080` | `spreadY` | `0x1B0` | `deleteEndScale` (float4) |
| `0x088` | `speedBaseX` | `0x1C0` | `lightAttenuationRadius` |
| `0x090` | `speedBaseY` | `0x1C4` | `lightingFlags` |
| `0x098` | `speedBaseZ` | `0x1C8` | `normalMapHash` |
| `0x0A0` | `scaleBaseX` | `0x1CC` | `worldGravityAccel` (key array) |
| `0x0A8` | `scaleBaseY` | `0x1D4` | `directionAccel` (key array) |
| `0x0B0` | `scaleBaseZ` | `0x1DC` | `worldWindApplyRate` |
| `0x0B8` | `colorR` | `0x1E0` | `stripSegmentInterval` |
| `0x0C0` | `colorG` | `0x1E8` | `stripSegmentLife` |
| `0x0C8` | `colorB` | `0x1F0` | `stripSegmentSplitNum` |
| `0x0D0` | `colorA` | `0x1F4` | `drawerID` |
| `0x0D8` | `internalElementDataIndex` | `0x1F8` | `worldWindApplyRateRandom` |
| `0x0DC` | `enableDataFlag` | `0x1FC` | `softParticleRange` |
| `0x0E0` | `speedRandom` (float4) | `0x200` | `cameraFadeRange` |
| `0x0F0` | `sizeBase` (float4) | `0x204` | `extraFlags` |
| `0x100` | `sizeRandom` (float4) | `0x208` / `0x20C` | `noiseDirectionMaxRot` / `noiseDirectionAreaRange` |
| `0x110` | `rotationBase` (float4) | `0x210` / `0x220` | `blurStartColor` / `blurEndColor` |
| `0x120` | `rotationRandom` (float4) | `0x230` / `0x234` | `blurEnableRange` / `blurFadePower` |
| `0x130` | `rotationSpeed` (float4) | `0x238` / `0x23C` | `lightType` / `lightBaseRadius` |
| `0x140` | `nudHandle` (model CRC) | `0x240` | `rotationSpeedRandom` (float4) |
| `0x144` | `textureHandle` | `0x250` | `cameraOffset` |
| `0x150` | `colorTextureParameterIndex[2]` | `0x254` / `0x258` | `postEffectType` / `postEffectBlendRate` |
| `0x158` | `uvTextureParameterIndex[2]` | `0x25C` / `0x260` | `stripTaleAlphaRate` / `stripHeadAlphaRate` |
| `0x160` | `centerPivotX` | `0x264` | `emitInterpolateDistance` |
| `0x164` | `centerPivotY` | `0x268` / `0x26C` | `noiseRotatePosOffset` / `zSortOffset` |
| `0x168` | `delete_settings` | `0x270` / `0x274` / `0x278` | `specialShaderType` / `reflectionPower` / `pass2BlendType` |

`0x27C..0x29C` model animation (`animationDelayFrame`, `animationLoopStartFrame`,
`animationLoopEndFrame`, `animationDeleteFrame`, `animationSpeedRate`, `animationHash`,
`animationBlendDeleteFrame`, `emitterLODType`, `animationStartFrame`);
`0x2A0` `boundingSphereInfo`; `0x2B0..0x2CC` `postEffectShapeRadius`,
`worldWaterApplyRate`, `numEmitCountRandom`, `depthEmissionRange/Power`,
`highlightPower`, `meshEmitterIndex/Count`; `0x2D0..0x2EC` field-effect parameters;
`0x2F0` `emitInterpolateType`; `0x2F4` `reserve_area[31]`.

`EfxElementKeyArrayInfo` = `{u32 size, u32 curveIndex}`: size 0 = no curve, 1 = constant,
more = curve stored in the float key table (EFXBN control lookup) and sampled by life
percent. These are the 18 "control references" of the EFXBN parser. §2a gives the exact
evaluation.

## 2a. Key arrays: file → runtime → GPU

The 18 key arrays are `spawnFormKeyArrayInfo[0..3]`, `spreadX/Y`, `speedBaseX/Y/Z`,
`scaleBaseX/Y/Z`, `colorR/G/B/A` (`+0x58..+0xD0`) and `worldGravityAccel`, `directionAccel`
(`+0x1CC`, `+0x1D4`). OB `sub_1401466E0` walks exactly these 18 at element load:

| `size` in the file | `curveIndex` in the file | Runtime |
|---|---|---|
| 0 | — | `curveIndex = -1`; the shader reads 0 |
| 1 | index into the control lookup | replaced by the **value** of that lookup entry (float bits stored in `curveIndex`) |
| n > 1 | index of the first of n lookup entries | the n entries are registered as one curve (`sub_14016C9D0`, deduplicated, reference counted) and `curveIndex` becomes its row in the key texture |

Control lookup entry = `{f32 key, f32 value}`, key = percent of the particle life (0..100).
The CPU evaluator (`sub_14016C6E0`, used for lights and post effects) multiplies the life
ratio by 100, returns the first value before the first key, the last value after the last key,
and interpolates linearly in between. The compute shaders sample the GPU key texture at
`u = ratio · 0.9375 + 0.03125`, `v = (row + 0.5) / 16384`: a 16-texel row per curve, i.e. each
curve is resampled to 16 evenly spaced points over the life and filtered linearly. A
converted curve with sharper features than 1/15 of the life is smoothed by that resampling.

The life ratio is `lifeCount / lifeTime` (`lifeTimeRatio · lifeCount / lifeTimeBase`), so EFX
curves are always authored over the particle's own life. ALE curves are authored in frames of
the nominal life `w2` (`aleo-runtime.md` §4) and must be rescaled: `key% = 100 · frame / w2`.

## 3. Element types (corpus: 4,201 OB EFXBN files, 36,737 blocks)

| `elementType` | Count | Meaning | Evidence |
|---|---|---|---|
| 9 | 10,658 | emitter (carries every spawn form) | spawn forms 0–10 all appear on type 9 |
| 1 | 6,860 | billboard particle | spawner turns emitter type 0 into 1 |
| 3 | 11,598 | model particle | ≈ the 11,703 resolved model CRCs; spawner 2 → 3 |
| 5 | 1,149 | strip particle | strip alpha-rate defaults applied to type 5; spawner 4 → 5 |
| 6 | 5,142 | null particle (no drawing; `SEfxNullParticleInstance`) | normaliser 6 → 7 |
| 8 | 910 | light | `lightType` = 1 on 670 of 910, `lightBaseRadius` / `lightAttenuationRadius` set; colour curves evaluated on the CPU (`sub_14016E400`) |
| 10 | 383 | post effect | `postEffectType` 1 / 2 and `postEffectShapeRadius` only here; the normaliser clears the loop bit unless `postEffectType == 2` |
| 11 | 37 | field effect | `fieldEffectType` non-zero on all 37; collected into a separate list at load (`sub_140145DF0`) |

Corpus rule for the shared header words: `instanceAmountType` is 2 and `drawerID` is 0 on every
block; `zTestEnable` is 1 except on 244 model/billboard blocks.

OB draws only raw types 1/3/5 (`sub_140145DF0`) and normalises type-9 wrappers by their
first child (1→0, 3→2, 5→4, 6→7), i.e. a wrapper becomes the emitter of its child's class.

## 4. Spawn shapes (HLSL `efxSpawnParticleCommon3rd`)

| EFX `spawnFormType` | Behaviour | ALE `w89` |
|---|---|---|
| 0, 5 | point; 0 = full random direction (two random angles in `[-π, π]`), 5 = directed (below) | 0 |
| 1, 6 | random point within ±`spawnFormLength[0]` / 2 on the local Y axis, random spin | 1 (identical) |
| 2, 7 | radius `spawnFormLength[0]` (on the shell; `emitAreaType` 1: inside, at `L·sqrt(u)`), random azimuth between `spawnFormKeyArrayInfo[0]` and `[1]`, random elevation ±π/2 | 2: `L` = the outer radius at the emitter start, azimuth 0..2π; inner ≥ outer / 2 → shell at the mean radius, else filled |
| 3 | cylinder arc: radius `spawnFormLength[0]`, random height within ±`spawnFormLength[1]` / 2, random azimuth between `spawnFormKeyArrayInfo[0]` and `[1]`, no elevation | 3 (identical: radius, height, angle curves) |
| 4, 8 | box of full extents `spawnFormLength[0..2]` (the shader halves them), one of six faces | 4 (full extents, unchanged) |
| 9, 10 | mesh emitter points (`SEfxMeshEmitterPoint`) | — |

Correction (2026-11-04, research log session 13): this table first said the two key arrays of
forms 2 / 3 are radius curves and the box takes half extents. The shader reads the radius (and
ring height) from `spawnFormLength`, the key arrays as an azimuth range, and halves the box
itself; VSTG's own stage effects write exactly that (`eff_209stage209_sand_001`: ring
`spawnFormLength [40, 0]`, azimuth 0..2π; ring `[10, 1]`, azimuth 0..0.96; sphere `[25, 0]`,
azimuth 0..π). Converter output before that date spawned every sphere / ring particle at the
emitter centre and boxes at half size; `ale_port spawn-merge` carries the fix into calibrated packs.
Spread (`spreadX/Y`) applies to every form, so an undirected ALE ring or box (uniformly random
direction, MBON `sub_AC8220`) gets spread π on both axes, and a directed ring keeps its spread
(no MB / MBON stage element has a non-zero base direction on a ring).

Direction (same shader): the emission frame starts from the emitter's `rotationBase` (Euler)
and the shape's angles. For forms 5, 6, 7, 8 and 10 it is then rotated by
`angleX = spawnFormKeyArrayInfo[2](t) + U(±spreadX(t))` and
`angleY = spawnFormKeyArrayInfo[3](t) + U(±spreadY(t))`, where `t` is the **emitter's** life
ratio at the spawn. This is exactly ALE's directed mode (`w66 == 1`, `aleo-runtime.md` §4a):
`w62 → [2]`, `w63 → [3]`, `w58 → spreadX`, `w59 → spreadY`, re-keyed from emitter frames to
percent of the emitter life. Forms 5 / 6 / 7 / 8 / 10 are the directed versions of
0 / 1 / 2 / 4 / 9 (shader lines `ieq … l(0, 5, 3, 9)` and `ieq … l(10, 7, 8, 6)` build the set
`{5, 6, 7, 8, 10}`); the ring (3) has no directed variant. The spread curves apply to every
form. So ALE shape 0 with `w66 == 1` becomes form 5, shapes 1 / 2 / 4 with `w66 == 1`
become 6 / 7 / 8.

`emitAreaType` (1 on 1,845 emitters): 1 places the particle at a random depth inside the
extent (box: a random offset below each face instead of on the face; radius shapes: radius
`sqrt(rand · L² / 2)` instead of the full length), 0 keeps it on the surface.

## 5. ALE → EFX field map

| ALE | EFX | Conversion |
|---|---|---|
| element kind 0/2/3/4 (Point, Free, Billboard, BillboardY) | billboard (type 1 under a type-9 emitter) | Point and Billboard → default camera-facing quad; Free → `actionFlags \| 0x80`; BillboardY → `actionFlags \| 0x20` (§7.1) |
| kind 5 Model + inline `.nud` name | model (type 3), `nudHandle` = CRC of the converted model stem | model converted to NUMDLB/NUMSHB |
| kind 6/8 Strip, StripBillboard | strip (type 5) | `stripSegment*` from `w4/w6`, width from `w25 ± w27 %` and the `w29 → w32` multiplier (rows below). Kind 8 is not a camera-facing strip: its only difference is the flag the constructor `0x7233C` sets at `+384`, with which the edge builder `sub_68DC8` takes the edge offsets through the emitter matrix as well; neither the kind-8 update `0x704DC`, that edge builder nor the segment writer `sub_69048` reads the camera, so `actionFlags 0x10000` (camera-facing width in `efxExtractDrawInfoStrip3rd`) stays clear |
| kind 7 Null + child records | null (type 6), `childIndexArray`, `childIndexSize`, `level` | child timing (mode/interval/delay/attach) → emitter `intervalBase`, `delayEmitTimeBase`, parent attach flag |
| `w2 ± w3 %` life | `lifeTimeBase`, `lifeTimeRandom` | frames unchanged; `lifeTimeRandom = w3 / 100` (same relative model, §6.1) |
| `w10 ± w11 %` interval | `intervalBase`, `intervalRandom` | `intervalRandom = w11 / 100`; ALE adds 1 frame to the interval (`aleo-runtime.md` §3) |
| `w7 → w8` particles per spawn, `w9` ± % | `numEmit`, `numEmitCountRandom` | curve → scalar (EFX has no count curve); `numEmitCountRandom` is an absolute ± count |
| `w12 ± w13 %` duration, `w16 & 0x10` loop, `& 0x20` burst, `& 0x04` | emitter `lifeTimeBase` / `lifeTimeRandom`, `actionFlags` | loop → `0x1`; `w16 & 0x04` → `0x200`; burst → one spawn (interval ≥ emitter life, no loop) **and the particle loop bit `0x1`**: ALE restarts a burst particle's age instead of killing it (`aleo-runtime.md` §3), so it lives until the stop request, which EFX delivers the same way (`delete_settings`, §7.2; a dead emitter does not end its particles). Without the bit a 1-frame burst model (projectile shells, stage backdrops) showed for one frame only (user in-game test 2026-10-26, Perfect Gundam mortar) |
| `w20 ± w21 %` start delay | `delayEmitTimeBase` | — |
| `w89`, `w90` shape | `spawnFormType`, `spawnFormLength`, `spawnFormKeyArrayInfo` | §4; ALE curves → EFX key arrays |
| `w58 → w60`, `w59 → w61` spread curves | `spreadX`, `spreadY` | emitter frames → percent of emitter life (§4) |
| `w62 → w64`, `w63 → w65` base direction angles, `w66 == 1` directed mode | `spawnFormKeyArrayInfo[2]`, `[3]`; directed form 5 / 6 / 7 / 8 | §4; with `w66 != 1` keep the undirected form 0 / 1 / 2 / 3 / 4 |
| `w34..w36 → w37..w39` velocity curves, `w40..w42` ± % | `speedBaseX/Y/Z` key arrays, `speedRandom` = `w40..w42 / 100` | both are in the emission frame; frames → percent of life; EFX multiplies speed by its scale curve (§6.3), so divide each sample by the converted size multiplier (`w28..w30` curves) |
| `w24 ± w26 %` base size (Point size, billboard width, Line size, Model uniform scale) | `sizeBase.x`, `sizeRandom.x` = `w26 / 100` | Model: `sizeBase.xyz = w24` with `actionFlags \| 0x10` |
| `w25 ± w27 %` billboard height / strip width | `sizeBase.y`, `sizeRandom.y` = `w27 / 100` | `w16 & 2` (square) → `actionFlags \| 0x10` |
| `w28 → w31`, `w29 → w32`, `w30 → w33` size multipliers | `scaleBaseX/Y/Z` key arrays | frames → percent of life |
| `w43..w45 ± w46..w48 %` | `rotationBase`, `rotationRandom` | radians kept; EFX random is absolute: `rotationRandom = base · w46/100` per axis |
| `w49..w51` | `rotationSpeed` | rad/frame in both systems (added once per update) |
| `w55..w57 ± w52..w54 %` orbital angular velocity | none | revolution of the particle about its origin has no EFX field; 70 elements use it |
| `w67 → w68` force curves | kind 1 → `worldGravityAccel` + `actionFlags \| 0x1000`; kind 2 → `directionAccel` + `actionFlags \| 0x4000` | both sides add the curve to the **displacement** every frame (ALE: particle position `+0x20`, `aleo-format.md` §5.2; EFX: `worldTranslation.y -= worldGravityAccel(t) · scale.y`, and `speed.z = speedBaseZ(t) · rate + directionAccel(t)` before the scale, not accumulated), so the values copy (× effect scale) and are divided by the converted scale Y / Z curve |
| `w69 → w70` emitter child records, `w124 → w125` Null child records | child elements (`childIndexArray`, `level`) under type-9 emitters | record delay → `delayEmitTimeBase`; mode 2 (once) → a single spawn, mode 1 → `intervalBase` = record interval, mode 0 (on owner end) → delay = owner life; attach 1 → follow bits `0x20000 \| 0x40000 \| 0x80000` on the child |
| `w110 ≠ 0` | element reachable only as a child | not placed at the effect's top level |
| `w16 & 1` particles in emitter space | `actionFlags \| 0x20000 \| 0x40000 \| 0x80000` (follow parent live) | clear: world space after spawn → `0x100000` (keep the spawn-time parent rotation), no live follow, **no** `0x200000`: every MB spawner normalizes the emitter rows before taking the rotation and sizes the particle by the definition header scale only, so an instance scale (a stage `eff` line's 200) never reaches particle size or speed (research log 2026-11-13). Corrected 2026-11-13: `0x200000` drew Satellite Io's fire 200 times too large |
| `w109` (always 7) | — | parent transform fully inherited in every file |
| `w119..w121`, `w122` bounding sphere | `boundingSphereInfo` (`+0x2A0`) | centre offset + radius; component order to confirm |
| `w123` near-camera fade | `cameraFadeRange` + `actionFlags \| 0x400000` + `extraFlags \| 0x1000` | ALE fades by eye distance, EFX by plane distance: approximate |
| `w78` camera offset (`w1` for billboard corners) | `cameraOffset` | same direction (toward the camera) |
| `w88` transform slot | none | attach points are handled by OB effect placement |
| `w4` strip history length, `w6` subdivision, `w5` cross-section vertices | `stripSegmentLife = w4`, `stripSegmentInterval = ceil(w4 / 32)`, `stripSegmentSplitNum = w6 + 1` | EFX keeps at most 32 segments (`min(32, life / interval)` in `efxKineticParticleStrip3rd`); MB `w4` reaches 150, so the interval grows instead. EFX strips are flat ribbons; `w5 > 2` (tubes, up to 20 vertices on kind 6) has no equivalent. Leave `actionFlags 0x8000` (tail alpha fade over `stripTaleAlphaRate`), `0x40000000` (head alpha fade over `stripHeadAlphaRate`) and `extraFlags 0x80` (stop adding segments on a parent-table state) clear: ALE has no such fields |
| `w79` soft-particle range (any kind with `w76 & 0x400`: `sub_A54F0` passes element `+0x13C` to `ale_soft_offset.x`) | `softParticleRange` + `enableSoftParticle = 1` | **copy unchanged**: both shaders fade alpha by `saturate((scene view depth − pixel view depth) / range)` with the scene depth linearised from the depth buffer (MB `3F000014` fragment program: `ale_z_distance.x / (d − ale_z_distance.y)`; OB `ps-2C838870E9437EC4`: `softparticle_value_minus_nq / (d − softparticle_value_q)`) |
| `w18` with `w76 & 0x200000` (env map, MB uses `w18 / 100`) | `lightingFlags \| 0x4`, `reflectionPower = w18` | both are percentages (OB multiplies by 0.01); OB also uses `reflectionPower` as the diffuse scale of lit models |
| `w18` with `w76 & 0x10000 / 0x100000` on models (view-angle alpha fade, `aleo-shaders.md` §2) | `actionFlags \| 0x2000000`, `blurFadePower`, `blurStartColor` / `blurEndColor` alpha 1, 0 (`0x10000`) or 0, 1 (`0x100000`) | MB fades by c^p, OB by 1 - (1 - c)^P with c = \|N·V\|: `P = -log2(1 - 2^-p)` makes them agree at c = 1/2 and equal at p = 1. Corrected 2026-10-31: these bits were mapped to the highlight, which left the models solid |
| model `w73→w74` alpha keys | `colorA` = key² | the MB model vertex programs apply `ale_color.a` twice (`aleo-shaders.md` §2); billboards and strips are unchanged |
| `w76 & 0x2000` lit | `lightingFlags \| 0x1` | vertex lighting in MB, per-pixel in OB |
| `w76 & 0x8000` output × 2 | colour keys × 2 | EFX colour keys are floats; OB halves effect colour unless `extraFlags & 0x2000`, in the same way for its own effects, so no further scale. Checked against VSTG's own OB versions of 69 MB effects (research log session 10): a port that also doubles for the halving is brighter than VSTG's constant colour in 200 of 233 model and 62 of 75 billboard channel pairs (at least 2× in 148 / 46, equal in 6 / 7); with that doubling the PG mortar shell (keys 255,180,135, ×2 bit) drew white in game |
| `w76 & 0x8`, `w77` alpha test | none needed | OB effect pixel shaders discard alpha < 0.01; the MB corpus uses reference 1 (fully transparent texels only) |
| header `+0x1C` effect scale | — | multiply sizes, speeds, shape extents and fade distances when converting |
| `w71 → w72` RGB keys, `w73 → w74` alpha keys | `colorR/G/B`, `colorA` key arrays | split channels, /255, frames → percent |
| `w22`, `w23` pivot | `centerPivotX`, `centerPivotY` | same range (−1..1); X copied, **Y negated** (`ale_port::convert::center_pivot`). MB `sub_67234` builds the corners from top = (1 − p)·h/2, bottom = −(1 + p)·h/2, so p = +1 hangs the quad below its anchor; OB `efxConstructDrawBufferBillboard3rd` moves the centre by +p·h/2, so p = +1 stands it above. Copying Y unchanged turned converted MBON nozzle flames inward (user in-game test 2026-10-25) |
| `w17` end mode, `w19` fade | `delete_settings`, `fadeTimeBase`, `deleteEndScale` | `w17 & 3 = 0` → `0x1` (live out the life); `& 3 = 1/2` with `& 4` → no stop bits (killed on stop); `& 3 = 1/2` without `& 4` → `0x2 \| 0x10000`, `fadeTimeBase = w19`, plus `0x20000` for `w17 & 8` (alpha) and `0x40000/0x80000/0x100000` for `w17 & 0x10/0x20/0x40` with `deleteEndScale = 0`. Mode 1's "end when the emitter duration is over" has no EFX trigger; `0x4` (die with the parent) is the nearest for `& 4` |
| `w75` blend 0/1/2 | `blendState` 1/2/3 | alpha → 1, additive → 2, subtractive → 3 (§7.4); MB shares 38 % / 62 % / 0.2 % match the EFX corpus shares |
| `w76 & 0x2/0x4/0x80/0x100` | `zTestEnable`, `zWriteEnable`, `cullingType` | `zTestEnable = 1`, `zWriteEnable = 0` (the corpus never sets `w76 & 2` or `& 4`); `cullingType = 1` (back) when `w76 & 0x80` — an approximation for 69 elements, the front / back choice of `w76 & 0x100` is not traced; otherwise a model element takes its NUD material cull mode (0 → 0, 0x405 → 1, 0x404 → 2, mixed polygons → 0 with a note; VSTG's ports agree in 69 of 80 matched models, `research-log.md` session 12), every other element 0 |
| `w76 & 0x400` soft | `enableSoftParticle`, `softParticleRange` | `softParticleRange = w79` (row above) |
| `w76 & 0x10/0x20/0x4000/0x20000/0x40000`, `w14` | none | PS3 view/projection set and draw layer selection; OB draws effects in one pass |
| `w91..w108` emitter offset / rotation / scale curves | emitter element: `positionOffset` (static), effect-instance transform | curves have no EFX counterpart on the element; bake or approximate |
| `w97..w102` static emitter rotation | rotation carrier: one-shot outer emitter (delay, `positionOffset`) → Null particle (type 6, `rotationBase` = the rotation, life 1, loop + follow position / rotation / scale, `delete_settings 0x1`) → the element's emitter (rotation, delay, offset 0) → particles | MB's emitter matrix rotates the particles (`sub_9ED34`; matrix `v·Rz·Rx·Ry`, `sub_D79338`); an EFX emitter's `rotationBase` only turns the emission frame (`efxSpawnParticleCommon3rd`), so particles keep their own orientation. A Null particle's rotation is inherited by its children (`efxKineticParticleNull3rd`, same order). The Null lives as long as the subtree when the subtree is finite, else it loops. User in-game test 2026-10-26: PG nozzle flames pointed 90° off before, correct after |
| `w80 → w81` distance LOD | child `emitterLODType` | ALE records are free-form; pick the EFX preset (500/300/200 start) closest to the first ALE threshold |
| texture set A (`w84 → w85`, colour; 2 records when `w82 = 2`), set B (`w86 → w87`, UV distortion, with `w76 & 0x1000`) | `colorTextureParameterIndex[0..1]`, `uvTextureParameterIndex[0..1]` | one `SEfxTextureParameter` per record; `color_map_hash` = CRC of the converted nutexb stem |
| texture record corners `+0x2C/+0x3C` (pixels), size `+0x4C/+0x50` | `uv_u[4]`, `uv_v[4]` (pixels), `texture_width`, `texture_height` | copy |
| texture record UV mode `+0x54`: 0 scroll, 1 cell sequence, 2 random cell, 3 static | `uv_pattern_type` 1 / 2 / 3 / 0 | scroll: `uv_scroll_speed = +0x58` (pixels/frame), `uv_scroll_direction = +0x60` degrees → radians, `uv_scroll_limit = +0x5C`; cell sequence: grid from the cell keys (`frame_time` = hold frames, `texture_setting_flags & 1` loop); random cell: pattern 3 with the cell grid |
| texture record flips `+0x24/+0x28`, addressing `+0x20` | `reverse_u`, `reverse_v`, `addressing_mode` | addressing copies unchanged: both use 0 wrap, 1 clamp, 2 mirror, 3 border (MB `byte_F71D60`, OB `sub_1401777A0` → `sub_140086C30`, §8) |
| texture record `+0x70 → +0x74` model UV scroll keys | `uv_scroll_model_speed_u/v` | EFX takes a constant: first key (or the mean over life) |
| texture record `+0x78 → +0x7C` emitter UV offset keys | none | constant offset folded into `uv_u/uv_v` when the curve is flat |
| shader features (`aleo-shaders.md`): ×2, refraction, distortion, lit, specular, env map, in-shader HDR blend | distortion → UV texture parameter, lit / env map / specular / ×2 → rows above, soft → `enableSoftParticle` | screen refraction (`w76 & 0x200`, framebuffer sampled at a distorted UV) and the in-shader HDR blend (`0x400000`) have no element field: dropped (an OB type-10 post effect is the only screen-space stand-in, not mapped) |

## 6. EFX runtime behaviour (compute shaders, exact)

### 6.1 Time and randomness

- One update = one frame. Emitter and particle `lifeCount` advance by exactly 1.0 per update,
  generator and delay counters drop by 1.0; the timesteps only gate whether the update runs.
  ALE frame counts carry over unchanged.
- Particle init (`efxInitializeParticleCommon_2_3rd`), with `U(a, b)` uniform:
  - `lifeTime = lifeTimeBase · (1 + U(-lifeTimeRandom, +lifeTimeRandom))`,
    `lifeTimeRatio = lifeTimeBase / lifeTime`;
  - `size = sizeBase · (1 + U(-sizeRandom, +sizeRandom))` per axis; `actionFlags & 0x10`
    copies `size.x` into `y` and `z`;
  - `speedRandomRate.xyz = 1 + U(-speedRandom, +speedRandom)` per axis,
    `speedRandomRate.w = 1 + U(±worldWindApplyRateRandom)`;
  - `rotation = rotationBase + rotationRandom · U(-1, 1)` and
    `rotationSpeed = rotationSpeed + rotationSpeedRandom · U(-1, 1)` (absolute radians).
- Emitter interval: `intervalBase · (1 + U(±intervalRandom))`; particles per spawn:
  `numEmit + U_int(-numEmitCountRandom, +numEmitCountRandom)`.
- ALE draws `value · (1 + r / 100)` with integer `r ∈ [-p, p]` (`aleo-runtime.md` §3), so every
  ALE "± p %" becomes an EFX relative random of `p / 100`.

### 6.2 Emitter (`efxKineticEmitterCommon3rd`, element type 9)

- An emitter spawns only `childIndexArray[0]`; a tree of several children needs one emitter
  per child.
- Delay: `delayEmitTimeBase` frames before the first spawn; while the delay runs the emitter
  does not age.
- Spawn when the generator counter reaches 0, then reload it with the interval; the spawn
  record carries the emitter's age ratio (`emitModLifeCount`).
- Distance LOD reads the **child's** `emitterLODType`: 1 = full count up to 500 units, linear to
  0 at 1,000; 2 = 300 → 600; 3 = 200 → 300. The factor scales the spawn count.
- `extraFlags & 0x8` + `emitInterpolateDistance`: when the emitter moved farther than the
  distance since the last frame, extra spawn batches are placed along the path, at most 3 / 5
  / 9 for `emitInterpolateType` 0 / 1 / 2 (ALE kind 3 `w16 & 0x100` gap filling).
- Mesh emitters (`meshEmitterCount > 0`) spawn one particle per mesh point, stepping by
  `spawnFormLength[2]`.

### 6.3 Particle (`efxKineticParticle{Billboard,Model,Strip,Null}3rd`)

- Each frame: curves sampled at the life ratio give `scale` (`scaleBaseX/Y/Z`, Y = X when
  `actionFlags & 0x10`), `color` (`colorR/G/B/A`) and the speed
  `speedRandomRate.xyz · speedBase{X,Y,Z}`. The speed is multiplied by `scale` before it moves
  the particle: `position += spawnSystem · (scale ⊙ speed)`. An ALE velocity must therefore be
  divided by the converted scale curve (both are resampled to the same 16 points).
- `rotation += rotationSpeed` per frame.
- Width / height at draw = `size.xy` × the axis lengths of the final transform (which include
  `scale` and, unless removed, the parent scale).
- A model particle draws only the **first mesh object** of its effect model; ALE draws every
  NUD polygon. A multi-polygon ALE model must be merged into one mesh object before the
  conversion (converter-design.md "Models"; in-game evidence in research-log.md, 2026-10-30).

## 7. Flag and enum words

Bit meanings below are from the shader and OB code paths quoted; counts are corpus blocks
that set the bit (billboard t1 / model t3 / strip t5 / null t6 / emitter t9).

### 7.1 `actionFlags` (`+0x040`)

| Bit | Meaning | Evidence |
|---|---|---|
| `0x1` | loop: on expiry the emitter restarts (status kept, delay re-applied unless `0x200`); a particle restarts at life 1 with its UV animation reset | emitter and particle kinetic |
| `0x10` | uniform size and scale (Y and Z follow X) | init `_2`, particle kinetic |
| `0x20` | Y-axis (cylindrical) billboard: keep the element Y axis, face the camera around it | `efxConstructDrawBufferBillboard3rd` |
| `0x80` | no billboarding: draw the quad with the element's own rotation | same |
| `0x100` | orient the particle in its emission frame (`spawnSystem` axes) before its own rotation | particle kinetic |
| `0x200` | do not re-apply `delayEmitTimeBase` on loop | emitter kinetic |
| `0x400` | multiply alpha by the parent's alpha (`SEfxElementParentData.colorAlpha`) | particle kinetic |
| `0x800` | shader feature key bit `0x2` | `sub_1401470F0` |
| `0x1000` | world gravity: `worldTranslation.y -= worldGravityAccel(t) · scale.y` each frame | particle kinetic |
| `0x2000` | stage wind: `worldTranslation += stageWindVelocity · worldWindApplyRate · speedRandomRate.w · scale` | particle kinetic |
| `0x4000` | add `directionAccel(t)` to the Z speed | particle kinetic |
| `0x8000`, `0x10000` | strip / model options (t5 826 / 771); `0x10000` = square quad (`max(width, height)`) in the billboard extractor | extractors |
| `0x20000` | follow the parent position live | particle kinetic (matrix build) |
| `0x40000` | follow the parent rotation live | same |
| `0x80000` | follow the parent scale live | same |
| `0x100000` | when not following the rotation: keep the parent rotation captured at spawn (else world axes) | same |
| `0x200000` | when not following the scale: keep the parent scale captured at spawn (else 1) | same |
| `0x8` | follow the parent completely (implies the three follow bits) | same |
| `0x400000` | near-plane camera fade over `cameraFadeRange` (together with `extraFlags & 0x1000`) | draw-buffer and extractor |
| `0x800000` | survive a soft stop request; the normaliser also clears the loop bit and `delete_settings & 2` | emitter kinetic, `sub_140146590` |
| `0x1000000` | shader feature key bit `0x100` | `sub_1401470F0` |
| `0x2000000` | view-angle colour: blend `blurStartColor → blurEndColor` by the angle between the view ray and the quad normal (`blurEnableRange`, `blurFadePower`); shader key bit `0x400` | draw buffer, `sub_1401470F0` |
| `0x4000000` | model draw option (t3 931) | `efxConstructDrawBufferModel3rd` |
| `0x8000000` | hold: the life counter stops at `lifeTime` (never expires); the normaliser also sets the loop bit | kinetic, `sub_140146590` |
| `0x10000000` | multiply RGB by `efxEnvironment.stageColor` | particle kinetic |
| `0x20000000` | align the Y axis to the direction of travel (previous → current position) and draw as a Y-axis billboard | particle kinetic, draw buffer |
| `0x40000000` | strip option (t5 482) | — |

Default billboard (none of `0x20`, `0x80`, `0x20000000`, `extraFlags & 0x4`): camera-facing
quad, rolled by the element's Z rotation.

### 7.2 `delete_settings` (`+0x168`) — reaction to a stop request

`SEfxElementParentData.stopRequest` 2 always kills. For stop request 1:

| Bits | Effect |
|---|---|
| none of 1 / 2 / 4 | kill at once |
| `0x1` | keep living to the natural end (looping particles are killed) |
| `0x2` | fade out when `0x10000` is set and `fadeTimeBase > 0` (status 2 for `fadeTimeBase` frames), otherwise kill |
| `0x4` | ignore the soft stop; die when the parent dies (`parentState == 3`) |
| `0x10000` | enables the fade of `0x2` |
| `0x20000` | the fade lerps alpha to 0 |
| `0x40000` / `0x80000` / `0x100000` | the fade lerps scale X / Y / Z to `deleteEndScale` |
| `0x8` | null particles only (524 blocks) |

During the fade the curves freeze at the life ratio of the stop (`deleteStartLifeRatio`).

### 7.3 `extraFlags` (`+0x204`)

| Bit | Meaning | Evidence |
|---|---|---|
| `0x1` | rotate the emission axes by a noise texture (`noiseDirectionMaxRot`, `noiseDirectionAreaRange`) | particle kinetic |
| `0x4` | X-axis billboard (keep the element X axis) | draw buffer |
| `0x8` | emitter path interpolation (§6.2) | emitter kinetic |
| `0x10` / `0x20` / `0x40` | ignore the parent scale on X / Y / Z | particle kinetic |
| `0x80` | strip option | strip kinetic |
| `0x100` | sort-key selection | `efxMakeSortInfoDrawGroupID3rd` |
| `0x1000` | camera fade mode (with `actionFlags & 0x400000`) | draw buffer |
| `0x2000` | effect-wide: OB sets `0x800000` on every element of the effect; reverses the sort key; shader key bits `0x8000` and `0x40000`. No shipped OB effect sets it (2,620 files scanned 2026-12-06); story markers carrying it blacked out the battle's 3D layer in game, so `ale_port author` and `story pack` refuse it (`EXTRA_FLAG_FULL_BRIGHTNESS`) | `sub_140145DF0`, sort shaders, `sub_1401470F0` |
| `0x4000` | light option (type 8) | `sub_1401458B0` |
| `0x8000` | stage water flow: `worldTranslation += stageWaterVelocity · worldWaterApplyRate · scale` | particle kinetic |
| `0x40000` | shader key bit `0x10000` | `sub_1401470F0` |
| `0x400000` | speed is updated only after a field-effect hit | particle kinetic |
| `0x800000` | keep updating while the game timestep is zero (set at load, see `0x2000`). In no shipped file; `ale_port author` names it `updateWhilePaused`: the story markers carry it so that markers alive at the end of a battle play out during the result pause (without it they froze into the scene change and the next scene's effect creation crashed, 2026-12-06) | all kinetic shaders |

### 7.4 Enums

| Field | Values |
|---|---|
| `blendState` | preset passed to `sub_1401774B0`: **0 opaque** (One, Zero); **1 alpha** (SrcAlpha, InvSrcAlpha); **2 additive** (SrcAlpha, One); **3 subtractive** (SrcAlpha, One, reverse subtract); **4 premultiplied alpha** (One, InvSrcAlpha) plus shader key bit `0x40`. Factor and operation codes verified against the nu → D3D11 tables `0x141AA7CD8` (factors: 0 Zero, 1 One, 2 SrcAlpha, 4 SrcColor, 6 InvSrcAlpha …) and `0x141AA7D18` (ops: 0 Add, 1 Subtract, 2 RevSubtract, 3 Min, 4 Max) used by `sub_140087530`. Corpus: billboards 2 = 5,940, 1 = 911; models 2 = 8,473, 1 = 2,538, 0 = 573 |
| `zWriteEnable` | the normaliser forces 1 when `blendState == 0` and 0 when `enableSoftParticle` is set |
| `zTestEnable` | 0/1; shader key bit `0x10` |
| `cullingType` | rasterizer preset `sub_140177660` → nu cull mode → D3D11 through the table `0x141AA7C88 = {3, 2, 1}` (`sub_140087150`): **0 = no culling** (two-sided, the default), **1 = cull back faces** (3,143 models), **2 = cull front faces** (239) |
| `emitterLODType` | 0 off, 1 / 2 / 3 distance presets (§6.2) |
| `emitInterpolateType` | 0 / 1 / 2 → at most 3 / 5 / 9 interpolated batches |
| `lightingFlags` | `0x1` lit (shader key `0x4`), `0x4` (key `0x800`), `0x8` (key `0x20000`); `0x2` seen on 166 billboards |
| `specialShaderType` | models only: 1 (152), 2 (54), 3 (3) |
| `pass2BlendType` | 1 on 111 models and 3 billboards |
| `enableSoftParticle` | 1 on 2,622 billboards and 6,429 models; `softParticleRange` defaults to 8.0 |

Normaliser extras (`sub_140146590`): strips get `stripSegmentLife = 16 · stripSegmentInterval`
when negative and alpha rates 0.3 when zero.

### 7.5 Drawer shader key (`sub_1401470F0`)

The drawer picks its shader variant from: `0x1` soft particle, `0x2` `actionFlags & 0x800`,
`0x4` lit, `0x8` normal map, `0x10` z test, `0x20` z write, `0x40` premultiplied blend,
`0x80` UV distortion texture present, `0x100` `actionFlags & 0x1000000`, `0x200` colour
texture 0 has `input_source_type == 1`, `0x400` view-angle colour, `0x800` lighting `0x4`,
`0x1000` model with two UV sets (`0x2000` / `0x4000` second UV texture / its source type),
`0x8000` / `0x40000` `extraFlags & 0x2000`, `0x10000` `extraFlags & 0x40000`, `0x20000`
lighting `0x8`. These are the targets for the MB shader features of `aleo-shaders.md`.

## 8. Texture parameters (`SEfxTextureParameter`, 184 bytes = the EFXBN `0xB8` blocks)

Fully named by reflection: `input_source_type`, `color_map_hash` (nutexb CRC), `addressing_mode`,
`reverse_u`, `reverse_v`, `texture_width`, `texture_height`, `uv_pattern_type`, `uv_u[4]`,
`uv_v[4]`, `uv_scroll_speed`, `uv_scroll_limit`, `uv_scroll_direction`, `uv_animation_random`,
`uv_animation_frame_num`, `uv_animation_frame_width`, `uv_animation_frame_height`,
`uv_animation_frame_num_by_line`, `uv_animation_frame_time`, `uv_animation_3d_texture`,
`uv_scroll_model_speed_u/v`, `uv_distortion_power_U/V`, `texture_setting_flags`,
`uv_animation_start_frame`, `uv_random_offset_u/v`, `reserve_area[12]`.

`addressing_mode` (file `+0x08`, runtime `+0x10`): `sub_140174B30` passes it to
`sub_1401777A0`, which sets all three nu address axes to the same value; `sub_140086C30`
maps nu → D3D11: **0 WRAP, 1 CLAMP, 2 MIRROR, 3 BORDER** (4 MIRROR_ONCE is not reachable from
EFX). Corpus over the named OB unpack (22,597 texture parameters of unit and common packs):
0 = 16,716, 1 = 3,949, 2 = 740, 3 = 1,192. `reverse_u` / `reverse_v` take 0, 1 and 2.

| `uv_pattern_type` | Behaviour |
|---|---|
| 0 | fixed rectangle `uv_u/uv_v` (texture pixels, divided by the texture size) |
| 1 | scroll: `uv_scroll_speed` pixels per frame along the angle `uv_scroll_direction` (radians), wrapping at `uv_scroll_limit` pixels |
| 2 | sprite animation: `frame_num` cells of `frame_width × frame_height` pixels, `frame_num_by_line` per row, `frame_time` frames per cell; `texture_setting_flags & 1` loops (else holds the last cell), `& 2` random start cell, else `uv_animation_start_frame − 1` |
| 3 | one random cell chosen at spawn |

`uv_random_offset_u/v` add a random UV offset at spawn. Element `colorTextureParameterIndex[2]`
and `uvTextureParameterIndex[2]` index this table (`-1` = none).

## 8a. Stage effects

**Package.** A stage's effects live in its own stage pack: the pack root folder `0/` holds the
content folder `0/0` and the effect folder `0/1` (the Scene Editor extraction shows it as
`<stage>/0/1`). Vanilla `201stage201` (`0x4D1F5138`): one colour map item (type 0x01), five
effect model folders (folder unk3 2, unk5 = hash; nusktb 0x10, numshb 0x30, numdlb 0x40,
jnttbl 0x50), five EFXBN items (type 0, fhm2d type 0). Every hash is the CRC-32 of the
lower-case stem (`eff_201stage201_exp_001` → `0x95D2DC26`); a texture and an EFXBN may share
one (`smoke_001`), they live in different registries. Stages without effects carry an empty
folder `0/1`.

**Placement.** `info/placement.csv` rows with `VDK_TYPE,EFFECT` (parser `sub_1405CB930`,
record +160 `VDK_EFFECT_ID`, +192 `VDK_EFFECT_TIME_OFFSET`, +200 `VDK_SE_ID`, +152
`VDK_INITIAL_SPAWN`). `sub_1405CCE10` hands type 4 to `sub_1405C9FD0`, which builds a
`CStageObjectDriverStationaryEffect` when `VDK_PROGRAMID` is 0; `INITIAL_SPAWN TRUE` creates it
at load (ambient effects: smoke, mist, snow), `FALSE` on demand (breakable-object explosions).
The effect id is lower-cased and hashed (`sub_140177BE0`).

**Timing.** The driver update `sub_1405F4770` starts a counter at `TIME_OFFSET + 1`, decrements
it each frame and starts the effect when it reaches 1, once; it never restarts it. Repetition
therefore has to live in the EFXBN (looping emitters). Vanilla rows always use `TIME_OFFSET 0`.

**MB mapping** (`ale_port stage`, `converter-design.md` §9): `eff` line → EFFECT row with
`INITIAL_SPAWN TRUE`, position / rotation / scale copied as written, `TIME_OFFSET = dly`;
`int = 0` names the converted effect; `int > 0` names a repeating variant
`<effect>_r<int>`: a looping root emitter (life = interval = `int`) spawning one null particle
per cycle that carries the converted tree (null life = the tree's longest subtree).

## 9. OB anchors (`vsac27_Release.exe`)

| Address | Role |
|---|---|
| `0x140145DF0` | per-effect load: copies each 0x370 block into a 0x410 slot at slot `+0`, calls the functions below, collects type-11 elements, propagates `extraFlags & 0x2000` |
| `0x140146590` | normaliser (type-9 wrapper → child class, z-write, soft range, loop/hold bits, strip defaults) |
| `0x1401466E0` | key-array resolution (§2a) |
| `0x14016C9D0` / `0x14016C6E0` | curve registration / CPU curve evaluation |
| `0x1401470F0` | drawer shader key (§7.5) |
| `0x140174B30` | drawer resources: textures by `color_map_hash`, normal map, blend preset |
| `0x1401774B0` → `0x140085A50` | `blendState` → blend description preset |
| `0x14016E400`, `0x1401458B0` | CPU evaluation of lights and post effects |
| `0x1405CB930` / `0x1405CCE10` / `0x1405C9FD0` | `placement.csv` key parser / placement builder / EFFECT row → `CStageObjectDriverStationaryEffect` (§8a) |
| `0x1405F4680` / `0x1405F4770` | stage effect id (`sub_140177BE0`: lower case → CRC-32) / driver update (start after `TIME_OFFSET`, once) |
| `0x1408EF9E0` | pack registration: entry kind 0 EFXBN, 1 texture, 2 model, 3 animation, keyed by the entry hash |

## 10. Next steps

Tracked in `plan.md`. Converter-relevant facts settled since the first version of this file:
addressing modes copy unchanged (§5, §8), depth / culling defaults (§5), the 32-segment strip
cap and the strip fade bits (§5), and the common-resource rule (`common-resources.md`).
