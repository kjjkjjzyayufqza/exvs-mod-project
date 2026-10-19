# ALEO effect container formats (FB / MB / MBON)

Big-endian unless stated. "MB" = Maxi Boost arcade final build `GAME_final.elf`; addresses in
code columns are MB effective addresses. Evidence grades:

- **code**: read from a disassembled consumer (address given);
- **data**: holds on the whole MB corpus (5,312 distinct ALEO files, 18,497 elements);
- **unread**: present in the files, no reader found in the MB effect code (searched with the
  tools in §9); safe to ignore when converting.

Every byte of every MB ALEO file is accounted for by §3–§8: the coverage check of §9 finds
0 unexplained bytes and 0 overlaps over the corpus.

## 1. Where effects live

An effect pack is an FHM node holding one `EIDX` index followed by the effect definitions,
textures (`NTP3`) and models (`NDP3` NUD) it names. Examples:

| Pack kind | `EIDX` names | Example |
|---|---|---|
| Stage | `stg_<NNN>stage<NNN>`, `common` | Side 7 stage FHM `A312ED5A`, node 8 |
| Unit | `chr_<series><unit>_<n>`, `common` | 337 packs carry an `EIDX` in the final MB data |

MB corpus (latest version of every pack): 337 `EIDX` nodes, 5,340 ALEO definitions,
versions `0x6D` (5,319) and `0x6C` (21). All definitions start with their own size, so the
FHM child magic is the size and the tag sits at `+4`.

## 2. `EIDX` (code: `sub_66190`; FBRepacker `EIDX.cs`)

```
0x00 char[4] "EIDX"
0x04 u8      version = 2 (the loader compares this byte); bytes 05..07 are 0
0x08 u32     effect_count
0x0C u32     effect_list_offset      (from EIDX start)
0x10 u32     texture_count
0x14 u32     texture_list_offset
0x18 u32     model_count
0x1C u32     model_list_offset
0x20 char[32] owner name   ("stg_301stage301", "chr_01gund_0...")
0x40 char[32] shared name  ("common")
```

| List | Record | Fields |
|---|---|---|
| effect | 8 bytes | `u32 fhm_child_index`, `u32 effect_name_crc` |
| texture | 36 bytes | `u32 fhm_child_index`, `char[32] file name` (`eff_stage01_hahen_001.nut`) |
| model | 36 bytes | `u32 fhm_child_index`, `char[32] file name` (`.nud`) |

The registrar loads each effect through the ALEO loader and links it as
`{+0x28 name_crc, +0x2C resource, +0x30 group}`. Textures and models are registered under the
CRC of the file name (`{+0x0C ~crc, +0x14 resource, +0x18 group}`, lists at manager `+0x18` /
`+0x20`). A multi-texture NUT walks all its textures, but each one hashes the same file name
and the duplicate check finds the first, so only the NUT's first texture is registered.

The registrar trusts nothing it cannot check: a record is skipped when its index is past the
node's entry count or names an entry of another FHM load type (effect 0, image 1, model 2;
effects must also load as `ALEO`). The shipped data has such stale records: RX-78 packs
`3DDB4FE2` and `F1714F7C` (owner `chr_01gund_01rx78_1`) point three effects, one texture and
two models at the wrong entries. What the game then draws (code):

| Lookup miss | Effect |
|---|---|
| effect | never registered; nothing can start it |
| texture (`sub_5E90C` returns 0, `sub_A6730`) | the emitter binds the engine's default texture, the same one an element without texture records gets (`sub_68954`) |
| model (`sub_5E8AC` returns 0) | the emitter's model `+0x12C` stays 0 and reaches the particle through vtable slot 8 (`sub_67118`, particle `+0x1C0`); the model draw `sub_68954` returns at once, so the particles spawn, move and age but draw nothing |

Name hash (code: `0xD59C18` / `0xD59C28` / `0xD59C38`, result stored as `~state`; data):
standard CRC-32 (zlib polynomial, init and final inversion). Effect names are upper case:
`crc32("EFF_STAGE01_EXP_001") = 0xA9D9146A` is Side 7's only effect. Texture and model
records hash their lower-case file names.

The PS Vita EXVS-Force `EIDX` has the same field order in little-endian with 0x84-byte
texture/model records (`u32` index + `char[128]` name), followed by `IBMB`, not ALEO.

## 3. Header (0x60 bytes; loader `sub_98C90`)

| Off | Type | Field | Evidence |
|---|---|---|---|
| `0x00` | u32 | file size | code |
| `0x04` | char[4] | `"ALEO"` (MBON: bytes `"OELA"`, the same word little-endian) | code |
| `0x08` | u32 | version; loader accepts 100..109; corpus 109, 108 | code |
| `0x0C` | u8 | secondary-camera effect: every emitter gets flag 8 (distance LOD off), particles use the second camera vectors (manager `+4656` instead of `+4448`) and the draw submit takes the other branch (`sub_A6730`, `sub_6E9EC`, `sub_9BDA4`); 1 in 5 files (`eff_astb_arrow_001`) | code |
| `0x0D` | u8[3] | 0 | data |
| `0x10` / `0x14` / `0x18` | f32 ×3 | 640, 320 or 360, 100 — only with `+0x0C = 1` | unread |
| `0x1C` | f32 | effect scale, copied to every emitter `+0xD4` (spawn-shape sizes, velocities, fade distances multiply by it); 1.0 (5,087), 0.7, 2.0, 0.4, 0.65 | code (`sub_9C78C`, `sub_A95B8`) |
| `0x20` | u8 | effect loop: when every emitter has ended, the emitters are created again (`sub_9CABC`); also sets emitter flag 2 (`sub_9B9F4`); 0 in the corpus | code |
| `0x21` | u8[3] | 0 | data |
| `0x24` | u32 | effect life in frames | code (`sub_9C78C` → instance `+32`) |
| `0x28` | u32 | ± % on the effect life (same random model as the elements) | code |
| `0x2C` | f32 | 10, 100, 40, 20, 1000, 200 … | unread (editor preview value) |
| `0x30` | f32 | 1.0 or 10.0 | unread |
| `0x34` | u32 | 18 (4,196), 2, 24, 8, 16 … | unread |
| `0x38` | u32 | `0xFF000000`, `0xFF808080`, `0xFF400080` … (ARGB) | unread (preview background colour) |
| `0x3C` | u8 | element count (+3 pad bytes; MBON pads with `CD CD CD`) | code |
| `0x40` | u32 | element array offset (always `0x60`) | code |
| `0x44` | u8 | texture name count (+3 pad) | code |
| `0x48` | u32 | texture name array offset (32-byte names) | code |
| `0x4C` | u8 | model name count (+3 pad) | code |
| `0x50` | u32 | model name array offset (32-byte names) | code |
| `0x54` | u32[3] | 0 | data |

The loader copies the file into its own allocation, relocates `+0x40`, `+0x48`, `+0x50` and
every element pointer by the file base, and upgrades old versions in place:

| Version | Fix-up applied to every element |
|---|---|
| ≤ 101 | `w6 = 0` |
| ≤ 103 | clear bit `0x4000` of `w76` |
| ≤ 104 | `w17 = 6` |
| ≤ 106 | `w16 |= 0x20` if `w14 != 0`; `w16 |= 0x10` if `w15 != 0` |
| ≤ 107 | `w1 = 0` |

108 and 109 load unchanged.

## 4. Element (MB 0x1F8 bytes = 126 words; MBON 0x26C = 155 words)

MBON widens each of the 29 pointer words to 64 bits; deleting the high halves gives the MB
layout (FBRepacker `ParseALEO.cs`). Word `w` is at byte `4·w`. "ptr" words are file offsets
relocated at load (`sub_98054`). Particle-slot names refer to the MB particle object
(element pointer at particle `+16`, emitter `+24`).

| Word | Type | Meaning | Evidence |
|---|---|---|---|
| `w0` | u32 | kind: 0 Point, 1 Line, 2 Free, 3 Billboard, 4 BillboardY, 5 Model, 6 Strip, 7 Null, 8 StripBillboard (`aleo-runtime.md` §2) | code `0xA71F4` |
| `w1` | f32 | billboard depth offset: when non-zero the four quad corners are pulled along the view axis (BillboardY / Billboard vtable slot 12) | code `0x7A84C`, `0x7A990` |
| `w2`, `w3` | u32, u32 | particle life in frames, ± % | code `0x6DC3C` |
| `w4` | u32 | strip history length (points kept), default 60 | code `0x71E08` (`+376`) |
| `w5` | u32 | strip cross-section vertex count (≤ 1 takes a separate path), default 3 | code `0x75AC8` |
| `w6` | u32 | strip subdivision: `w6 + 1` points per recorded segment | code `0x71E08` (`+400/+404`) |
| `w7` → `w8` | u32 n, ptr | particles-per-spawn keys `(u32 frame, s32 count)` over emitter time | code `0x9EFC0` |
| `w9` | u32 | ± % on particles per spawn | code |
| `w10`, `w11` | u32, u32 | spawn interval in frames (+1), ± % | code `0xA46DC` |
| `w12`, `w13` | u32, u32 | emitter duration in frames, ± % | code `0xA4F1C` |
| `w14` | f32 | camera-distance threshold for the render-set switch of `w76 & 0x20000 / 0x40000` (typically 5.0); in versions ≤ 106 a boolean folded into `w16 & 0x20` | code `0xA54F0`, loader |
| `w15` | u32 | legacy loop boolean (versions ≤ 106 → `w16 & 0x10`); 0 in 108/109 | loader; data |
| `w16` | flags | emitter / particle flags, §4.1 | code |
| `w17` | flags | end mode and fade targets, §4.2 | code |
| `w18` | u32 | specular power for Model shaders (`w76 & 0x10000/0x100000`; env map uses `w18 / 100`) | code `0xA54F0` |
| `w19` | u32 | fade length in frames used by the end mode | code |
| `w20`, `w21` | u32, u32 | start delay in frames, ± % | code |
| `w22`, `w23` | f32, f32 | quad pivot X / Y (−1..1) | code `0x67234` |
| `w24`, `w26` | f32, u32 | base size ± %: Point size, Free/Billboard/BillboardY width, Line size, Model uniform scale | code `0x74844`, `0x73CF8`, `0x740D0`, `0x72784` |
| `w25`, `w27` | f32, u32 | base height ± % for Free/Billboard/BillboardY (unless `w16 & 2`), strip width for Strip/StripBillboard | code `0x73CF8`, `0x720A4` |
| `w28` → `w31` | u32 n, ptr | size multiplier X over particle life: billboard width, Model scale X, Point/Line size | code `0x7B35C`, `0x77B4C`, `0x79C78`, `0x792CC` |
| `w29` → `w32` | u32 n, ptr | size multiplier Y: billboard height (skipped with `w16 & 2`), Model scale Y, strip width | code `0x7B35C`, `0x77120` |
| `w30` → `w33` | u32 n, ptr | size multiplier Z (Model scale Z) | code `0x77B4C` |
| `w34` → `w37`, `w35` → `w38`, `w36` → `w39` | u32 n, ptr ×3 | **velocity** X / Y / Z over particle life, in the emission frame; integrated into the particle position every frame (`position += step · v`) | code `0x6C020`, `0x7B35C`, `0x77120` |
| `w40`, `w41`, `w42` | u32 ×3 | ± % on the velocity curves (the drawn ratio scales the whole curve) | code `0x6DC3C` |
| `w43` … `w45` | f32 ×3 | initial rotation X / Y / Z (radians) | code `0x6DC3C` |
| `w46` … `w48` | u32 ×3 | ± % on the initial rotation | code |
| `w49` … `w51` | f32 ×3 | angular velocity X / Y / Z (radians per frame) | code `0x6C020` |
| `w52` … `w54` | u32 ×3 | ± % on `w55..w57` | code `0x6DC3C` |
| `w55` … `w57` | f32 ×3 | orbital angular velocity (radians per frame): the particle position revolves around its origin (Model / Line updates) | code `0x791B0`, `0x79B48` |
| `w58` → `w60`, `w59` → `w61` | u32 n, ptr ×2 | emission spread X / Y over emitter time (± random, 1/1000 resolution) | code MBON `AC8220` |
| `w62` → `w64`, `w63` → `w65` | u32 n, ptr ×2 | emission direction angles X / Y over emitter time | code MBON `AC8220` |
| `w66` | u32 | 1 = directed emission (uses `w58..w65`), 0 = uniformly random direction | code `0xD7FCE8` |
| `w67` → `w68` | u32 n, ptr | force curves, §5.2 | code `0x765A0` |
| `w69` → `w70` | u32 n, ptr | emitter child records (start with this emitter), §5.3 | code `0xA4F1C` |
| `w71` → `w72` | u32 n, ptr | colour keys `(u32 frame, u32 R, u32 G, u32 B)`, 0..255, over particle life | code `0x6C020` |
| `w73` → `w74` | u32 n, ptr | alpha keys `(u32 frame, u32 A)`, 0..255 | code |
| `w75` | u32 | blend: 0 alpha, 1 additive, 2 subtractive (`aleo-shaders.md` §3a) | code `0x71E08` |
| `w76` | flags | render flags (`aleo-shaders.md` §3, §3a) | code `0xA54F0`, `0xA6730` |
| `w77` | u32 | alpha-test reference (with `w76 & 0x8`) | code `0xA54F0` |
| `w78` | f32 | camera offset: the particle is moved toward the camera by `w78` along the view direction; 1.0 on 19 elements | code `0x6E9EC`, `0x75784` |
| `w79` | f32 | soft-particle range in world units: every soft draw (`w76 & 0x400`; billboards, models, strips) uploads it as `ale_soft_offset.x`, and the fragment program fades alpha by `saturate(depth difference / w79)`; 0.5 typical | code `0xA54F0`, `0xA6730`, `0xD44C8`, fragment program `3F000014` |
| `w80` → `w81` | u32 n, ptr | distance-LOD records, §5.4 | code `0xA4388` |
| `w82` | u32 | Model colour-texture count: ≤ 1 one texture, 2 two textures (set A records 0 and 1); `w82 = 2` occurs exactly when `w84 = 2` (97 elements) | code `0xA54F0`; data |
| `w83` | u32 | index of the active record in texture set A for particle UV animation (0 in the corpus) | code `0x6C020` |
| `w84` → `w85` | u32 n, ptr | texture set A: colour textures, §6 | code `0x68954` |
| `w86` → `w87` | u32 n, ptr | texture set B: UV-distortion textures, one per colour texture; present only with `w76 & 0x1000` (95 of 99 elements) | code `0xA6730`, `0x77B4C`; data |
| `w88` | u32 | transform slot id: game code sets the matrix of every emitter whose `w88` matches (`sub_9BE34`) | code |
| `w89` → `w90` | u32 type, ptr | spawn shape, §5.5 | code `0xD7FCE8` |
| `w91..w93` → `w94..w96` | u32 n, ptr ×3 | emitter offset X / Y / Z over emitter time | code `0x9EFC0` |
| `w97..w99` → `w100..w102` | u32 n, ptr ×3 | emitter rotation X / Y / Z | code |
| `w103..w105` → `w106..w108` | u32 n, ptr ×3 | emitter scale X / Y / Z (1.0 default) | code |
| `w109` | flags | inherited parent-transform parts: `1` translation, `2` scale, `4` keep the matrix as given (no orthonormalisation); always 7 | code `0x9EA60` |
| `w110` | u32 | non-zero: not created when the effect starts (only spawned as a child); 600 elements | code `0x9C78C` |
| `w111..w118` | char[32] | model file name (kind 5); replaced by its CRC in `w111` at load | code `0x98054` |
| `w119..w121` | f32 ×3 | bounding-sphere centre offset | code `0xA4194`, `0x723B4` |
| `w122` | f32 | bounding-sphere radius (× scale) | code |
| `w123` | f32 | near-camera fade distance: closer than `w123 · scale`, alpha scales by `distance / (w123 · scale)`; 0 = off | code `0x6E88C`, `0x73894`, `0x744E0` |
| `w124` → `w125` | u32 n, ptr | per-particle child records of a Null (kind 7) element, §5.3 | code `0xA87A0` |

### 4.1 `w16` flags

| Bit | Meaning | Evidence |
|---|---|---|
| `0x1` | particles stay in the emitter's space (the emitter transform is applied every frame; otherwise it is baked into the particle at spawn) | code `0xD843C8`, `0x7B35C` |
| `0x2` | square size: the height takes the width (`w25/w27`, `w29→w32` unused) | code `0x73CF8`, `0x7B35C` |
| `0x4` | do not re-apply the start delay when looping | code `0xA7754` |
| `0x8` | Model: extra transform step after the update (`sub_72580`) | code `0x77B4C` |
| `0x10` | loop the emitter | code |
| `0x20` | burst: spawn once | code |
| `0x40` | spawn timer runs only while the manager value `+0x15BC` ≤ 180 (with emitter flag `0x40`) | code |
| `0x80` | set on almost every strip (4,714 elements) | unread |
| `0x100` | kind 3 gap filling (extra particle half-way when the emitter moved > 10 units) | code `0xA71F4` |

### 4.2 `w17` end mode and fade targets

| Bits | Meaning | Evidence |
|---|---|---|
| `& 3` | when the emitter ends its particles: 0 never (they live out their life), 1 when the emitter duration is over or a stop is requested, 2 only when a stop is requested | code `0xA7754`, `0xA7FA0` |
| `& 4` | ending destroys the particles at once; otherwise each starts a fade of `w19` frames (`sub_69038`) | code `0xA7754` |

Stop requests come from `sub_9C004(effect instance, mode)`, which writes the mode into every
emitter's stop state (`+0x15C`). Modes 1 and 2 are handled by the rule above at the next
update; mode 3 starts the fade of every particle at once, except for elements with
`w17 & 4` (code `0x9C108`).
| `& 8` | the fade scales alpha | code `0x7189C`, `0x7B35C` |
| `& 0x10` / `0x20` / `0x40` | the fade scales size X / Y / Z (billboard width / height, Model X/Y/Z); strips use `& 0x70` for the width | code `0x77B4C`, `0x718BC` |

## 5. Element sub-blocks

### 5.1 Key arrays

| Shape | Size | Used by |
|---|---|---|
| `(u32 frame, f32 value)` | 8 | `w31..w33`, `w37..w39`, `w60/61`, `w64/65`, `w94..w108`, force curves, shape blocks |
| `(u32 frame, s32 value)` | 8 | `w8` |
| `(u32 frame, u32 R, u32 G, u32 B)` | 16 | `w72` |
| `(u32 frame, u32 A)` | 8 | `w74` |

Evaluation (code `0x9EFC0`, `0x6C020`): count 0 or 1 → the first value; otherwise linear
interpolation between the keys around the time, clamped before the first and after the
last key. Particle curves use the particle age times `w2 / life` (curves are authored over
the nominal life `w2`); emitter curves use the emitter time.

### 5.2 Force curves (`w67` → `w68`, code `0x765A0`)

Records of 8 bytes `{u32 kind, ptr block}`; each block is 8 bytes `{u32 n, ptr keys}` with
`n` scalar keys over particle age. Applied to the particle **position** every frame (every
class update passes particle `+0x20`, the position the velocity is integrated into, e.g.
`0x7BA54 addi r28, r22, 0x20` → `r6`), so a force key is a displacement per frame, not an
acceleration:

| Kind | Effect | Corpus |
|---|---|---|
| 1 | gravity: `position.y -= value · step · scale` | 960 |
| 2 | push along Z: `position.z += value · step · scale` | 146 |
| 3 | handled by `sub_6AE28` | 0 |
| 4 | adds a vector block | 0 |

The relocator also handles kind-3 blocks with pointers at `+4, +0x14, +0x18, +0x1C`; no file
uses them.

### 5.3 Child records (20 bytes; MBON 24)

```
+0x00 ptr  child element (inside the same file)
+0x04 u32  trigger mode     0 = when the owner ends, 1 = repeat every interval, 2 = once
+0x08 u32  repeat interval  (frames)
+0x0C u32  initial delay    (frames)
+0x10 u32  attach           1 = the child stays linked to the owner and follows it
```

MB code: each record becomes a node `{+8 record, +0xC interval countdown, +0x10 delay
countdown, +0x14 fired}`. `sub_A97A4` (every update) waits for the delay, then mode 2 fires
once and mode 1 fires each time the interval countdown runs out (reloaded from `+0x08`);
`sub_A98E4` fires the mode-0 nodes when the owner ends. `sub_A95B8` creates the child
emitter with the owner's matrix (`sub_9EA60`) and the effect scale; with `attach` and a
non-zero mode it links the child to the owner (child `+0x130`, owner list `+12`). The code
reads the low byte of mode and attach. Corpus: `(2, 10, 0, 1)` on 597 of 614 records; mode
0 on 10, mode 1 on 2, attach 0 on 14.

Two lists use this record (same node builder `sub_5CDD8` → `sub_A92A8`):

| List | Owner | Started by |
|---|---|---|
| `w69` → `w70` | any emitter (15 elements, all with 2 records) | emitter start `sub_A4F1C` |
| `w124` → `w125` | every particle of a Null (kind 7) element | particle start `sub_A87A0` |

### 5.4 Distance-LOD records (`w80` → `w81`, 12 bytes)

`(f32 distance, u32 percent, u32 extra interval)`: the first record whose distance exceeds
the camera distance scales the spawn count by `percent / 100` and adds `extra` to the
interval; past the last record nothing spawns; emitter flag 8 (header `+0x0C`) disables it.

### 5.5 Spawn shape blocks (`w89` → `w90`)

| `w89` | Block | Evidence |
|---|---|---|
| 0 | none (`w90 = 0`) | data |
| 1 | `{f32 length}` (4 bytes): segment along local Y | code |
| 2 | `{f32, u32 n, ptr, u32 n, ptr}` (20 bytes): sphere shell, random radius between the inner and outer curves; the leading f32 (0 on 3,215 of 5,172, else 0.5 … 25) is not read by the spawn code | code (MBON `sub_AC8220`) |
| 3 | `{f32 radius, f32 height, u32 n, ptr, u32 n, ptr}` (24 bytes): arc of a cylinder — fixed radius, random height within ±height/2 (× scale), random angle between the two curves in radians (0 → 2π on 563 of 582, half circles on 18) | code (MBON `sub_AC8220`), data |
| 4 | `{f32 x, f32 y, f32 z}` (12 bytes): box | code `0xD7F300` |

## 6. Texture record (MB 0x80 bytes; MBON 0x8C)

| Off | Type | Field | Evidence |
|---|---|---|---|
| `0x00` | char[32] | texture file name; replaced by its CRC (word 0) at load | code `0x97B94` |
| `0x20` | u32 | addressing, both axes: **0 wrap, 1 clamp, 2 mirror, 3 border**. 1 / 2 / 3 become the sampler code `0x22` / `0x11` / `0x66` (one engine code per nibble, S low, T high; 0 leaves the batch default `0x00`); the GCM backend maps engine codes through `byte_F71D60` = {0 WRAP, 1 MIRROR, 2 CLAMP, 3 CLAMP_TO_EDGE, 4 MIRROR_ONCE_CLAMP, 5 MIRROR_ONCE_CLAMP_TO_EDGE, 6 BORDER, 7 MIRROR_ONCE_BORDER} before `cellGcmSetTextureAddress` (`sub_4A8F1C` → `sub_50EB88`). Same order as OB `addressing_mode`. Corpus: 0 = 17,232, 1 = 201, 2 = 873, 3 = 2 | code `0x7521C`, `0xA6730`, `0x4A8F1C` |
| `0x24` | u32 | flip U (swaps the corner U columns) | code `0x753FC` |
| `0x28` | u32 | flip V (swaps the corner V rows) | code `0x753FC` |
| `0x2C` | u32[4] | corner U in pixels | code `0x74BF8` |
| `0x3C` | u32[4] | corner V in pixels | code `0x74BF8` |
| `0x4C` | u32 | texture width (pixels) | code |
| `0x50` | u32 | texture height (pixels) | code |
| `0x54` | u32 | UV mode: 0 scroll, 1 cell sequence, 2 one random cell at spawn, 3 static | code `0x6C020`, `0x74BF8` |
| `0x58` | f32 | scroll speed (pixels per frame) | code `0x6C020` |
| `0x5C` | u32 | scroll wrap length (pixels) | code |
| `0x60` | s32 | scroll angle (degrees) | code |
| `0x64` → `0x68` | u32 n, ptr | cell keys `(u32 hold frames, f32 u offset, f32 v offset)`; mode 1 steps through them and loops | code `0x6C020` |
| `0x6C` | u32 | 0 | data |
| `0x70` → `0x74` | u32 n, ptr | UV scroll-speed keys `(u32 frame, f32 u, f32 v)` in pixels per frame over particle age, wrapping at 1.0 (Model particles, both sets) | code `0x67654` |
| `0x78` → `0x7C` | u32 n, ptr | emitter-level UV offset keys `(u32 frame, f32 u, f32 v)` over emitter time (with `w76 & 0x1200`; for Models with `w82 == 2` and `w76 & 0x1000` the keys of set-A record 1 drive the second offset) | code `0x9EFC0` |

The record pointers at `+0x68`, `+0x74`, `+0x7C` are relocated by `sub_97B94`. MBON widens
those three pointers (+12 bytes).

## 7. Names

Texture and model name arrays are 32-byte zero-padded strings; the counts are the header
bytes `+0x44` and `+0x4C`.

## 8. File layout

Order in every corpus file (checked on all 5,312 files: every block address is greater than
the previous one in this order):

1. header (0x60);
2. element array (`count × 0x1F8`, starts at `0x60`);
3. for each element, its blocks in word order (`w8`, `w31..w33`, `w37..w39`, `w60/61`,
   `w64/65`, `w68` records then their curve blocks, `w70`, `w72`, `w74`, `w81`, texture
   records of `w85` followed by their key arrays, `w87`, `w90` and its curves, `w94..w108`,
   `w125`);
4. texture name array, then the model name array when there are models (1,276 files have
   none).

Every block starts on a 32-byte boundary; the gaps are zero (shorter than 32 bytes).
No block is referenced twice: identical curves of different elements are stored twice.

## 8a. MBON (`OELA`, little-endian, 64-bit offsets)

Same fields and order as MB; every file offset is 64 bits and the pad bytes of the byte
counts are `0xCD`.

| Part | MBON layout |
|---|---|
| Header (0x6C) | `0x00..0x3B` as MB; `0x3C` u8 element count; `0x40` u64 element offset (`0x6C`); `0x48` u8 texture count; `0x4C` u64 texture-name offset; `0x54` u8 model count; `0x58` u64 model-name offset; `0x60..0x6B` pad |
| Element (0x26C) | MB word `w` sits at `4·w + 4·(number of pointer words before w)`; the 29 pointer words (`w8, w31..w33, w37..w39, w60, w61, w64, w65, w68, w70, w72, w74, w81, w85, w87, w90, w94..w96, w100..w102, w106..w108, w125`) are u64 |
| Texture record (0x8C) | `0x00..0x67` as MB; `0x68` u64 cell keys; `0x70` u32 (MB `0x6C`); `0x74` u32 count; `0x78` u64 scroll keys; `0x80` u32 count; `0x84` u64 offset keys |
| Child record (24) | `u64 element`, then mode, interval, delay, attach as u32 |
| Force record / block (12 / 12) | `{u32 kind, u64 block}` / `{u32 n, u64 keys}` |
| Shape blocks | type 2: 28 bytes (counts `+4`, `+0x10`; offsets `+8`, `+0x14`); type 3: 32 bytes (counts `+8`, `+0x14`; offsets `+0xC`, `+0x18`); types 1 and 4 as MB |

The gaps between MBON blocks are shorter than 32 bytes and hold exporter leftovers (`0xCD`
fill mixed with stale bytes, e.g. part of a `.nud` name); nothing points into them. Checked
with `aleo_layout.py mbon` on the five Heliopolis definitions
(`local-note/stage-batch-20261011/heliopolis-source/*.oela`): every structure resolves, no
overlap, no gap of 32 bytes or more.

## 9. Coverage check and tools

`local-note/olea-research/tools/aleo_layout.py <mb|mbon> <glob>` claims every structure of
§3–§8a as a labelled byte range and reports what is left. Over the MB corpus: 25,970,336
bytes, 9,163,308 bytes of zero alignment padding, **0 unexplained bytes, 0 overlaps**, every
zero gap ends on a 32-byte boundary.

Field readers were located with `tools/element_xref.py` (decompiled MB functions, alias
tracking), `tools/ppc_disp_scan.py` / `ppc_chain_scan.py` / `ppc_flag_masks.py` (raw PPC scans
for displacements, pointer chains and flag masks) and `tools/ppc_window.py` (capstone
listings).
