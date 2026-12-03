# ALE effect research — process log

Newest entry last. Each entry: what was done, what it proved, what failed or stays open.
Local scripts referenced here live in `local-note/olea-research/tools/` (git-excluded);
their outputs (game data, samples) stay local too.

## 2026-10-18 — session 1: containers, loader, corpus

### Starting point

- Prior MBON work (`docs/agent-sessions/2026-10-11-heliopolis-source-motion-effects.md`)
  had located the MBON OELA loader, the 620-byte element relocator, the kind-7 child
  spawner and the child-record timing fields while porting Heliopolis. Effects were never
  converted; the stage port lists them as not converted (`docs/mbon-gvs/stage-port.md`).
- OB EFXBN is documented outside this repo (`E:\research\efxbn`, summary
  `docs/efxbn-current-analysis-summary.md`).

### References pulled

- Cloned descatal FBRepacker (`E:\research\descatal_ref\FBRepacker`, `3373b34`). Useful
  files: `Data/MBON_Parse/ParseALEO.cs` (MBON → FB down-conversion: 155-word MBON set,
  126-word FB set, 29 widened pointers, extra-data kinds), `PAC/Extract/FileTypes/EIDX.cs`.
  `Data/DataTypes/ALEO.cs` is an empty class; no field names exist in either descatal repo.

### MB corpus

- `mb_effect_inventory.py` walked all 10,884 pack versions of the PCB dump (base + every
  patch). Effect blobs are found by the tag at `+4` (the FHM child "magic" is the size).
  Result: 353 `EIDX` nodes and 5,509 `ALEO` blobs over all versions; 337 packs in their
  latest version; **0 `OELA`**. The user's working assumption "MB uses OELA" is a byte-order
  artefact: MBON (little-endian) shows the same tag as `OELA`.
- Samples of the latest version of each pack were written to
  `local-note/olea-research/mb/samples/` (38 MB).
- `aleo_field_profile.py` profiled all 126 words over 18,497 elements. The pointer words
  match FBRepacker's FB list exactly (8, 31–33, 37–39, 60–61, 64–65, 68, 70, 72, 74, 81,
  85, 87, 90, 94–96, 100–102, 106–108, 125). Word 0 takes 2/3/4/5/7; words 111–118 hold a
  `.nud` name exactly when word 0 is 5.

### MB code (IDA, isolated copy `local-note/olea-research/ida/GAME_final.elf.i64`)

- String `ALEO` (EA `0xF8B3E8`) is reached through TOC slot `r2-0x6B30`. The MB ELF has
  several TOC bases (`0x14D6E78`, `0x14E6E18`, `0x1506DC8`, `0x1536CD0` ...), so a raw
  scan for `lwz rX, d(r2)` returns false hits from functions with another `r2`; IDA's
  operand comments confirm which hits use `0x14D6E78`. Helper: `ida/toc_refs.py`.
- `sub_98C90` = ALEO loader (magic, version 100..109, relocation, version fix-ups).
- `sub_98054` = element relocator; gives the exact pointer tree (format §4.1), the variant
  records at `w68`, the 20-byte records at `w70` and `w125`, the typed block at `w90`, and
  the inline model name hashed into `w111`.
- `sub_97B94` = texture-record relocator: 0x80-byte records, name hashed into word 0,
  pointers at `+0x68`, `+0x74`, `+0x7C`. This explains MBON's 140-byte records
  (0x80 + three widened pointers).
- `sub_66190` = EIDX registrar; effect name lookup is by CRC-32. Proven on Side 7:
  `crc32("EFF_STAGE01_EXP_001") = 0xA9D9146A`.

### PS Vita EXVS-Force (`D:\vita3k\gundam解包`)

- 4,999 files with original names. Packs in `85pack/` are `COMP` + zlib FHMs,
  little-endian, absent children have offset 0 (`tools/psv_fhm.py`).
- Effect nodes are `EIDX` (little-endian, 0x84-byte name records) + `IBMB` + `GXT` +
  `BR3M`. `IBMB` (`.bmb`, 201 files under `bmsln/`, e.g. `common_assist_001.bmb`) is a
  different, verbose format, not ALEO. No `ALEO`/`OELA` anywhere in the Vita data.
- Useful for names: `06eff/_efp/efp_debug_idname.txtio`, `bulletDepictionDebugIdName.txtio`
  (signed CRC → `"EFP_RX78_AURA_001"`), `*_stage_effect.csv` per stage, and the `.bmb` stem
  names (`common_beam_001` …) that mirror FB/MB `EFF_COMMON_*` names.

### Class map and kinds

- MBON RTTI (`tools/mbon_rtti.py`): the mapped ELF stores unbiased pointers (IDA address =
  value + `0x400000`) and keeps vtables in the `0x61000010` (SCE RELRO) segment. Parsing
  typeinfo → vtables gave the full `CAleParticle*` tree. IDA `xrefs_to` on the vtables timed
  out on this database, so `tools/mbon_lea_refs.py` scanned the raw code for RIP-relative
  `lea` instead: each concrete vtable is installed once, all inside or under `sub_AC4130`.
- The MBON factory switches on element word 0 through an 8-entry jump table (`0xFD8F6C`);
  the default case tests 8 (StripBillboard) and sends everything else to Line.
- MB was located independently: the camera-distance LOD loop reads element `+0x140/+0x144`;
  a raw PPC scan for paired `lwz 0x140/0x144` found `0xA4388`, whose callers lead to the
  emitter start/update/spawn functions. `0xA71F4` dispatches on word 0 with the same map.

### Emitter and particle semantics

- Bulk decompiles with idalib on a second isolated copy (`tools/idalib_batch_decompile.py`,
  502 functions in `0x90000..0xC0000`, 304 in `0x66000..0x90000`, the spawners in
  `0xD7F000..0xD90000`; local only). Reading them gave the emitter timing, spawn, LOD,
  emitter transform curves and flag bits, and the particle life, scale, rotation, spin,
  colour, alpha and UV fields (`aleo-runtime.md`).
- Correction to the first data reading: `w31..w33` are **not** the particle scale; the scale
  curves are `w37..w39` (base constructor and update). `w31..w33` belong to per-class
  updates (`0x792CC`, `0x704DC`).
- The MBON IDB's function boundaries around `AA6890..AA7D20` are wrong (several vtable
  targets are "not a function" or fall inside a neighbour), so MB was used for field work.

### Effect names

- `tools/mb_effect_names.py`: candidate names from every ASCII `eff_/efp_/stg_/se_` token
  in all MB packs (13,475 tokens), the EIDX texture/model names and the Vita names, tried as
  upper-case `EFF_*` CRC-32. Result 3,379 of 5,218 distinct effect hashes.
- `tools/mb_effect_names_brute.py`: `EFF_<scope>_<middle>_<NNN>` over 372 scopes, 284 middle
  parts, `NNN` 000..299 (31 M CRCs). Result 1,691 more, 5,070 total. Every brute-forced name
  uses a scope already proven in the same EIDX (0 inconsistent); 148 hashes stay unnamed.
  Dictionary: `local-note/olea-research/mb/names/mb_effect_names_final.json`.

### Open after session 1 (superseded by session 2)

See `README.md` "Open questions" as of session 1. Next concrete steps were: decode
`AleEmitter_SpawnShape` (`0xD7FCE8`), the draw paths, MB kind-7 child records, then the
EFXBN side.

## 2026-10-19 — session 2: spawn shapes, MB shaders, the OB target struct

### Side task finished first

The 63 MB stage folders were renamed from `mb_000NN_<hash>` to name-based folders using the
MB stage list (local report, not tracked). Static gates passed; no in-game run.

### ALE spawn shapes and render state

- `AleEmitter_SpawnShape` decoded: `w89` 0 point, 1 Y segment, 2 sphere shell (two radius
  curves), 3 ring, 4 box (`aleo-runtime.md` §4a).
- Render words: `w75` blend, `w76` bits → depth test / write / alpha test, texture record
  `+0x20` addressing (`aleo-shaders.md` §3a). `sub_5C6CC` is the view/projection selection,
  not blending (earlier reading corrected).

### MB shaders

- Pack `13EF382B` holds 69 `NSP3` blocks with 874 Cg programs; ALE programs are ids
  `0x3F000000 | features` in block 62, strips `0x3100000x`. Disassembled with the PS3 SDK
  `sce-cgcdisasm`; feature bits decoded (`aleo-shaders.md`).
- PS Vita EXVS-Force `.pp` / `.vo` shader names spell the same feature set (C, T1, T2, Dist,
  SFT, FOG, AT…), used as naming cross-check only.

### OB target: `SEfxElementData`

- The OB EFX compute-shader pack (44 shaders) carries DXBC reflection; `dxbc_rdef.py` reads
  the struct `SEfxElementData` (880 bytes = the EFXBN 0x370 block) with every member named,
  plus `SEfxElementInstance`, `SEfxEmitterInstance`, `SEfxElementParentData`,
  `SEfxTextureParameter` (184 bytes = the EFXBN 0xB8 blocks) and the draw-info structs.
- First pass: 3Dmigoto HLSL annotated with field names. Failure: 3Dmigoto renders
  `store_structured` without its source operand, so writes were unreadable.
- Fix: `dxbc_asm_annotate.py` disassembles with Microsoft's disassembler and names every
  structured load and store from the shader's own binding table. All of §6–§8 of
  `aleo-to-efxbn.md` was read from these listings.

### OB CPU side (isolated IDB copy)

- `sub_140145DF0` copies each block to slot `+0` (raw = runtime − 8), `sub_140146590`
  normalises, `sub_1401466E0` resolves the 18 key arrays (size 1 → inline value, size > 1 →
  curve row), `sub_14016C6E0` evaluates curves at `100 · ratio` with clamping.
- `sub_1401774B0` maps `blendState` to blend presets: 0 opaque, 1 alpha, 2 additive,
  3 subtractive, 4 premultiplied. MB `w75` shares (0 = 38 %, 1 = 62 %) match the EFX corpus
  (alpha minority, additive majority), giving ALE 0/1/2 → EFX 1/2/3.
- `sub_1401470F0` builds the drawer shader key from flags (`aleo-to-efxbn.md` §7.5).

### Corpus

- `efxbn_corpus_stats.py`: per element type flag-bit and enum counts over 36,737 blocks.
  Element types 8 (light), 10 (post effect), 11 (field effect) identified from the fields they
  alone set.

### Emission direction

- MB `0xD7FCE8` hides its direction maths in AltiVec stack traffic that Hex-Rays drops. The
  MBON twin was found through the float constant 6283.0 (`2π · 1000`, used to draw random
  angles): `sub_AC8220`. Its x86-64 decompile shows `w62/w63` are base direction angles and
  `w58/w59` their spreads (directed mode `w66 == 1`); the earlier "speed range" hypothesis was
  wrong.
- The OB spawn shader does the same with `spawnFormKeyArrayInfo[2..3]` and `spreadX/Y`
  sampled at the emitter's life ratio.

### Open after session 2

`aleo-to-efxbn.md` §10.

## 2026-10-19 — session 3: byte-complete ALEO layout

Goal set by the user: every byte of the ALEO format accounted for before writing the
converter.

### Structure

- `tools/aleo_layout.py` claims every reachable structure as a labelled byte range and
  reports the rest. First run: 67,320 unexplained bytes, all behind the `w68` records. The
  record targets turned out to be `{u32 n, ptr keys}` curve blocks; after adding them the
  corpus has 0 unexplained bytes and 0 overlaps. All gaps are zero padding shorter than 32
  bytes that end on a 32-byte boundary. A second check confirmed the block order (header,
  elements, per-element blocks in word order, texture names, model names) on every file.

### Semantics

- `tools/element_xref.py` indexes element-word reads in the batch decompiles with alias
  tracking (owner slots `+16` particle / `+24` emitter, array aliases, constructor
  parameters). Passing all nine class constructors as element parameters exposed the size
  words.
- Class vtables were resolved through the PPC function descriptors (`0x11DD8xx`): update and
  constructor of every class are listed in `aleo-runtime.md` §4.
- Corrections to session 1: `w34..w39` are **velocity** curves (every class update
  integrates `+80..+88` into the position), not scale; `w28..w33` are the size multipliers;
  `w24/w25` are base width/height; `w55..w57` are an orbital angular velocity; `w16 & 1`
  keeps particles in the emitter's space.
- New: force curves (`w67`, `sub_765A0`), two child lists (`w69` per emitter, `w124` per
  Null particle), transform slot id (`w88`), child-only flag (`w110`), inherited transform
  parts (`w109`), bounding sphere (`w119..w122`), near-camera fade (`w123`), camera offset
  (`w78`), strip geometry (`w4/w5/w6`), texture-record corners/modes/flips, header effect
  scale / loop / life / secondary-camera flag.
- Raw scans: `ppc_disp_scan.py` (D-form displacements), `ppc_chain_scan.py` (pointer chains),
  `ppc_flag_masks.py` (bit masks on flag words), `ppc_window.py` (capstone windows).
  Pitfall: capstone stops a range listing at the first undecodable word, so range scans
  must decode word by word.
- Unread fields: header `+0x10..+0x18` (with the secondary-camera flag only) and
  `+0x2C..+0x38` (editor preview values), `w15` (legacy), `w16 & 0x80`.
- End modes: the stop API `sub_9C004` writes a stop mode into every emitter; `w17 & 3`
  selects whether particles end at the emitter end (1), on stop only (2) or never (0), and
  `w17 & 4` kills instead of fading. Mapped to EFX `delete_settings`.
- Texture sets: `w82 = 2` occurs exactly with `w84 = 2` (two colour textures); set B
  (`w86/w87`) holds the UV-distortion textures and appears only with `w76 & 0x1000`.
- MBON: `aleo_layout.py` gained an MBON profile (little-endian, 64-bit offsets, header 0x6C,
  element 0x26C, texture record 0x8C, child record 24). The five Heliopolis definitions
  resolve completely; their padding holds exporter leftovers instead of zeros.

### Open after session 3

`aleo-to-efxbn.md` §10.

## 2026-10-19 — session 4: loose ends and the report

- EFX spawn form 5 is the directed point: the shader builds the directed set `{5, 6, 7, 8,
  10}`; 3 (ring) has no directed variant. `emitAreaType` 1 fills the shape's volume.
- OB `cullingType`: the rasterizer preset `sub_140177660` goes through the nu → D3D11 table
  `0x141AA7C88 = {3, 2, 1}`; 0 = no culling, 1 = back, 2 = front. The first reading (from the
  preset alone) had it backwards and was corrected the same session.
- OB blend presets re-checked against the nu → D3D11 factor / op tables (`0x141AA7CD8`,
  `0x141AA7D18`); the labels stand.
- MB child nodes: mode 0 fires when the owner ends (`sub_A98E4`), 1 repeats on the interval,
  2 fires once (`sub_A97A4`); attach links the child to the owner (`sub_A95B8`).
- Texture addressing codes: traced to the libgcm address-register writers; MBON has no
  immediate store of the codes, the translation stays open.
- Wrote `report.md`.

## 2026-10-19 — session 5: porting direction, common resources, loose ends

### Direction from kjjkjjzyayufqza

The goal is a port with minimal changes, not a faithful PS3 recreation: convert MB effects to
EFXBN, mix with OB effects where needed, use OB common resources wherever MB effects use MB
common ones, and bring unmatched cases to kjjkjjzyayufqza. `plan.md` was rewritten around it.

### Common resources (`common-resources.md`)

- MB common pack `FABAA98C` (`EIDX` owner `common`): 76 % of the other effects use it.
- OB unit effects already reference the OB common effect pack by hash (297 packs), so a swap
  is a hash change.
- Textures were decoded on both sides (VS2 nutexb: `46XT` footer, BC3, linear data) and
  matched by NCC ranking, a relative-error identity test and a visual check of every pair.
  The identity metric misses art re-rendered at a higher resolution (`water_001` →
  `water_004`), and NCC alone over-matches radial glows; the visual check decides.
- Models: only `hit_001` = `line_001` matches geometrically (OB × 0.4); the published
  ssbh_data_py cannot read VS2 numshb, `exvs2_json inspect --raw-fields` can.

### Loose ends closed

- Addressing: the GCM backend splits the engine sampler word into S / T / R nibbles and maps
  them through `byte_F71D60` (`sub_4A8F1C`); ALE `+0x20` 1 / 2 / 3 → clamp / mirror / border,
  0 → wrap. OB `addressing_mode` uses the same order (`sub_1401777A0` → `sub_140086C30`).
- Depth / culling: the `w76` depth bits never occur in the corpus, the culling bit on 69
  elements. The per-batch consumer of the state word was not traced (the global pass presets
  `sub_B9834` / `sub_BA084` were, they are not the effect path); approximations are recorded.
- Frame step: manager `+0x1070` starts at 1.0 (`sub_605A8`) and is passed to every emitter
  update (`sub_11438` → `sub_5EBAC` → `sub_9BAD8` → `AleEmitter_Update`).
- Soft particles: MB fragment program `3F000014` and OB pixel shader `ps-2C838870E9437EC4`
  compute the same fade; `w79` (every soft draw, not only strips) copies to
  `softParticleRange`.
- OB model shading: env map strength `reflectionPower %`, highlight = GGX with
  `highlightPower %` as F0 (`ps-C42E569AA2D75424`); MB env strength `w18 / 100` maps, the MB
  specular exponent does not.
- Strips: EFX caps a strip at 32 segments; `actionFlags 0x8000 / 0x40000000` are tail / head
  alpha fades, `extraFlags 0x80` stops new segments on a parent state.

### Open after session 5

`plan.md`: kjjkjjzyayufqza's review A6, converter (Phase B), triggers (C6).

## 2026-10-19 — session 6: converter on the whole corpus

kjjkjjzyayufqza answered A6 (recoloured and similar → OB textures; everything without an OB match
→ one shared pack, textures, models and EFXBN) and asked for Phase B. The converter
`ale_port` was written (`converter-design.md` §8) and run on every MB pack.

### Stale `EIDX` records

- First corpus run: 334 / 336 packs converted. The two RX-78 packs `3DDB4FE2` / `F1714F7C`
  failed on `eff_rx78_nozzle_011.nud`, which the pack holds but whose `EIDX` record points at
  entry 29, an `ALEO`. The node has 32 entries; three effect, one texture and two model
  records name an entry of the wrong type or past the end (25, 26, 28, 29, 32, 33). The
  registrar `sub_66190` checks the load type and skips them, so the game never registers
  those names.
- What the game draws for a miss (MB IDA): `sub_A6730` resolves textures with `sub_5E90C`
  and binds the default texture on a miss; the model is `sub_5E8AC` with no default, stored
  at emitter `+0x12C`. `AleSpawn_Model_k5` (`0xD84978`) hands it to each particle through
  vtable slot 8 (`sub_67118`, particle `+0x1C0`), and the draw `sub_68954` returns when it is
  0. OB binds its pool default for a `-1` colour slot (`sub_140174B30`).
- Converter: such names resolve to "no resource"; a model element becomes a null particle, a
  colour slot stays unbound, a distortion slot is an error. 336 / 336 then.

### Common map checked against the real boot package

- The Phase A texture tables were made against the `vs2/x64` unpack. The package OB loads
  (`0x1587139A`, `com/file/006effect/000common_001`) has `ring_001` as a model only; no OB
  package has a `ring_001` texture. The two swaps onto it (`ring_002` same art, `ring_001`
  similar) were withdrawn → shared pack; the map has 26 swaps. The other 22 target textures
  are byte-identical in both unpacks.

### Gates

- 5,308 EFXBN (5,175 unit / stage + 133 common): parse → rebuild byte-identical; every
  colour-map hash and model handle resolves in the staged files or in `0x1587139A` with the
  shared pack appended (import run on a copy under `tmp/`, 244 entries).
- Vertex colours: 3,566 of 3,574 distinct MB effect models reach byte 255, confirming the
  byte / 255 reading.
- Doc fix: `aleo-format.md` §2 said a multi-texture NUT registers every texture; the
  duplicate check keeps only the first.

### Open after session 6

`plan.md`: in-game test (B7), triggers (C6), an MBON corpus run; the two engines' default
textures are not identified (2 elements depend on them).

## 2026-10-19 — session 7: stage effects, first test delivery

kjjkjjzyayufqza asked for a first in-game test on an MB map whose port had left the effects out.

### Where OB keeps stage effects

- Not a separate effect pack: the stage pack's own folder `0/1` (kjjkjjzyayufqza pointed at
  `201stage201/0/1`). The mod copy of `201stage201_structure.json` had all its hashes zeroed;
  the vanilla pack in the dplcache carries them: EFXBN item unk3, effect model folder unk3 2 +
  unk5, colour map item unk3, each the CRC-32 of the lower-case stem
  (`eff_201stage201_air_001` = `0xD3D77A6B`).
- EFFECT rows (`sub_1405CB930` → `sub_1405C9FD0` → `CStageObjectDriverStationaryEffect`): the id
  is lower-cased and hashed (`sub_140177BE0`); the driver (`sub_1405F4770`) starts the effect
  `TIME_OFFSET` frames in, once.

### MB side

- `sub_98E648` parses `obj` / `eff` lines; for `eff` only `dly` and `int` are read.
  `sub_98AB30` fires at `dly`, then every `int` frames (new instance each time), once when
  `int = 0`. So `dly` → `TIME_OFFSET`, and `int` needs a repeating EFXBN.

### Implementation

- `convert::convert_repeating` (looping root emitter → null particle carrying the converted
  roots; null life = longest subtree), `ale_port stage`, the stage packer's converted-effect
  folder, `prepare_stage_repack_workspace` + `mbon_tool stage-port workspace` (Scene Editor repack
  now shares it). `.efxbn` joined the stage packable extensions.
- Delivered MB African Desert (`0x260A3F80`, 25 placements) and `0x1587139A` with the shared
  pack, packed with `compression.js`, re-read byte-identical (`converter-design.md` §9).
- Found: a forced rebuild of an extracted vanilla stage drops its effect hashes (index-named
  files); recorded, not changed.

## 2026-10-19 — session 8: boot crash of the first delivery, fixed

kjjkjjzyayufqza reported a crash at boot. The 13:59 run (no mod packs) booted; both runs with the
delivery crashed about one second after `[GAME-LOG]1587139a`, each at a different place: decode
threads reading `0xFFFFFFFFFFFFFFFF`, a `_com_error` from a compute dispatch, a heap allocator
write. That pattern is heap corruption during the load of the boot pack.

- Ruled out first: EFX table capacity. `CEfxEffectManager3rd` (`sub_140143850`) holds element
  info, float-key and texture-parameter tables of 16,384 entries, a 4,096-entry parent table
  (live instances) and a 2,048-entry effect id list; the boot pack uses 4,814 / 1,369 / 3,098.
- Ruled out: compressed pages over 64 KiB (largest 65,145 bytes) and tree counts (every folder
  holds its declared children, depth 3 as recorded at meta `0x20`).
- Cause: the per-type layout. Type table counts 260 / 172 / 172 / 172 / 659, file table
  199 / 122 / 122 / 122 / 870: `compression.js` gives a row the type number of the distinct
  `fileType`s seen so far, so the 394 appended rows all went to type 0, past its buffer. The
  stage pack had the same fault. The pre-change stage pack (Rust packer, which regroups rows
  itself) is consistent. A second fault: imported model folders listed joint table, model,
  mesh, skeleton (name sort); `SetupNewFormat` loads in order and throws on a model before its
  mesh. Neither shows in any JSON-level check.
- Fix: `format::fhm2d_pack_order` (packer row order, tree remap, structure gate, packed layout
  check), used by the effect editor's structure writer, the stage rebuild and `ale_port
  import`; model files in load order; `ale_port check`. Tests: `fhm2d_pack_order_test`,
  `effect_folder_packer_order_test`, `stage_model_folder_test`.
- Rebuilt and redelivered both packs from vanilla; checks on the packed files, the reference
  and collision gates, the table budget, the model files, the placement numbers and the repeat
  timing are in `converter-design.md` §9.
- Other structures kjjkjjzyayufqza keeps are not in packer order either (every MB stage structure
  written before the fix, three edited unit effect folders); they pack correctly with the Rust
  packer, and `ale_port check` names the first misplaced row before a `compression.js` run.

### kjjkjjzyayufqza's second in-game test (2026-10-19)

The rebuilt packs boot and the stage plays its effects. kjjkjjzyayufqza: they look about 10% like the
originals and seem random. Nothing in the converter has ever been compared with an MB render,
so this is the first measurement of the visual conversion. State, verified / unverified items,
the converter notes of the placed effects and ranked hypotheses: `in-game-tests.md`; next work:
`plan.md` B8.

## 2026-10-26 — session 9: burst particles loop until stopped

User in-game test of the Perfect Gundam port: the back special shot (mortar, MBON
`EFF_PDAM_BEAM_021`) flew as a flat ribbon. The effect is a kind-8 strip (width 5, 30-frame
history) plus a 3D shell model (kind 5, life 1, `w16 0xA1`).

- Not the strip: kind 8 differs from kind 6 only by the constructor flag `+384` (`0x7233C`),
  which `sub_68DC8` uses to take the edge offsets through the emitter matrix; none of the strip
  functions read (`0x704DC`, `sub_68DC8`, `sub_69048`) uses the camera (`aleo-to-efxbn.md` §5).
- The shell: `AleParticleBase_Update` (`0x6C020`, run by every class update) resets the age when
  the life runs out and the element has `w16 & 0x20`, so the 1-frame model lives until the stop
  request (`sub_9C004` is the only writer of the emitter stop state `+348`). The converter mapped
  `0x20` to "spawn once" only; the EFX particle died after one frame and the ribbon was all that
  stayed.
- Corpus: 7,167 of 18,497 MB elements set `0x20`, every one with end mode 2 and no emitter loop;
  5,539 live 1 frame. OB uses the same shape: about 1,300 particle blocks loop
  (`actionFlags 0x1`), 116 of them 1-frame models fading on stop (`delete_settings 0xD0002`),
  including OB's own beam body (common item 768). EFX ends a particle on the root stop request
  only (`delete_settings`, §7.2), not when its emitter dies.
- Fix: `convert.rs` `particle_block` sets `ACTION_LOOP` for `w16 & 0x20`; `subtree_frames`
  treats a looping particle like a looping emitter (the repeat wrapper refuses it). PG re-port:
  28 particle blocks of 14 effects gain the bit, nothing else changes; all 155 stages rebuild and
  pass, the MB stage effects that change are Extreme Fatality's galaxy backdrop and the three
  Conquest snow bases' `light_001` (1-frame models); the other differing stage effects differ by
  the earlier pivot-Y fix only (delivered before it).

## 2026-10-27 — session 10: emitter rotation carrier, colour halving not compensated

### Emitter rotation (user in-game test 2026-10-26: PG nozzle flames 90° off)

- MB: the emitter matrix built from `w97..w102` (`sub_9ED34`, rotation `v·Rz·Rx·Ry`,
  `sub_D79338`) transforms the particles. EFX: an emitter's `rotationBase` only turns the
  emission frame (`efxSpawnParticleCommon3rd`); the particles keep their own orientation. The
  Euler order is the same on both sides, so the order was not the cause.
- A Null particle's rotation is inherited by its children (`efxKineticParticleNull3rd`).
- Fix (`convert.rs` `rotation_carrier`): an element with a non-zero emitter rotation becomes
  one-shot outer emitter (the element's delay and `positionOffset`) → Null (type 6,
  `rotationBase` = the rotation, life 1, loop + follow position / rotation / scale,
  `delete_settings 0x1`) → the element's emitter (rotation, delay and offset cleared) →
  particles. The Null takes the subtree's life when the subtree is finite and stops looping.
  PG: nozzle_001/002/003, blast_021, sensor_011 change. User in-game test of that pack: only
  the BD melee and the mortar remained ("其他已经没问题了"), so the nozzle flames are correct.
  Stages were not rebuilt with this change.

### Colour: the OB ×0.5 is not compensated (user in-game test 2026-10-27: mortar shell white)

- PG `EFF_PDAM_BEAM_021` element 1 (model, `w76 = 0xC018`, ×2 bit, keys 255,180,135, white
  `color_001`, white vertex colours): the converter wrote (4.0, 2.82, 2.12); the OB model PS
  halves it to (2.0, 1.41, 1.06), all channels above 1 → white in game; MBON shows yellow.
- Ground truth from VSTG: six MB unit packs (Gyan `E317611E`, Hambrabi `09139A04`, Unicorn
  `8590012D`, Wing Zero `E2506149`, God Gundam `BF72026D`, Taurus II `99915DF3`) converted with
  the compensating converter, matched by name to the vanilla OB packs in the dplcache (EFXBN item
  `unk3` = CRC-32 of `eff_<pack>_<name>`): 69 effects. Constant colours, same-type blocks paired
  in order, ratio compensated port / VSTG: models 233 channel pairs, brighter in 200 (≥ 2× in
  148; exactly 2× 38, exactly 4× 25), equal 6; billboards 75 pairs, brighter 62 (≥ 2× 46),
  equal 7. Examples: Gyan `hyakuretsu_001` model (4.0, 3.53, 2.12) vs VSTG (1.5, 0.8, 0.5);
  `nozzle_001` (2.35, 4, 4) vs (0.5, 1, 1). VSTG re-tuned by eye (values such as (5, 5, 100)), so
  there is no single formula, but VSTG never carries the halving compensation.
- §5 of `aleo-to-efxbn.md` already said "no further scale"; `converter-design.md` said the
  opposite and the code followed it. Earlier sign: PG's converted laser-hit and mine explosions
  also drew white (replaced by OB common explosions before this session).
- Fix: `OB_COLOR_HALVING_COMPENSATION` removed; colour = key / 255 × (2 for `w76 & 0x8000`).
  PG re-port: 20 of 28 effects change in the key region only, 8 unchanged; the shell is now
  (2.0, 1.41, 1.06), drawn (1.0, 0.71, 0.53). Every stage converted by `ale_port` halves its
  colours at its next rebuild (none rebuilt in this session).
- Tools (session scratchpad): `vstg_colour_pairs.py` (pairing), `ob_model_colour_census.py`
  (OB constant colours per block type: model blocks 1,930, all channels ≥ 2.0 in 179 — white
  cores are authored on purpose in OB too).

### Extreme Gundam Mk-II sword turns green (user in-game test 2026-10-30)

User report: the melee blade is green instead of the original blue-white long saber.

Effects in play (MBON pack `FF6C324C.bin`, script `2.c`):

| Source effect | OB hash | Elements | Call |
|---|---|---|---|
| `EFF_LBEX_SWORD_001` `0x8308CEDB` | `0x7532AB35` | 0-3 models `sword_001..004` (blend 2, 0, 0, 1), 4-5 aura billboards (1, 2), 6-8 `sunder_002` strips (1) | line 32241, attached by arguments |
| `EFF_LBEX_SWORD_002` `0x1A019F61` | `0xEC3BFA8F` | 0-1 model `sword_011` (blend 1), 2 `common_lightning_002` (blend 0) | lines 32816-7, bones `0xA2A821BC`, `0x0F814850` |
| `EFF_LBEX_SWORDSTRIP_002` `0x616267B9` | `0xE333CC10` | strip, blue texture | lines 31966-75 |
| `EFF_LBEX_SWORDSTRIP_001` `0xF86B3603` | `0x7A3A9DAA` | strip, magenta texture | lines 31979-88 |

`sword_011` data (measured on the converted files):

- Texture 256×256, two cells. Left cell RGB (16,89,255), plume core (198,215,255) alpha 251.
  Right cell RGB (228,255,0), plume core (231,255,33) alpha 86.
- Mesh `O_OBJ_0`: outer, cross section ±1.8, u 0.5..1 (right cell), vertex alpha 0.298.
  Mesh `O_OBJ_1`: inner, cross section ±1.0, u 0..0.5 (left cell), vertex alpha 1.0.
  Both 14 long, white vertex RGB, 88 vertices.
- Colours (`w76 & 0x8000` ×2): element 0 (0.78, 1.57, 2.0), element 1 (1.02, 1.79, 2.0); the OB
  model PS halves them.

Expected from that data: the inner mesh gives the blue-white core; the outer mesh is about 10 %
as strong at the centre (0.34 × 0.298) and its right cell × the blue colour is green. So green is
what the outer shell alone would look like. In game the blade is green with no visible blue
(`tmp/ai-game-test/shots/saber_hi.jpg`).

**Root cause: OB draws only the first mesh object of an effect model.** ALE draws every polygon of
the NUD, and `write_model` wrote one mesh object per polygon, so mesh 1 and later never appeared.

Experiments (only `sword_011.nutexb` changed, alpha blocks kept, BC3 colour endpoints flooded by
cell; `effect_variant.py` in the session scratchpad):

| Left cell | Right cell | Blade in game | Reading |
|---|---|---|---|
| red | green | pure green, no red | visible layer samples the right cell |
| white | black | gone | left cell is not drawn at all |
| original, meshes merged | | blue-white core, faint green rim | fixed |

Fix: `write_model` merges all polygons of a NUD into one mesh object (polygon order kept, name of
the first polygon, `ModelReport.meshes` now counts source polygons). A one-polygon model keeps its
bytes. Vertex count 176, 88 triangles for `sword_011`.

Vanilla has the same two-layer design (`beam_001`: outer ±2.07 white, inner ±0.61 vertex colour
0.6), and 11 of 497 vanilla effect models carry 2, 3 or 6 mesh entries, so VSTG's second layers are
not drawn either. EFX has no mesh selection field. Which code picks mesh 0 was not traced: the
evidence is the in-game table above.

Causes ruled out:

- Colour channel order at parse: colours are three separate u32 arrays.
- Texture channel order: BC1 / BC3 blocks are copied unchanged by `ntp3_to_nutexb`, and the same
  path produces correct stage and unit effect colours in game.
- UV rectangle: `uv_u/uv_v` (0..64 of 256 here) apply to pattern 0 only.
  `efxSpawnParticleCommon3rd` starts other patterns at (0, 0, 1, 1) and
  `efxKineticParticleModel3rd` forces the scale to (1, 1) for pattern 1, so model UVs reach the
  sampler unscaled. The `reverse_u` / `reverse_v` of both records are 0.

MBON blend trace: `CAleParticleStrip::vptr_write0` (`0x6AF840`) maps definition `+0x168` 2 / 1 / 0
to `0xB003 / 0xB002 / 0xB001` in particle `+0x148`; `sub_6ACC50` passes that word into the draw
record. The GCM-side consumer is still not traced, so "subtractive" for `w75 = 2` stays a label
from data. `SWORD_002` does not depend on it: its model elements are additive.

## 2026-10-31 — session 11: MBON common pack against the OB common pack; tracing rule

User rule for MBON ports (same day): an effect is chosen by tracing its data chain — bullet row →
projectile depiction row → effect id → the exact effect of the unit pack or of the MBON common pack
— never by name, kind or look. A look described in a defect report is a description only.

MBON common pack `FABAA98C.bin`: 124 effects, 442 elements, 86 textures, 46 models
(`ale_port inspect --profile mbon`). `ale_port port --profile mbon --role shared` converts it in
0.33 s.

- kjjkjjzyayufqza's mod tree of the OB common pack (`E:\XB\mod\006effect\000common_001`) holds a file of
  the same stem (`eff_common_<name>.efxbn`, same id) for 123 of the 124 effects. **These are not
  vanilla**: the vanilla pack in the dplcache (`0x1587139A`, extracted) has 508 items and none of the
  124 ids; the mod tree has 172 more items, dated 2026-10-19 13:17 — the MB shared pack imported in
  session 7. The pack built from it (`E:\XB\mbon_test\0x1587139A.fhm2d`) is not in the game's mod
  folder, so the game runs the vanilla common pack.
- So every unit depiction that names an MBON common effect by CRC-32 of `eff_common_<name>`
  (`build_bullets.py`, checked against that mod tree) names an effect the game does not have:
  Extreme Gundam Mk-II's Strike Freedom assist beam (`eff_common_beam_003`, muzzle
  `eff_common_muzzle_003`) draws nothing in game.
- The unnamed `0xE1E8A52D` (elements: model `eff_common_plane_002` with `grow_001`; two `ring_002`
  billboards; `dust_003`) is not in the mod tree either.

Decision (kjjkjjzyayufqza, same day): port the MBON common pack into the OB common pack under new ids and keep
the allocation in a permanent registry (json + md). `ale_port port --shared-prefix <p>` publishes
every common effect, texture and model as `eff_<p>_<rest of the stem>` and swaps no texture for an
OB one; unit packs ported with the same prefix reference those stems. With `mbon`: 124 effects,
86 textures, 46 models, no stem or id collides with kjjkjjzyayufqza's common pack (vanilla + MB shared).
A stem shared by an effect, a texture and a model is normal (22 such stems in the pack already,
e.g. `eff_common_bazooka_001`). Kind-based substitutes of a unit's own effects (the PG-era
`effectSubstitutes`: unit beams and lasers replaced by OB common beams) are not traces and are being
removed (Extreme Gundam Mk-II, LOG 2026-10-31).

## 2026-10-31 — session 12: model face culling comes from the NUD material

Question (Extreme Gundam Mk-II defects: pressure sphere seen from inside, boost glow too bright): what
decides whether an ALE model element culls faces? The converter only read `w76 & 0x80`, which 34 of
the corpus models set.

- NUD materials carry a cull mode (`NudMaterial::cull_mode`, +0x12): 0, 0x404 or 0x405 (GL face
  enums). MBON 80301's 31 effect NUDs: 25 two-sided, `nozzle_001..003`, `sword_004` and one polygon of
  `sword_001` back-culled (0x405). `sphere_001` (pressure) and `sword_011` (saber) are two-sided, so
  the inside of the pressure sphere is drawn in MBON as well.
- VSTG's OB ports follow the NUD: over the six paired packs (Gyan, Hambrabi, Unicorn, Wing Zero, God
  Gundam, Taurus II), 80 model elements match a NUD by vertex and polygon count; NUD cull 0 →
  `cullingType` 0 in 55 of 63 (1 in 6, 2 in 2), NUD 0x405 → 1 in 14 of 17 (0 in 3). None of them sets
  `w76 & 0x80`. Pairing is by element order, so part of the 11 mismatches can be pairing noise.
  (Before this, VSTG's `cullingType` against `w76` alone gave 73 / 37 / 3 with no rule.)

Rule (`resources::model_cull`, `convert.rs` render state): `w76 & 0x80` keeps back culling; otherwise
a model element takes its NUD's cull mode, 0 → 0, 0x405 → 1, 0x404 → 2; a NUD whose polygons
disagree becomes one merged mesh and is drawn two-sided with a note; any other value is an error.
Black box on 80301 + the MBON common pack: of 165 efxbn files exactly 10 model blocks changed, the
four nozzle effects, `sword_001` block 5 (`sword_004`) and the common `down_001`, `dummy_001` ×2,
`step_002`, `step_003`; every other block is unchanged. Not yet seen in game.

## 2026-11-04 — session 13: full audit of MB / MBON / Force stage and unit effects

User report: many stage effects missing or oddly bright, smoke / gas / water wrong, units walk on
water, Extreme Gundam Mk-II effects. Offline audit (no game run), evidence from the OB IDB, the EFX
compute shaders, the MB Cg programs and VSTG's own OB remakes of MB stages.

### Findings and fixes

| # | Finding | Evidence | Fix |
|---|---|---|---|
| 1 | Delivered stage packs predate the 10-26..10-31 converter fixes (×2 colour compensation, loop, rotation carrier, merged meshes, cull) | stage batch results 2026-10-20 / 10-26, game packs dated 10-20 | every stage rebuilt with the current tools |
| 2 | Converted effect textures were tagged sRGB | every shipped OB effect texture is UNORM: 1,766 in `006effect`, 199 in the boot common pack; stage textures are sRGB | `resources::write_texture` writes UNORM (same blocks) |
| 3 | Sphere / ring emitters spawned at the emitter centre, boxes at half size | `efxSpawnParticleCommon3rd`: radius / height / extent from `spawnFormLength`, key arrays = azimuth range, box halved by the shader; VSTG `eff_209stage209_sand_001` | `convert::spawn_shape` rewritten (`aleo-to-efxbn.md` §4); undirected ring / box spread π |
| 4 | MBON stages had no stage effects | `stage_batch` MBON source skipped `ale_port stage` | `ale_port stage --shared-prefix mbon`: MBON common effects resolve to their registered `eff_mbon_*` ids |
| 5 | Subtractive blend: OB preset 3 is a real reverse subtract | `sub_140085A50` case 3: SrcAlpha, One, op 2 (RevSubtract), alpha Zero / One | kept on the alpha emulation (user in-game test 2026-10-31 saw nothing with preset 3; compositing not traced) |

Stage materials, collision and the other stage-side findings are in `docs/mbon-gvs/stage-port.md`
§12 (2026-11-04).

### Unit packs

Extreme Gundam Mk-II (`0x52146EC6`) and Perfect Gundam (`0xD6FF96C3`) carry hand calibrations, so
they were not re-converted: `ale_port spawn-merge` copied the new spawn fields into the blocks
still holding the old layout (Mk-II 107 blocks in 24 files, e.g. the sword's dark smoke rings
now run along the 200-long blade, mock-up V4; deathball blocks 14 kept their calibrated radius;
PG 22 blocks), and the converted textures were retagged UNORM (Mk-II 24, PG 10). Tool:
`local-note/mbon-unit-port/tools/unit_effect_fix.py`.

## 2026-11-13 — session 14: stage `eff` scale (Satellite Io sky-wide fire)

Report: on MB / MBON Satellite Io (`mb_jupiter_i_io`, `mbon_satellite_io`) an explosion covers the
whole sky. Analysis offline, IDA on MB `GAME_final.elf` and OB `vsac27_Release.exe`, no game run.

- Io places 6 × `EFF_STAGE15_FIRE_001` with scale 200 (dly 0..210, int 0). The fire billboards are
  275 × 175 units in the ALEO data (size curve up to × 4), header scale 1.
- OB: `sub_1405CB930` keeps `VDK_SCALE_*` at record `+48`; `sub_1405C9FD0` builds the
  `CStageObjectDriverStationaryEffect` matrix as diag(scale) × rotation + position, so the
  instance scale reaches the effect. EFX `0x200000` (`efxKineticParticleBillboard3rd`: when
  `0x80000` is clear the particle rows are normalized and multiplied back by the captured parent
  row lengths only with `0x200000`) then multiplied size and speed by 200: 55,000-unit fire.
- MB: the instance matrix is built the same way (`sub_6C7E10`), but every spawner normalizes the
  emitter rows before taking the rotation and sizes particles by `emitter +0xD4` = definition
  header `+0x1C` (`aleo-runtime.md` §5a). The scale only moves spawn positions.
- Fix: `convert.rs` writes `0x100000` without `0x200000` for world-space particles. Rotation
  carriers and the repeat-variant null keep the scale, so spawn positions still carry it.
  Emitter-space particles (`w16 & 1`, follow live) are unchanged; MB's draw of those was not
  traced.
- Rebuilt and delivered the 8 stages with scale ≠ 1 (MB / MBON Io, Africa Tower, A Baoa Qu,
  Absolute Defense Line). Only their `0/1` EFXBN changed, and only by that bit.
- Open: `EFF_COMMON_ASSIST_001` (Africa Tower, scale 50; billboards 25 and 10) lives in the OB
  common pack `0x1587139A` (MB shared / MBON common ports), still converted with `0x200000`.
  Re-porting the common pack changes every unit that calls a common effect with a scale ≠ 1.
- Force stage effects are OB effects picked by `force-effect-map.json` and placed with Force
  scales 0.15..5; not checked against the Force engine in this session.

## 2026-11-15 — session 15: the open items of session 14, placement transforms

Offline, IDA on MB `GAME_final.elf`, MBON `CUSA15006_mapped.elf`, OB `vsac27_Release.exe` and Force
`force_origin.elf`; no game run.

- **MBON effect scale = MB.** MBON's emitter keeps the scaled parent matrix; the world-space
  spawners normalize the rows for the particle rotation and size particles from the header scale;
  emitter-space draws use the live, unnormalized emitter matrix (`aleo-runtime.md` §5a).
- **MB emitter-space particles grow with the instance scale** (`0x7B35C` → class hooks `0x696B8`,
  `0x73480` / `0x72B94`, `0x67C10`; corners `0x67234`). The converter's `0x80000` for them and
  `0x100000` without `0x200000` for world-space particles both match MB and MBON.
- **Common pack `0x1587139A` re-ported** with that rule: MB shared (`ale_port port --role shared`)
  swapped into `E:\XB\mod\006effect\000common_001` (80 EFXBN, backup
  `local-note/stage-effects-test/backup-20261115-mbshared`), then `mbon_common_effects.py`
  (registry unchanged). Old against new pack: 1,829 files each, 157 EFXBN differ, and only in
  `actionFlags 0x200000` (1,050 blocks); `ale_port check` ok. Delivered to the game mod folder and
  `E:\XB\mbon_test` (MD5 `b52dd5fef00aebeec9575b597b86a511`; backup
  `local-note/stage-effects-test/backup-20261115-deploy`). This fixes Africa Tower
  `EFF_COMMON_ASSIST_001` / `EFF_MBON_COMMON_ASSIST_001` (scale 50) and every MBON common effect a
  unit plays with a scale ≠ 1 (now MBON-sized). The unit packs (Perfect Gundam, Extreme Gundam
  Mk-II) carry hand calibrations and keep their old flags.
- **Force stage effects need no change.** Force bakes the placement scale into the instance world
  matrix (`stage_effect_spawn_row` 0x811D8146, SetMatrix `0x8133616E`); every node of the six
  placed effects inherits translation / rotation / scale live (mode words 0, 1, 1), and the default
  draw callbacks multiply particle size by that scale (e.g. `0x81423B20`, `0x8143ECD0`,
  `0x8143056C`). Every drawn block of the OB stand-ins has `0x80000`, so OB scales them the same
  way; copying the Force scale is right. IBMB global params 8–10 (「スケールX/Y/Z」) only shrink an
  axis during the fade-out (`0x813363C6`). Force composes rotation like OB but applies the
  per-axis scale after it (v' = T + S·Rz·Ry·Rx·v); only `dublin_smoke_001_01` (scale 1 / 1.2 / 1
  with a rotation) can differ slightly.
- **Placement rotation**: OB (`0x14013DD10`, order 0), MB (`0xFC6210..0xFC6310`), MBON and Force all
  compose Rz·Ry·Rx (X first); the converters copy the angles unchanged, correctly. The Scene Editor
  previewed placements in three.js order XYZ; fixed to ZYX (`docs/mbon-gvs/stage-port.md` §5.6).
- **`obj` scale**: MB ignores it (`0x6C7E10` obj branch builds rotation + position only) and OB
  ignores `VDK_SCALE_*` on OBJECT rows; dropping it stays.
- **Object programs (`pid`)**: `pps` effects are posted by the object programs on break events
  (pid 2 / 3 after every hit part is destroyed, pid 6 on a part-break flag, pid 100 debris;
  `Stage_PostObjectEffect` 0x986080, offset ppm × 0.01 in world axes), never at load or on a
  timer, so they are not EFFECT rows. OB `VDK_PROGRAMID` on EFFECT rows must be 0 (`0x1405C9FD0`);
  on objects, 1 plays a model animation and ≥ 0x10000000 is a procedural sway / scroll
  (`0x1405F00B0`); no program id breaks objects or starts effects.
