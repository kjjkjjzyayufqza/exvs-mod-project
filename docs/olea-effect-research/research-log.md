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

### Direction from the owner

The goal is a port with minimal changes, not a faithful PS3 recreation: convert MB effects to
EFXBN, mix with OB effects where needed, use OB common resources wherever MB effects use MB
common ones, and bring unmatched cases to the owner. `plan.md` was rewritten around it.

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

`plan.md`: owner review A6, converter (Phase B), triggers (C6).

## 2026-10-19 — session 6: converter on the whole corpus

The owner answered A6 (recoloured and similar → OB textures; everything without an OB match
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

The owner asked for a first in-game test on an MB map whose port had left the effects out.

### Where OB keeps stage effects

- Not a separate effect pack: the stage pack's own folder `0/1` (the owner pointed at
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
  folder, `prepare_stage_repack_workspace` + `mbon_stage_port workspace` (Scene Editor repack
  now shares it). `.efxbn` joined the stage packable extensions.
- Delivered MB African Desert (`0x260A3F80`, 25 placements) and `0x1587139A` with the shared
  pack, packed with `compression.js`, re-read byte-identical (`converter-design.md` §9).
- Found: a forced rebuild of an extracted vanilla stage drops its effect hashes (index-named
  files); recorded, not changed.

## 2026-10-19 — session 8: boot crash of the first delivery, fixed

The owner reported a crash at boot. The 13:59 run (no mod packs) booted; both runs with the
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
- Other structures the owner keeps are not in packer order either (every MB stage structure
  written before the fix, three edited unit effect folders); they pack correctly with the Rust
  packer, and `ale_port check` names the first misplaced row before a `compression.js` run.

### Owner's second in-game test (2026-10-19)

The rebuilt packs boot and the stage plays its effects. The owner: they look about 10% like the
originals and seem random. Nothing in the converter has ever been compared with an MB render,
so this is the first measurement of the visual conversion. State, verified / unverified items,
the converter notes of the placed effects and ranked hypotheses: `in-game-tests.md`; next work:
`plan.md` B8.
