# ALE / ALEO ("OELA") effect system — research hub

Goal: understand the PS3-era Bandai Namco **ALE** effect system used by Full Boost (FB),
Maxi Boost (MB, arcade PS3) and Maxi Boost ON (MBON, PS4 port), well enough to convert
its effect definitions into Over Boost (OB) **EFXBN** effects. All three games are earlier
than OB and inside the scope of `ACCEPTABLE_USE.md`; OB stays the target.

This folder is the tracked research record. It is updated as the work progresses.

| File | Content |
|---|---|
| `README.md` | this hub: status, sources, anchors, open questions |
| `report.md` | **research report**: summary, format, runtime model, OB target, conversion rules, converter design, corrections, open items, evidence index |
| `plan.md` | work plan for the remaining items, with check boxes; kjjkjjzyayufqza's porting direction |
| `common-resources.md` | MB common → OB common: usage census, cross-pack references, texture and model match tables, kjjkjjzyayufqza's decisions |
| `converter-design.md` | the `ale_port` converter: inputs / outputs, shared pack, reader, tree, fields, resources, gates, implementation state |
| `aleo-format.md` | container formats: `EIDX`, `ALEO` header, element, sub-records, MB vs MBON layout |
| `aleo-runtime.md` | what the engine does with each field: classes, element kinds, emitter and particle semantics, spawn shapes |
| `aleo-shaders.md` | MB shader pack (`NSP3`), shader-id feature bits, render flags → shader / render state, PS Vita reference shaders |
| `aleo-to-efxbn.md` | OB target: fully named `SEfxElementData` (EFXBN block), EFX element types and spawn shapes, ALE → EFX field map |
| `research-log.md` | dated process log: what was tried, what was proven, what failed |
| `in-game-tests.md` | kjjkjjzyayufqza's in-game tests: deliveries, results, what is verified and what is not, known losses, candidate causes |

Game data, decrypted packs, IDA databases and full listings stay outside git
(`local-note/olea-research/`, excluded through `.git/info/exclude`).

## Naming: ALE, ALEO and "OELA" are one format family

- The effect namespace in the code is `ENG::EFF` (MB string `ENG::EFF::File Open Error [%s]`);
  MBON keeps C++ RTTI and names the emitter class `ENG::CAleEmitter`.
- The file tag is the four bytes `ALEO` written as a 32-bit word. MB (PS3, big-endian) stores
  `41 4C 45 4F` = `ALEO`. MBON (PS4, little-endian) stores the same word byte-swapped,
  `4F 45 4C 41` = `OELA`. MB has **no** `OELA` file: a scan of every pack of every MB
  version found 5,509 `ALEO` blobs and 0 `OELA`.
- FB uses the same big-endian `ALEO` (descatal's FBRepacker writes `ALEO` + version `0x6D`).
- The renderer constants use the same prefix: `ale_texture_A`, `ale_texture_B`, `ale_color`,
  `ale_uvscr`, `ale_uvscr_dist`, `ale_uvofs_texture_A/B`, `ale_distortion_uv`,
  `ale_soft_offset`, `ale_specular_param`, `ale_z_distance`, `ale_framebuffer`,
  `ale_depthbuffer` (MB `GAME_final.elf` rodata `0xF8C4C0..0xF8C5C8`).

The PS Vita title in the same series (EXVS-Force) is **not** ALEO: its effect packs hold
`EIDX` + `IBMB` (`.bmb`, folder `bmsln/`) + GXT textures + `BR3M` models. It keeps original
file names, which makes it useful for naming, not for field layout (see `research-log.md`).

## Status board

| Area | State | Where |
|---|---|---|
| Container: EIDX (MB, PSV) | decoded, with the registrar's skip rule and what a missed texture / model lookup draws | `aleo-format.md` §2 |
| ALEO header (MB) | decoded from loader `sub_98C90` | `aleo-format.md` §3 |
| Element (MB 0x1F8 / MBON 0x26C) | **all 126 words assigned** with consumer addresses; 4 words carry no reader (`w15` legacy, `w16 & 0x80`, header preview fields) | `aleo-format.md` §4 |
| Byte coverage | every byte of all 5,312 MB files assigned: 0 unexplained, 0 overlaps, padding = 32-byte alignment, block order verified | `aleo-format.md` §8, §9 |
| Texture record (MB 0x80 / MBON 0x8C) | all fields decoded (corner UVs in pixels, UV modes, scroll, cell keys, flips, addressing) | `aleo-format.md` §6 |
| Child-emitter records | two lists: `w69→w70` per emitter, `w124→w125` per Null particle (MB code); record fields from MBON | `aleo-format.md` §5.3 |
| Force curves `w67→w68` | kind 1 gravity, kind 2 local-axis acceleration (MB code) | `aleo-format.md` §5.2 |
| Effect / texture / model name hashing | CRC-32 (zlib) of the name; effect names are upper case | `aleo-format.md` §2 |
| Keyframe blocks | decoded: int / float / RGB / alpha / UV keys, linear, clamped | `aleo-format.md` §5.1, `aleo-runtime.md` §4 |
| Element kinds (word 0) | decoded in both builds: 0 Point … 8 StripBillboard | `aleo-runtime.md` §2 |
| Emitter fields (timing, spawn, LOD, transform curves, flags) | decoded from code | `aleo-runtime.md` §3 |
| Particle fields (life, velocity, size, rotation, spin, orbit, colour, alpha, UV, camera offset, near fade) | decoded per class (constructors and updates of all 9 classes) | `aleo-runtime.md` §4 |
| Emission shape (`w89/w90`) | types 0..4 decoded (point, line, sphere shell, ring, box); axis details open | `aleo-runtime.md` §4a |
| MB shaders | all 874 programs extracted from pack `13EF382B`; ALE and strip families disassembled; feature bits decoded | `aleo-shaders.md` |
| Render flags → shader id / render state (models, strips) | decoded; billboard key path open | `aleo-shaders.md` §3, §3a |
| Blend mode `w75` | 0 alpha / 1 additive / 2 subtractive (data) | `aleo-shaders.md` §3a |
| Per-class draw paths (Line, Strip, Model, Billboard variants) | strip geometry (`w4/w5/w6`), quad pivot and size, model texture sets, sampler codes (0 wrap, 1 clamp, 2 mirror, 3 border) decoded | `aleo-format.md` §4, §6 |
| Effect name dictionary | 5,070 of 5,218 MB effect hashes named (local, `local-note/olea-research/mb/names/`) | `research-log.md` |
| OB EFXBN target | every field of `SEfxElementData` named (shader reflection); element types 1/3/5/6/8/9/10/11; key arrays, random model, time unit, `actionFlags` / `delete_settings` / `extraFlags` bits, `blendState` presets, billboard modes, texture parameters decoded | `aleo-to-efxbn.md` §2–§8 |
| ALEO → EFXBN mapping | table with conversions for every ALE field; addressing, soft range, env map, depth / culling defaults, strip limits settled; remaining losses listed | `aleo-to-efxbn.md` §5, `report.md` §6 |
| MB common → OB common | census, cross-pack references, texture / model matches, kjjkjjzyayufqza's decisions; 26 swaps checked against the boot package `0x1587139A` | `common-resources.md` |
| Converter | `ale_port` built; the whole MB corpus converts and passes the static gates; in-game test pending | `converter-design.md` §8, `plan.md` Phase B |
| Stage effects | MB `eff` placements → OB EFFECT rows + stage effect folder `0/1` (`ale_port stage`); all 24 MB stages with `eff` lines delivered (184 rows) | `converter-design.md` §9, `aleo-runtime.md` §5a, `aleo-to-efxbn.md` §8a |
| In-game result | all 63 MB stages load (objects fixed in session 9); kjjkjjzyayufqza: placements and effects about 70% right, some still slightly off; effect likeness rated about 10% in test 2, visual conversion never compared with an MB render | `in-game-tests.md` (test 4, open items) |
| PS Vita IBMB format (EXVS-Force) | container, node tree, pointer fix-up, pools, global params, schedule block decoded; 445 / 445 files parse with every byte claimed; per-type scalar words and curve targets still unnamed | `ibmb-format.md`, `local-note/force-unit-port/tools/ibmb.py` |

## Sources

| Source | Path | Notes |
|---|---|---|
| MB PCB dump | `D:\MAXI BOOST (ver24.07 GAME PCB)\dev_hdd0\game\SCEEXE000\USRDIR\GEM` | base `EXMB.psarc` + 24 patch versions; readers in `E:\research\mb_research\tools` |
| MB final build | `E:\research\mb_research\work\GAME_final.elf` (+ `.i64`) | PPC64 BE, 32-bit pointers; analysis copy `local-note/olea-research/ida/` |
| MBON | `E:\shadps4\PKG\CUSA15006\archives`; IDB `local-note/stage-batch-20261011/heliopolis-source/CUSA15006_mapped.elf.i64` | x86-64 LE, 64-bit pointers |
| OB (target) | `E:\OBHK0.3_v27\vsac27_Release.exe.i64` | EFXBN consumer |
| EXVS-Force (PS Vita) | `D:\vita3k\gundam解包` | original folder/file names; `COMP` zlib FHM packs, little-endian |
| descatal FBRepacker | `E:\research\descatal_ref\FBRepacker` (commit `3373b34`) | `Data/MBON_Parse/ParseALEO.cs`, `PAC/Extract/FileTypes/EIDX.cs` |
| descatal BoostStudio | `E:\research\descatal_ref\BoostStudio` (commit `6cb8d8a`) | FHM/TBL/PSARC/NUD/VBN; no ALEO parser |

## Native anchors

MB `GAME_final.elf` (TOC `r2 = 0x14D6E78` for the functions below):

| EA | Role |
|---|---|
| `0x66190` | EIDX registrar: loads each ALEO, registers textures (`NTP3`, per-texture name CRC) and models (name CRC) under a group id |
| `0x98C90` | ALEO loader: magic `ALEO`, version 100..109, copies and relocates, version fix-ups |
| `0x98054` | element relocator (defines every pointer word of the 0x1F8 element) |
| `0x97B94` | texture-record relocator (0x80 records, name → CRC) |
| `0x97A6C` | effect file open (`ENG::EFF::File Open Error [%s]`) |
| `0xD59C18` / `0xD59C28` / `0xD59C38` | CRC-32 init / update / final (result stored as `~state`) |
| `0xA4F1C` / `0xA7754` / `0xA71F4` | emitter start / update / spawn-by-kind |
| `0x9EFC0` | emitter curve evaluation (particles per spawn, emitter offset / rotation / scale, UV offset) |
| `0xA4388` / `0xA46DC` | distance LOD factor / spawn-interval reset |
| `0xD83E18` … `0xD865FC` | per-kind spawners (table in `aleo-runtime.md` §2); `0xD7FCE8` spawn shape |
| `0x6DC3C` / `0x6C020` | base particle constructor / per-frame update (base vtable `0x10BAE00`) |
| `0x74844` | Point particle constructor (vtable `0x10BADC0`) |

MBON mapped ELF (earlier session, `docs/agent-sessions/2026-10-11-heliopolis-source-motion-effects.md`):
`AA4D30` OELA/EIDX loader, `ABE210` element relocator (620-byte stride), `AC4130` element
factory (kind 7 → vtable `164F898`), `ACA670` / `ACAAA0` child-emitter update, RTTI
`ENG::CAleEmitter` typeinfo `164F840`, `AC8220` spawn shape and emission direction (twin of
MB `0xD7FCE8`).

OB `vsac27_Release.exe` (same note): `1408EF9E0` pack registration (kind 0 EFXBN, 1 texture,
2 model, 3 animation), `140174B30` EFXBN texture-parameter binding, `140145DF0` draws only
EFXBN raw types 1/3/5, `140146590` normalises type-9 wrappers by their first child. Session 2
added the key-array, curve, blend-preset and shader-key functions (`aleo-to-efxbn.md` §9).

## Open questions (ordered)

See `report.md` §9 and `plan.md`. In short:

1. Visual fidelity (`plan.md` B8, `in-game-tests.md`): the converted effects play but look
   about 10% like MB. Needs an MB reference and a per-effect comparison, starting with
   `EFF_STAGE05_EXP_004` (22 of 25 placements, directed-ring emission dropped). The
   "slightly off" spots of test 4 need kjjkjjzyayufqza's list; candidates (rotation order, dropped
   `obj` scale, object programs, program-started effects, breakables) are in
   `in-game-tests.md` "Open items after test 4".
2. How MB triggers unit effects (unit scripts, bullet depiction) and how that maps to OB
   triggers (`plan.md` C6; stage `eff` placements are done).
3. MBON corpus run of the converter (the `mbon` profile is implemented; only the MB corpus
   has been converted end to end).

Settled already (do not redo): containers, pointer map, kind map, emitter timing/spawn/LOD,
emitter transform curves, the byte-complete ALEO layout (`aleo-format.md`, coverage check),
particle life/velocity/size/rotation/colour/alpha/UV, name hashing, spawn
shapes, MB shader features, the whole EFX element struct with its key arrays, random model,
time unit, flag words, blend presets, billboard modes and texture parameters, texture
addressing on both sides, the soft-particle formula on both sides, the MB frame step, and the
MB common → OB common census and match.
