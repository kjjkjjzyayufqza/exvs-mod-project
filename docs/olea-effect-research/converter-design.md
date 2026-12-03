# ALE → EFXBN converter: design (plan B1)

Scope: convert MB (PS3, `ALEO`) and MBON (PS4, `OELA`) effect packs into OB effect-pack
content, following kjjkjjzyayufqza's porting direction (`plan.md`): minimal change, OB common first,
unmatched MB common resources in one shared pack.

## 1. Inputs and outputs

| Item | Form |
|---|---|
| Source | one FHM effect pack (big-endian `FHM `, MB or MBON), holding an `EIDX` node, its `ALEO` / `OELA` definitions, `NTP3` textures and `NDP3` / `NDWD` models. MB packs are dumped from the PCB data by the local research tools; MBON packs come from the MBON workspace extract. |
| Profile | `mb` (big-endian, 32-bit offsets) or `mbon` (little-endian, 64-bit offsets); given on the command line, checked against the file tag. |
| Role | `unit` (a unit or stage pack: common names resolve through the common map) or `shared` (the MB common pack itself: everything is converted, nothing is mapped). |
| Output | a staging folder: `efxbn/`, `texture/`, `model/<stem>/` laid out like an extracted OB effect pack, plus `ale_port_manifest.json` (every file, its stem, CRC-32 and kind, every dropped or approximated field per element). |
| Import | optional: the staged files are appended to an extracted OB effect pack (structure JSON) through the existing `effect_folder` import functions, which keep the registration order textures → models → EFXBN. |

The converter never packs `.fhm2d`; packing and the in-game test stay with kjjkjjzyayufqza.

## 2. Where converted resources go

| Resource | Target |
|---|---|
| Unit / stage textures and models (own pack) | the converted unit / stage effect pack |
| MB common texture with an OB match (`common-resources.md` §3.1–§3.3) | no file: the converted texture parameter points at the OB common texture (hash, size, corner transform) |
| MB common texture without an OB match, every MB common model, the MB common effects | the shared pack: a folder appended to the OB boot common effect package `0x1587139A` (`006effect/chara/000common/…`) |

Why `0x1587139A`: `SeqBootLoadPerm_RequestGameAsset` loads it at boot, and its resource request
carries the global flag, so `sub_14016BB80` registers every entry in group 128; the texture
lookup `sub_14016BE10` accepts a hash in the requesting effect's own group **or** group 128.
Anything placed in that package resolves from every unit and stage effect without an exe
change. The common map ships with the converter as data (`mb_common_map.json`); kjjkjjzyayufqza's
answers in `common-resources.md` §6 are encoded there.

Names: a converted file keeps its MB stem in lower case (`eff_zong_beam_001`,
`eff_common_grow_001`); its hash is CRC-32 of the stem, as for OB files. A converted effect
is named after its MB effect name (`EFF_ZONG_BEAM_001` → `eff_zong_beam_001.efxbn`).

## 3. Reader (`ale_port::aleo`)

- Parses the `EIDX` lists and walks the FHM children they index.
- Parses each definition with the profile's offsets (`aleo-format.md` §3–§8a): header, the
  126 element words with names, every sub-block (key arrays, force curves, child records,
  LOD records, shape blocks, texture records with their key arrays, name tables).
- Claims every byte it reads; the definition is rejected when a block overlaps another, a
  pointer leaves the file, or a non-zero byte (MB) / a byte outside the padding rules (MBON)
  is left unclaimed. This is the `aleo_layout.py` check, run on every input file.

## 4. Element tree (`ale_port::convert`)

| ALE | EFX blocks |
|---|---|
| top-level element (`w110 = 0`) | level-0 type-9 emitter + level-1 particle of the mapped class (corpus: 211 OB files have two type-9 roots, 76 have four) |
| particle class | kind 0 / 2 / 3 / 4 → billboard (1); 5 → model (3); 6 / 8 → strip (5); 7 → null (6); kind 1 (Line) is absent from the MB corpus and rejected |
| emitter child records `w69 → w70` | extra level-0 emitters for the child element, delayed by the record delay (mode 2), by the owner's duration (mode 0), or started once at the record delay (mode 1, which repeats every `interval` frames in ALE; noted) |
| Null child records `w124 → w125` | children of the null particle: a type-9 emitter per record, at level + 1, with its particle at level + 2 |
| elements with `w110 ≠ 0` not reached by a record | dropped, reported |

## 5. Fields (`ale_port::convert`)

Every block starts from the OB authoring defaults of its type (the values the shipped files
carry on untouched fields, measured over the OB corpus, §7), then takes the mapped values of
`aleo-to-efxbn.md` §5 and `report.md` §6. Curves go through `ale_port::curve`:

- frames → percent of the particle life (`w2`) or of the emitter life (`w12`);
- velocity ÷ the converted scale curve at the same sample;
- force curves copied (both sides add them to the per-frame displacement), × effect scale,
  ÷ the converted scale Y (gravity) or Z (direction) curve;
- every curve resampled to at most 16 keys over 0..100 (EFX resamples to 16 texels);
- constants written as size-1 key arrays, as the shipped files do for all 18 arrays.

Colour: ALE 0..255 ÷ 255, × 2 for `w76 & 0x8000`. The OB pixel shaders' halving of effect
colour (`DRAW_SCHEME_FULL_BRIGHTNESS` clear) is not compensated: VSTG's own OB versions of MB
effects do not compensate it (research log session 10), and the earlier × 2 drew the PG mortar
shell white (user in-game test 2026-10-27).

## 6. Resources (`ale_port::resources`)

- Textures: `NTP3` → nutexb through `mbon::stage_port::texture::ntp3_to_nutexb` (DXT blocks
  copied; DXT3 re-encoded as BC3 as the stage port does).
- Models: `NUD` → effect model folder `model/<stem>/`: `<stem>.numdlb` (Modl 1.7, material
  label `effect_lambert`, mesh paths under `nusubf/`), `<stem>__maya__.numshb` (Position,
  Normal, Binormal, Tangent, `TextureCoordinate0`, `HalfFloat2_0` = vertex colour), empty
  `<stem>__maya__.nusktb`, empty `<stem>.jnttbl` — the files of the shipped effect models, laid
  out flat for `effect_folder::import_effect_model_folder` (the pack tells them apart by type
  code). Meshes come from `mbon::stage_port::model::nud_meshes`. NUD byte colours are read as
  byte / 255 (the reader's / 127 rescaled; the ALE vertex program does not double): 3,566 of
  the 3,574 MB effect models reach 255, so the art uses the full byte range.
  Every NUD polygon of a model is merged into **one mesh object** (`resources::write_model`):
  ALE draws every polygon, OB draws only the first mesh object of an effect model (no EFX field
  selects a mesh). In-game evidence (user in-game test 2026-10-30, `research-log.md` "Extreme
  Gundam Mk-II sword turns green"): `sword_011` kept only its yellow-green outer shell (mesh 0)
  until both polygons were merged; 11 of 497 vanilla effect models have 2, 3 or 6 mesh entries
  whose later meshes are never drawn. The OB code that picks mesh 0 is not traced.
- Common names: through `mb_common_map.json` (OB hash + size + corner transform, or
  shared-pack stem).

## 7. Gates

1. Reader: the byte-claim check on every input definition.
2. Writer: every written EFXBN is parsed back with `effect_folder::parse_efxbn_file` and
   rebuilt with `build_efxbn_bytes`; the bytes must match.
3. Content: per element, the manifest lists every dropped or approximated field as a note;
   key arrays hold 2..16 keys from 0 to 100 in increasing order, or one constant.
4. Resolution: every texture / model hash of every written EFXBN resolves in the staged
   files, the OB common pack or the shared pack.
5. In game: kjjkjjzyayufqza's test.

## 8. Implementation state (2026-10-19, session 6)

Code: `src-tauri/src/ale_port/` — `aleo` (reader, both profiles), `curve` (ALE evaluator,
percent grids, ≤ 16 keys), `efx` (blocks with the OB defaults, tree links, texture parameters,
writer + round-trip gate), `resources` (pack reader with the registrar rule, common map,
resolver, NTP3 → nutexb, NUD → effect model folder), `convert` (tree and fields), `cli`.
Binary `ale_port`; tests `src-tauri/tests/ale_port_test.rs` (8). The common map is
`ale_port/mb_common_map.json` (26 swaps, compiled in).

```
ale_port inspect <pack.fhm>... --profile mb|mbon
ale_port port <pack.fhm> --profile mb --role unit --common <FABAA98C.fhm>
              --effect-names <names.json> --output <staging>
ale_port port <FABAA98C.fhm> --profile mb --role shared --effect-names <names.json>
              --output <staging>
ale_port import <staging> --effect-root <extracted pack folder> --structure <structure.json>
```

`--effect-names` maps `CRC-32(upper-case name)` to the name (each key is checked); an
unnamed effect is written as `eff_mb_<crc>.efxbn`. Staging: `efxbn/`, `texture/`,
`model/<stem>/`, `ale_port_manifest.json` (effects with their notes, every texture / model with
its origin `own` / `obCommon` / `shared`, pack notes, unreferenced files). `import` refuses a
hash already present in the structure JSON.

### Stale `EIDX` records

The pack reader applies the registrar's rule (`aleo-format.md` §2): a record whose index is
out of range or names an entry of another load type is skipped, as the game skips it, and
listed in the pack notes. A texture or model name that only such a record provides is
**unregistered**: the resolver returns "no resource" for it instead of an error, and the
converter does what the game draws —

- colour texture: the slot stays unbound (`-1`); MB binds its default texture for a missed
  lookup exactly as for an element without records, and OB binds its pool default for `-1`
  (`sub_140174B30`);
- model: the element is written as a null particle (type 6); MB keeps a null model and its
  draw `sub_68954` returns at once;
- distortion texture: an error (OB has no default UV offset map; does not occur).

Any other name that neither the pack nor the common pack provides is an error. In the MB
corpus this concerns only the two RX-78 packs `3DDB4FE2` / `F1714F7C` (1 model element, 1 strip
texture each).

### Gate results (MB corpus)

| Run | Result |
|---|---|
| Unit / stage packs (`--role unit`, 336 packs, latest version each) | 336 / 336 converted: 5,175 effects, 36,080 blocks; references: 6,021 own, 1,677 OB common, 2,418 shared |
| Common pack (`--role shared`) | 133 effects, 926 blocks, 61 textures, 50 models, nothing unreferenced |
| Import of the shared staging into a copy of `0x1587139A` (`tmp/`) | 244 entries added (textures, models, EFXBN), no hash collision |
| Resolution (colour-map hashes and model handles read back from all 5,308 EFXBN) | 0 unresolved against the staged files + `0x1587139A` with the shared pack |
| Vertex colours | 3,566 of 3,574 distinct MB effect models reach byte 255 → byte / 255 is the authored range |

Most frequent notes (element count): near fade approximated by the EFX plane-distance fade
11,622; billboard depth offset `w1` 2,327; speed ÷ a scale below 0.01 clamped 1,789; specular
exponent dropped 1,124; unequal model axis multipliers with a random size 957; model extra
transform step 870; ring height 490 / directed ring 342; emitter UV offset curve 342; strip
tubes as flat ribbons 256; screen refraction 179.

Not done: an MBON corpus run, and the in-game test (kjjkjjzyayufqza).

## 9. Stage effects (session 7)

MB stage effects are ported into the OB stage editing folders the stage port produced
(`E:\XB\mod\001stage\group\MB\<slug>`). Runtime facts: `aleo-runtime.md` §5a (MB placement and
scheduler), `aleo-to-efxbn.md` §8a (OB stage effect folder, EFFECT rows, timing).

```
ale_port stage <stage.fhm> --profile mb --common <FABAA98C.fhm> --effect-names <names.json>
               --staging <new folder> --stage-dir <OB stage editing folder> [--replace]
mbon_tool stage-port workspace <stage editing folder> --output <new folder>
node compression.js <workspace>\0x<HASH>_structure.json -com-path <workspace>
```

- `stage` (`ale_port::stage`): reads the stage FHM's placement text and effect pack, runs
  `port` (unit role) into the staging folder with the placed effect names, converts one
  repeating variant per `(effect, int > 0)` (`convert::convert_repeating`), copies the staged
  textures, models and EFXBN into `<stage>/0/1`, and appends one EFFECT row per `eff` line to
  `<stage>/0/0/info/placement.csv` (CRLF). It refuses a non-empty `0/1` or existing EFFECT
  rows unless `--replace`. A placed common effect needs its dictionary name (the shared pack
  stem).
- Stage packer (`fhm2d_stage_effect_folder`, `build_exvs_pack_root_with_effects`): a `0/1`
  holding `.efxbn` files packs in the vanilla effect layout with CRC-32 stem hashes; an
  extracted vanilla `0/1` (`<index>.bin` names) keeps the old generic layout.
- `workspace` (`fhm2d_stage::prepare_stage_repack_workspace`, also used by the Scene Editor
  repack): copy, texture redistribution, validation and forced structure rebuild into a
  folder, for the reference packer `compression.js`.

Repeat variant check (`eff_stage05_exp_004_r780`): block 0 type 9 (loop, life = interval =
780) → block 1 null (life 116 = delay 2 + emitter 1 + particle 90 × 1.25, rounded up) → the
three converted burst emitters at level 2 and their billboards at level 3.

### Test delivery: MB African Desert (305, pack `0x260A3F80`)

| Item | Result |
|---|---|
| Placements | 25 `eff` lines → 25 EFFECT rows: 3 × `EFF_STAGE05_EXP_001` (offset 0), 22 × `EFF_STAGE05_EXP_004_R780` / `_R480` (offsets = `dly`) |
| Effect folder | 6 EFXBN (EXP_001..004 + 2 variants), 4 nutexb, 1 model; `eff_common_exp_001` and `eff_common_hahen_001` come from the shared pack, 3 maps from OB common |
| Stage pack | rebuilt structure = the earlier delivery's 236 files + 14, content tree unchanged; `compression.js` output re-read: 250 / 250 files byte-identical, tree identical, 11 hashed entries |
| Boot common package `0x1587139A` | vanilla (identical to `com/file/006effect/000common_001`, 1,041 files) + the shared pack (244 entries) = 1,435 files, re-read byte-identical |
| References | every colour map and model of the 6 stage EFXBN resolves in `0/1` or the new `0x1587139A` |

Delivered: `E:\XB\mod\001stage\0x260A3F80.fhm2d`, `E:\XB\mod\006effect\0x1587139A.fhm2d` (plus
the editing folders: the stage's `0/1`, placement rows and normalized structure; the shared
pack imported into `006effect\000common_001`), copied to the game folder
`E:\OBHK0.3_v27\data\x64\mod`. Backups: `local-note/stage-effects-test/backup-20261019/`.

Known gap found on the way: the generic path drops the hashes of an extracted vanilla `0/1`
(index names, hashes only in the original structure JSON), so a forced rebuild of a vanilla
stage with effects (`201stage201`, `203stage203`, `210stage210`, …) packs effects the game cannot
find. Not changed in this session.

### Boot crash of the first delivery and the fix (session 8)

The first delivery crashed the game right after it loaded `0x1587139A`, at a different place
each time (decode threads, the heap allocator). Cause: `compression.js` numbers each
`SubFileData` row's type by the distinct `fileType`s seen so far in row order, while it writes
the type table sorted (`.nutexb` first, the other named types by id, type 0 last). The importer
appended its 394 rows after the vanilla EFXBN rows, so every new texture, model file and EFXBN
was placed in the type-0 buffer, up to byte 10,957,584 of a 5,637,280-byte buffer. The loader
(`DplLoader_ThreadLoad`, `sub_14011E5F0`) allocates one buffer per type from the type table and
inflates each file to `type buffer + offset` without a bounds check: the heap was overwritten.
The stage pack had the same fault (14 appended rows). A second fault from the same import: the
effect editor's model import sorted a model folder's files by name (joint table, model, mesh,
skeleton), while `ModelDataSet::SetupNewFormat` (`sub_1402EE420`) loads items in order and throws
on a model before its mesh.

Fix (`format::fhm2d_pack_order`): every structure the effect editor (`ale_port import`) and the
stage rebuild write keeps its rows in the packer's order and numbered by position, tree items
following them; model folders list skeleton, mesh, model, joint table; the model-folder check
rejects a skeleton / mesh / model out of load order (none of 4,447 vanilla and mod model folders
is). `ale_port check <structure.json | pack.fhm2d>` gates a structure before packing and a pack
before delivery (type table against file table, every file inside its type's buffer); the
stage workspace and the importer run the structure gate themselves.

Rebuilt delivery, all checks on the packed files:

| Check | Boot `0x1587139A` | Stage `0x260A3F80` |
|---|---|---|
| Type layout | 5 types, every file inside its buffer | 6 types, every file inside its buffer |
| Tree / content | 174 folders, 1,435 items; 1,435 / 1,435 files byte-identical | 116 folders; 250 / 250 files byte-identical |
| Vanilla part | 1,041 vanilla items present, same hashes, same relative order | content tree unchanged |
| References | every colour map, model and delete effect of 493 EFXBN registered (vanilla calibration: 359 / 359) | 25 EFFECT rows name registered effects; without the new boot pack 2 stage effects lose a model / texture |
| Hash collisions | none among the boot-loaded packs, none against the 421 other OB effect packs | none |
| Models | 50 + 1 effect models: mesh layout of vanilla effect meshes (v1.8, Position0 / Normal0 / Binormal0 / Tangent0 / TextureCoordinate0 / HalfFloat2_0), skeleton byte-identical to vanilla, every numdlb mesh name present in its numshb | |

EFX table budget (`sub_140145DF0` allocates per registered EFXBN; tables of 16,384 entries,
element slots end in `_wassert`, float-key and parent slots are not bounds-checked): the new
boot pack holds 4,814 elements, 1,369 distinct multi-key curves and 3,098 texture parameters.
The boot-loaded packs plus the four heaviest OB effect packs plus a stage margin stay at
10,420 / 3,407 / 7,304, and 839 of the 2,048 registered-effect ids.

Placement and timing: the stage port copied MB `obj` positions and rotations unchanged, so the
EFFECT rows keep the `eff` numbers unchanged (25 / 25 rows match their line, rotations 0, scales
1; vanilla `201` / `210` rows use the same units). The repeat variants' root emitter starts its
generator counter at 0 (`efxSpawnEmitterCommon3rd`: `generatorCounter <- 0`), so the first cycle
fires at `TIME_OFFSET`; the counter reloads with the interval and a loop restart
(`actionFlags & 1`) does not reset it, so each period fires once. The placed effects use no
distance LOD (`emitterLODType` 0).

Delivered 2026-10-19: `0x1587139A.fhm2d` MD5 `553233e04891a634aa4650c48649e9a0`,
`0x260A3F80.fhm2d` MD5 `d9dd22aba7050fdd5a7b9358a2d6add4`, in `E:\XB\mod` and the game folder;
the broken packs and structures are kept in `local-note/stage-effects-test/backup-20261019/before-fix/`.
