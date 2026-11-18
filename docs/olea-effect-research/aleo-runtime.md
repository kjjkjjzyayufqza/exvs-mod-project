# ALE runtime semantics (MB `GAME_final.elf`, cross-checked on MBON)

What the engine does with each ALEO element field. Addresses are MB effective addresses
unless marked MBON. Grades as in `aleo-format.md` (code / data / hyp). Word `wN` = MB element
word `N` (byte offset `4·N`).

## 1. Objects

| Object | MB | MBON (RTTI) | Holds |
|---|---|---|---|
| effect resource | ALEO file after `Ale_LoadAleo` (`0x98C90`) | `ENG::CAleEffect` (vtable `164F7A8`) | header + elements |
| emitter (one per element) | `+24` = element | `ENG::CAleEmitter` (vtable `164F830`), `+0x30` = element | timers, emitter transform, spawn state |
| particle | `+16` = element, `+8` = emitter | `ENG::CAleParticle*`, `+0x30` = emitter | life, transform, colour, UV state |
| child link holder | — | `ENG::CAleParticleHolder` | child emitters of kind 7 |

MBON class tree (from RTTI, `local-note/olea-research/tools/mbon_rtti.py`):

```
CAleParticleBase
├─ CAleParticlePoint
├─ CAleParticleLine
├─ CAleParticleFree
│   ├─ CAleParticleBillboard
│   └─ CAleParticleBillboardY
├─ CAleParticleModel
└─ CAleParticleStrip
    └─ CAleParticleStripBillboard
CAleParticleNull            (separate vtable, no drawing)
```

## 2. Element kind (`w0`) (code, both builds)

MB `AleEmitter_SpawnByKind` (`0xA71F4`) and MBON `sub_AC4130` (jump table at `0xFD8F6C`)
dispatch on `w0` identically:

| `w0` | Class | MB spawner | MBON vtable install | MB corpus |
|---|---|---|---|---|
| 0 | Point | `0xD83E18` | `0xAC4451` | 30 |
| 1 | Line (also every value ≥ 9) | `0xD84F28` | `0xAC7501` | 0 |
| 2 | Free | `0xD83868` | `0xAAF645` (via `sub_AAF630`) | 1,297 |
| 3 | Billboard | `0xD843C8` | `0xAC7CD7` (via `sub_AC7BF0`) | 5,433 |
| 4 | BillboardY | `0xD832B8` | `0xAC601F` | 2,521 |
| 5 | Model | `0xD84978` | `0xAC6691` | 8,359 |
| 6 | Strip | `0xD865FC` | `0xAAF855` (via `sub_AAF840`) | 294 |
| 7 | Null (child spawner) | `0xD85E60` | `0xAC6E0B` | 286 |
| 8 | StripBillboard | `0xD856C4` | `0xAC4BAF` | 277 |

Kind 3 with `w16 & 0x100` fills gaps: when the emitter moved more than 10 units since the
last frame, one extra particle is spawned half-way (code: `0xA71F4`).

## 3. Emitter lifecycle

`AleEmitter_Start` (`0xA4F1C`), `AleEmitter_Update` (`0xA7754`), `AleEmitter_ResetSpawnTimer`
(`0xA46DC`), `AleEmitter_DistanceLodFactor` (`0xA4388`). All "± p %" values draw a uniform
random integer in `[-p, +p]` from the manager's xorshift128 state (manager `+5568`) and apply
`value · (1 + r/100)`. Time accumulates the frame step passed to the update.

| Fields | Emitter slot | Meaning | Grade |
|---|---|---|---|
| `w12 ± w13 %` | `+256` | emitter duration: spawning stops when elapsed `+240` exceeds it | code |
| `w20 ± w21 %` | `+260` | start delay (applied on the first start, and on loop restarts unless `w16 & 0x04`) | code |
| `w10 ± w11 %` (+1, + LOD record `+8`) | `+244` | spawn interval; `+248` counts up to it | code |
| `w7 → w8` integer keys | `+268` | particles per spawn, evaluated every frame (`AleEmitter_EvalCurves`, `0x9EFC0`) | code |
| `w9` | — | ± % on the particles-per-spawn count | code |
| `w80 → w81` `(f32 distance, u32 percent, u32 extra)` | — | camera-distance LOD: the first record whose distance exceeds the camera distance scales the count by `percent / 100` and adds `extra` to the interval; past the last record nothing spawns; emitter flag `+320 & 8` disables it | code |
| `w69 → w70` 20-byte records | timed nodes | on start each record becomes a node with `+12 = (float) rec+8`, `+16 = (float) rec+0xC` (consumer not traced) | code |
| `w91..w93 → w94..w96` | `+176/+180/+184` | emitter offset X/Y/Z over time | code |
| `w97..w99 → w100..w102` | `+188/+192/+196` | emitter rotation X/Y/Z over time | code |
| `w103..w105 → w106..w108` | `+200/+204/+208` | emitter scale X/Y/Z over time (1.0 default) | code |
| `w89` | — | shape type; selects which of the three curve groups apply (type 0 resets rotation/scale) | code (branch), meaning hyp |

`w16` flags (code, `0xA7754`):

| Bit | Meaning |
|---|---|
| `0x01` | particles stay in the emitter's space: the spawner (`0xD843C8` …) bakes the emitter transform into the particle only when this bit is clear, and the class updates apply the emitter transform every frame when it is set (corrects the session-1 reading "extra transform update") |
| `0x02` | square size (height = width) |
| `0x04` | do **not** re-apply the start delay when looping |
| `0x08` | Model: extra transform step after the update (`sub_72580`) |
| `0x10` | loop: restart when the duration ends |
| `0x20` | burst: spawn once (when nothing has been spawned yet) instead of on the interval. The particles loop too: when the life runs out, the base update every class runs (`AleParticleBase_Update`, `0x6C020`) sets the age back to 0 instead of killing the particle (flags `|= 0x30` instead of `|= 0x18`), so a burst particle lives until a stop request ends it (all 7,167 burst elements of the corpus use end mode 2, which only the stop API `sub_9C004` triggers; 5,539 of them live 1 frame) |
| `0x40` | together with emitter flag `+320 & 0x40`: the spawn timer only advances while the manager value at `+0x15BC` is ≤ 180 (that value is not identified yet) |
| `0x100` | (kind 3) gap filling, see §2 |

Loader fix-ups (`aleo-format.md` §3) agree: old boolean `w14` became `0x20` (burst) and old
`w15` became `0x10` (loop).

`w17` end mode (code): `w17 & 3` = 1, or 2 together with emitter state 1/2, ends the
emitter's particles; with `w17 & 4` they are destroyed at once, otherwise each particle starts
a fade (`sub_69038`, length from `w19`). `w17 & 8` and `w17 & 0x70` select further fade
behaviour in the particle updates (`0x704DC`, `0x792CC`).

## 4. Particle

`AleParticleBase_Ctor` (`0x6DC3C`), `AleParticleBase_Update` (`0x6C020`, MB base vtable
`0x10BAE00` slot 2), `AleParticlePoint_Ctor` (`0x74844`, Point vtable `0x10BADC0`).

| Fields | Particle slot | Meaning | Grade |
|---|---|---|---|
| `w2 ± w3 %` | `+48` | life in frames; `+52` is the age | code |
| `w2 / life` | `+56` | curve time scale: curves are authored over the nominal life `w2` | code |
| `w34..w36 → w37..w39` | `+80/+84/+88` | **velocity** X/Y/Z in the emission frame (× effect scale); every class update does `position += step · v` (`0x7B35C`, `0x77120`). Session 1 read these as scale curves; that was wrong | code |
| `w40..w42` | `+96/+100/+104` | ± % on the first velocity key; the resulting ratio multiplies the whole curve | code |
| `w43..w45 ± w46..w48 %` | `+192/+196/+200` | initial rotation X/Y/Z in radians (2π ± 100 % = random spin) | code |
| `w49..w51` | added to `+192..+200` each frame × step | angular velocity, radians per frame (0.01745 = 1°/frame seen) | code |
| `w55..w57 ± w52..w54 %` | `+208/+212/+216` | orbital angular velocity: the Model and Line updates rotate the particle position about its origin by `step · (+208..+216)` (`0x791B0`, `0x79B48`); non-zero sets particle flag 1 | code |
| `w71 → w72` | `+224/+228/+232` | colour RGB keys, divided by 255 | code |
| `w73 → w74` | `+236` | alpha keys, divided by 255 | code |
| `w83` (index), `w84 → w85` | `+288/+292/+296/+300` | texture record `w83` drives UV animation: 12-byte keys `(u32 hold frames, f32 u, f32 v)` step through cells (`+296` countdown, `+300` key index), or a scroll speed from record `+0x4C` | code |
| `w24 ± w26 %` | Point `+400`, Free family `+464`, Model `+352` | base size: Point size, billboard width, Line size, Model uniform scale | code |
| `w25 ± w27 %` | Free family `+468`, Strip `+372` | billboard height (unless `w16 & 2`), strip width | code |
| `w28 → w31`, `w29 → w32`, `w30 → w33` | Free family `+472/+476`, Model `+336/+340/+344`, Strip `+368` | size multipliers over life: billboard width / height, Model scale X/Y/Z, strip width (`w29`); faded by `w17 & 0x10/0x20/0x40` | code |
| `w67 → w68` | position (`+0x20`) | force curves, a displacement per frame: kind 1 gravity (−Y), kind 2 push along Z (`aleo-format.md` §5.2) | code `0x765A0` |
| `w78` | position | moved toward the camera by `w78` | code `0x6E9EC` |
| `w123` | alpha | near-camera fade distance | code `0x6E88C` |

Class update functions (vtable slot 2): Point `0x79C78`, Line `0x792CC`, Free / Billboard /
BillboardY `0x7B35C` (the latter two through thunks `0x7C1B4` / `0x7C1B8`), Model `0x77B4C`,
Strip `0x77120`, StripBillboard `0x704DC`, Null `0xA8CF0`. Constructors: Point `0x74844`,
Line `0x740D0`, Free `0x739F4`, Billboard `0x74068` and BillboardY `0x74000` (both on the
Free base `0x73CF8`), Model `0x72784`, Strip `0x71E08`, StripBillboard `0x7233C` (Strip base
`0x720A4`), Null `0xA8A24`.

Key arrays are read the same way everywhere: if the count is 0 or 1 the first value is used;
otherwise the keys bracketing the current frame are linearly interpolated, and the value
clamps before the first and after the last key (`0x9EFC0`, `0x6C020`).

## 4a. Spawn shape (`AleEmitter_SpawnShape`, `0xD7FCE8`)

`w89` selects the shape, `w90` points at its block. Corpus counts are over all elements.

| `w89` | Count | Block | Behaviour (code) |
|---|---|---|---|
| 0 | 12,264 | none | point; direction spread from the emitter-time curves below |
| 1 | 98 | `{f32 length}` | random position on a segment along local Y, length × emitter scale Y; random spin about Y unless `w66 == 1` |
| 2 | 5,172 | `{f32, u32 n, ptr curve, u32 n, ptr curve}` | sphere shell: random direction, radius random between the inner and outer curves (MBON `sub_AC8220`); the leading f32 is not read there |
| 3 | 582 | `{f32 radius, f32 height, u32 n, ptr curve, u32 n, ptr curve}` | cylinder arc: angle random between the two curves (radians), position `radius · (sin θ, ·, cos θ)`, height random within ±height/2 (MBON `sub_AC8220`) |
| 4 | 381 | `{f32 x, f32 y, f32 z}` | box, handled by `sub_D7F300` |

Emission direction (MBON `sub_AC8220`, the x86-64 twin of `0xD7FCE8`, decompiles cleanly;
MBON offsets 260/264/268/276/284/288/292/300/308 are MB words 58/59/60/61/62/63/64/65/66
after pointer widening):

- `w66 != 1`: the direction is uniformly random (two random angles).
- `w66 == 1` (directed): `A = curve(w62→w64) + U(±curve(w58→w60))` and
  `B = curve(w63→w65) + U(±curve(w59→w61))`, all curves keyed by emitter frame; the random
  spread is drawn at 1/1000 resolution.
  The emission frame is `rows (cB, 0, −sB), (sB·sA, cA, cB·sA), (sB·cA, −sA, cB·cA)`: `A` pitches
  about X, `B` yaws about Y, and the particle leaves along the frame's +Y.
- Correction: `w62/w63` are the base direction angles, not a speed range. The initial speed
  word is not located yet.

## 5. Child emitters (kind 7)

Kind-7 elements draw nothing; their `w124 → w125` records start other elements of the same
file (`aleo-format.md` §6). MBON proved mode 2 = one-shot, `+0x08` interval, `+0x0C` initial
delay, `+0x10` attach-to-parent; the MB code path is the next item to confirm.

## 5a. Stage effect placements (code)

A stage FHM holds its effect pack (an `EIDX` node, owner `stg_<id>stage<id>`) and a placement
text at the FHM root whose lines are `obj,…` or `eff,…`. The parser `sub_98E648` keeps each line
in a 0x2E8-byte record:

| `eff` field | Record | Use |
|---|---|---|
| `EFFECT_ID` (upper-case effect name) | `+0x04` = `~CRC-32` | the `EIDX` key |
| `x,y,z`, `rx,ry,rz` (degrees), `sx,sy,sz` | `+0x08`…`+0x28` | transform (rotation × π/180) |
| name | `+0x2C` (16 bytes) | label |
| `dly,<n>` | `+0x3C` | first start frame |
| `int,<n>` | `+0x40` | repeat interval |

Other keys (`pid`, `ppm`, …) are skipped for `eff` lines. The scheduler `sub_98AB30` counts
frames; an entry fires once the count reaches `dly`, then whenever `(count − dly) % int == 0`
when `int ≠ 0` (each firing starts a new instance; older ones keep playing); with `int = 0` it
fires once and is removed.

Example, MB African Desert (305, `2C707A0D`): 3 × `EFF_STAGE05_EXP_001` (looping background
explosions, `int 0`) and 22 × `EFF_STAGE05_EXP_004` (sand plumes, `dly` 0–720, `int` 780 or 480).

**Placement scale.** `sub_6C7E10` builds the instance matrix of an `eff` record from the rotation
rows, each multiplied by `sx / sy / sz` (`+0x20..+0x28`), and the position. That matrix is the
parent of the root emitters (`sub_A7FA0` copies it to emitter `+0x70`; `sub_9ED34` composes the
emitter world matrix and keeps its row lengths at `+0xE0..+0xE8`). The spawners
(`AleSpawn_*_k*`, e.g. `0xD832B8` billboard Y, `0xD85E60` null) then:

- transform the spawn-shape offset by the full emitter world matrix, so the scale moves and
  spreads spawn positions;
- take the particle rotation from the emitter rows normalized to unit length (`sub_D7F0F4`, or
  inline `vrsqrtefp` in the null spawner), so velocities are not scaled;
- size the particle by `particle +0x144 = emitter +0xD4`, which `sub_9C78C` / `sub_A95B8` set
  to the definition header `+0x1C`; the billboard corners (`sub_67234`) are
  `w24 × size curve × +0x144 / 2`.

The instance scale therefore never changes the size or speed of world-space particles.

Emitter-space particles (`w16 & 1`, element `+0x40 & 1`) are different (session 15, E1). The
update shared by the free, billboard and billboard-Y classes (`0x7B35C`) builds the particle
matrix each frame and, at `0x7BAAC`, passes it to the class's emitter-space hook (vtable `+0x10`):
billboard `0x696B8` multiplies the camera-facing rows by the emitter world row lengths
(`+0xE0..+0xE8`) and the position by the full matrix; billboard Y `0x73480` multiplies by the full
matrix, then `0x72B94` re-faces the camera and restores each row length; free and model `0x67C10`
multiply by the full matrix. The corners (`0x67234`) are built from that matrix, so size, offsets
and apparent speed grow with the instance scale. EFX `0x80000` (follow emitter scale) is the
matching OB flag.

MBON (`CUSA15006_mapped.elf`, addresses 0x3FAE10 above those in `docs/mbon-gvs/stage-port.md`
§5.6) does the same: the emitter keeps the scaled parent matrix (`0xAC3C00`, `0xAC38B0`); the
world-space spawners (`0xAC4130`, null `0xAC7BF0`) transform spawn positions by the full matrix
and normalize the rows for the particle rotation (`0xAC4616..0xAC4798`); size is
`particle +0x16C = emitter +0xEC = header +0x1C` (`0xACACA0`); emitter-space draws multiply the
local vertices by the live emitter matrix without normalizing it (`0xAADDF0`, `0xAA8F60`).

Corpus: 170 of 184 MB `eff`
lines use 1.0; the others are Satellite Io `EFF_STAGE15_FIRE_001` 200 (fire billboards 275 × 175
units), Africa Tower `EFF_COMMON_ASSIST_001` 50, A Baoa Qu `EFF_STAGE23_EXP_001` 2 and Absolute
Defense Line `EFF_STAGE337_ELS_001` 2; the MBON stages repeat them.

## 6. Consequences for the OB port

- ALEO keys are in frames of the nominal life `w2`; OB EFXBN control sequences are keyed in
  percent of life (`0..100`, linear, clamped). Converting a key: `percent = 100 · frame / w2`.
  Emitter-level curves (`w7`, `w91..w108`) are keyed in emitter frames instead and need the
  emitter duration `w12` as their denominator.
- Colour and alpha are 0..255 integers; EFXBN expects floats.
- Random spreads are percentages of the base value; EFX uses the same relative model
  (`aleo-to-efxbn.md` §6.1).
- The full field map is `aleo-to-efxbn.md` §5.
