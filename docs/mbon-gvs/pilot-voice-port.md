# Porting GVS pilot voices to Over Boost

Research report and implementation plan for moving every PS4 **GVS** (Gundam
Versus, CUSA08379) pilot voice into **Over Boost** (OB v27,
`E:\OBHK0.3_v27`). GVS is an earlier title than OB and inside the scope of
`ACCEPTABLE_USE.md`. GVS findings are kjjkjjzyayufqza's own results for EXVS
Mod Project, built on this repository's VS2 / Over Boost research.

Status (2026-10-17): implemented, deployed and tested in game (no problem
reported). The adapter is `src-tauri/src/gvs/voice_port/`
(CLI `gvs_tool voice-port`, GVS workspace tab **Sound → Voice port**); the audio
step is `exvs2_audio_editor --convert-bnsf-dir`. How it was built, what was
run and what it produced: [pilot-voice-port-process.md](pilot-voice-port-process.md).
Every number below was measured on the GVS dump `E:\shadps4\PKG\GundamV`, the
GVS workspace `tmp/gvs-ws/ws` and the OB mod workspace `E:\XB\mod`.

## Decisions

| Topic | Decision |
|---|---|
| Scope | Every GVS pilot voice that has data in the dump: 159 voice slots. |
| Names | Everything new carries the `gvs` prefix: slot stem, vot, bank, the `091waveform/voice/pilot` folder and file. See [Naming](#naming). |
| Identification | Rust code in TAURI_PROJECT reads the GVS tables and names every slot (pilot, voice actor, units). Nothing is hand-typed. |
| Audio | ATRAC9 is converted to BNSF / IS14 (the OB pilot-voice format) in batch by `E:\research\EXVS2-Audio-Editor`. |
| Tables | TAURI writes the vot / bank packs, the voice resource rows, `raw_path_id`, the voice category groups and `012list/character_list` (`.bin` and `.json`). |
| Cue names | Kept as GVS ships them (`vo_01_p01_*`), so every vot and `KPKP` cue id stays valid. See [Cue names](#cue-names). |

## Numbers

| What | Count |
|---|---|
| GVS voice resource records | 183 |
| Slots (distinct vot + memory bank + stream bank + stream) | 170 |
| Slots with data in this dump | 159 (11 are DLC data the dump lacks, table C) |
| Audio tracks in the 159 streams | 69,199 |
| ATRAC9 streams | 2,041 MB |
| BNSF output, estimated | about 1,526 MB (ratio 0.748, measured on `VO_80_P42`) |
| Situation rows checked (per record, 172 records) | 26,168 |
| Cue references checked | 63,527 over the 172 records with data; 1 unresolved (GVS's own, `GVS_23_P01_0`) |
| `character_list` GVS port rows | 245; 135 get a voice (table D), 108 are zako / support units without a pilot voice, 2 lack DLC data (table E) |

## Research findings

### GVS voice chain

```text
GVS character_list.0x3B22BD60 (default pilot id, 10101)
  -> 090sound (archive 8C428AF2) member 4: voice resource table, record per (pilot, units)
       +0x30 vot pack          -> archives/XX/HASH.bin: 0000.bin (.vot) + 0001.kpkp
       +0x34 memory bank pack  -> bank "VO_SS_Pnn" + an in-memory .nus3audio
       +0x38 stream bank pack  -> bank "ST_VO_SS_Pnn"
       +0x3C streamPathId = CRC32("STREAMPATH_ST_VO_SS_Pnn")
  -> 800etcetera/raw_path_id (archive 264D1CA7): row id == streamPathId
       text +0x00 = "<sha1>.nus3audio", a file in the dump root (ATRAC9 tracks)
```

### Voice resource table (`090sound` member 4)

Member 4 of `090sound` (`8C428AF2`) is the GVS voice resource table. Header:
`u32 version = 2`, 12 zero bytes, `u32 count` at `0x10`, then `count` records
of 84 bytes (`0x14 + 183 * 84 == 15392`, the member size).

| Offset | Meaning | Evidence |
|---|---|---|
| `0x00` | pilot id, the `012list/pilot_list` row id (10101) | 183/183 rows exist in `pilot_list` |
| `0x04` | voice resource key | 134/134 dialog kind-5 condition keys match it; not `CRC32("VO_SS_Pnn")` |
| `0x08`..`0x2C` | 10 unit ids, 0 = unused (at most 4 used) | unit ids of `characteridtable` |
| `0x30` | vot pack | 172 archives exist |
| `0x34` | memory bank pack | 172 archives exist |
| `0x38` | stream bank pack | 172 archives exist |
| `0x3C` | `streamPathId` | 172/183 are `raw_path_id` row ids; 183/183 are `CRC32("STREAMPATH_ST_VO_SS_Pnn")` |
| `0x40` | cut-in image pack (`.lmb` + `.nutexb`) | 164 archives exist; not needed for voices |
| `0x44` | `0x54D8E029` in all 183 | not traced |
| `0x48` | 7 values (`0x466D4FC7` in 161 rows) | not traced |
| `0x4C` | 0 except one row (`0x867C24EC`) | not traced |
| `0x50` | 30 (20 in 4 rows) | not traced |

Records sharing all four voice words form one slot (170 slots). Each of the
159 slots with data has its own vot, banks and stream; no stream is shared.

The GVS schema entry `voice_slots` (`src-tauri/crates/gvs/src/schema.rs`, title
"Pilot voice table") points at member 2. Member 2 is a 574-row field table
keyed by unit (`0xBF396750`); by position and table family it matches OB's
`charaseparamtable.vgsht2`, not a voice table. The schema entry is renamed and
member 4 gets its own codec (task G2).

`090sound` member order: 0 field table (96 rows), 1 record table (4 rows),
2 field table (574 rows), 3 record table (65 rows), 4 voice resource table,
5 / 6 / 7 voice category tables (character 30000 / condition 32000 /
pilot 31000), 8 field table (33 rows).

### Banks and streams

* The memory bank pack holds bank `VO_SS_Pnn` and an in-memory `.nus3audio`
  (`AUDIINDX`; the unpacker names it `0001.nus3bank`). The stream bank pack
  holds bank `ST_VO_SS_Pnn`.
* **The stream `.nus3audio` holds every cue of its slot.** Every memory-bank
  cue name is also a stream track name (compared upper-case, as the engine's
  CRC does). OB streams every pilot voice (its vrtbl `dummyPackage` is the
  constant `0x147BC38E`), so only the stream is ported; the memory bank is not
  needed.
* Stream tracks are RIFF `WAVE_FORMAT_EXTENSIBLE` with the ATRAC9 sub-format;
  `wav_length` in `pilot_voice_bank.rs` already reads their length from the
  `fact` chunk.
* `GVS_48_P42_0` names its tracks upper-case (`VO_48_P42_ATK_10`). Six slots
  use a track prefix other than their voice key: `GVS_02_P50_0` (`vo_80_p05`),
  `GVS_10_P41_0` (`vo_10_p04`), `GVS_14_P50_0` (`vo_80_p42`), `GVS_46_P03_0`
  (`vo_46_p01`), `GVS_01_P51_0` (`vo_80_p14`), `GVS_80_P49_0` (`vo_03_p41`).
* Two `.nus3audio` files in the dump root have no `raw_path_id` row:
  `3f051602846eb7a0bcb7d4649f643875bf11ee0a`, `9277c61f8ec827823aa1b754e75639ced8e261d3`.
  No voice record reaches them; they are not ported.

### vot files

* All 159 GVS vot files use the OB canonical layout of
  `docs/exvs2-audio-voice-bgm-indexing.md` (situation rows `0x38`, dialogue
  rows `0x28`, lists packed in row order, file ends after the last table).
  137 have `version = 1`, 22 have `version = 0`; no other difference was found.
  None has a deferred-cue table (header `+0x10 == 0`); OB files always have one.
* Situation ids are the OB ids: 181 of the 183 GVS ids are in the built-in OB
  template (`pilot_voice_vot_template.json`). 26 of the 54 dialogue situation
  ids are among the template's ids (the template holds unconditional rows
  only, so this is not a full check; task T6).
* Counted per record: situation rows use condition kinds 0 (22,866) and 4
  (3,302, 22 distinct unit ids). Dialogue conditions use kinds 0, 1 (21 keys),
  2 (185), 3 (7, 68 conditions), 4 (146 unit ids) and 5 (134 keys).
* The kinds keep the OB meaning: kind 1 keys are all in the GVS character
  category table, kind 2 keys in the pilot table, kind 3 keys in the condition
  table, kind 4 keys are unit ids, kind 5 keys are voice resource keys
  (`+0x04` above).
* All 215 GVS pilot-category keys and all 12 condition keys exist in OB's
  tables; 27 of the 30 character keys exist. OB groups hold several values
  (OB pilot table: 156 of 366 groups have two or more), so new members can be
  added to an existing group.
* Cue ids are `CRC32(upper-case cue name)` as in OB. 63,526 of the 63,527 cue
  references resolve to a track of the slot's own stream. The one exception,
  `0x9CEF2C6C` in `GVS_23_P01_0`, is in neither GVS bank.

### KPKP

The vot pack's second file is a `KPKP` lip-sync table in the OB layout
(`KPKP`, row count, `0x10`, 0). It is keyed by the same cue ids, so the GVS
table is copied as is and the ported lines move the mouth (OB's generated
voices write an empty table).

### Names: GVS text (`010localizedtext`)

GVS text files are `NTXL` tables, stored encoded. GVS eboot (IDA,
`E:\shadps4\PKG\GundamV\eboot.elf.i64`):

* `sub_577720` loads a text file. When the first u32 is `0xF6ADFEA3`: byte 0
  becomes `'N'`, byte 1 `+= 0x56`, byte 2 `-= 0x55`, byte 3 `+= 0x56` (result
  `NTXL`, error otherwise); bytes 4..15 are inverted; then with
  `state = u32 at 0x08` (the file size) every byte `i` in `0x10..size`
  decodes as `mixed = state * 22695477 + 1` (u32), `plain = cipher - (mixed >> 16)`
  (u8), `state = (cipher + mixed) & 0xFFFF` (the cipher byte feeds the state).
  A file whose first u32 is already `NTXL` is used as is.
* Header after decoding: `+0x04` low u16 = version 2, byte 2 = language;
  `+0x10` offset table, `+0x14` index, `+0x1C` string pool (each `& ~3`).
* `sub_577520` looks a key up: index = `u32 count` then 8-byte entries
  `{u16 crc16(key), u16 key length, u32 ref}` sorted by crc; `ref >> 2` picks
  an offset-table pair `{value offset, key offset}` into the pool; the value is
  UTF-16LE after a 4-byte prefix. The CRC-16 table is at `0x40F1F20`
  (init `0xFFFF`, result inverted). `sub_5782A0` is the getter the UI calls.
* Members of `system` and `out`: 0 = language 1 (Japanese), 1 = 2 (English),
  2..5 = 4..7, 6 = 8 (Korean), 7 = 11 (Traditional Chinese, TW wording),
  8 = 12 (Traditional Chinese, HK wording), 9 = a 144-byte stub.
* `pilot_list` (`E6902738`) gives the keys: `0x4F03C86C` = full name key
  (`P001A01`, in `system`), `0x44359307` = short name key (`PS001A01`),
  `0xBA0F2DED` = voice actor key (`S_PILOT_001`, in `out`). 169 of 170 slots
  get a pilot name and 150 a voice actor this way.

### GVS character_list

Field `0x3B22BD60` of the 13 `character_list` versions is the default pilot id
(132/132 rows hit a `pilot_list` id). Bosses are not in `character_list`; a boss
unit named by exactly one slot takes that slot.

### Over Boost side

* `vsac27_Release.exe` holds no `VO_%` or `STREAMPATH` format string: voice
  stems only exist as CRCs at run time (`character_list.pilotPresentationHash`,
  vrtbl `voiceKey`, `streamPathId`). A `GVS_` stem is therefore as valid as a
  `VO_` stem; T1 confirms it in game.
* vrtbl row (`pilotvoiceresourcetable.vrtbl`, `090sound` `0x8C428AF2`):
  `voiceKey = CRC32(stem)`, `votPackage`, `dummyPackage = 0x147BC38E`,
  `bankPackage`, `streamPathId = CRC32("STREAMPATH_ST_" + stem)`. The
  workspace table has 346 rows today.
* `raw_path_id_release.json` entry: key `STREAMPATH_ST_<stem>`, `kind:
  stream`, `hash = streamPathId`, `path = sha1(source) + ".nus3audio"`,
  `source` = the relative path of the loose file; the Rust codec rebuilds the
  `.vgsht1` from the JSON.
* Bank: BINF name `{STEM}_01_ST_01`, BINF id `CRC32(upper name)`, which must
  not fall below `0x10000` (`pilot_voice_bank_id`). All 159 GVS names pass.
* Pack ids are chosen: vot `CRC32("{STEM}_vot")`
  (`vot_package_for_stem`), bank `CRC32("{STEM}_01_ST_01_bank")`
  (`bankPackageForStem` in `soundChainModel.ts`). The 318 ids collide neither
  with each other nor with the 19,372 packs in `dplcache_release` and `mod`;
  the 159 voice keys and stream ids collide with no vrtbl row.
* `parse_voice_stem` (`format/raw_path_id.rs`) accepts only `VO_dddd_Pdd_d`;
  `stem_for_voice_key` (`format/pilot_voice_resource.rs`) only maps `VO_`
  stems. Both need the GVS grammar (task O1).
* The OB workspace `character_list` already has the GVS units the author
  ported: row `entryId = 1_000_000_000 + GVS unit id` (`1001014001` is GVS
  Gouf `1014001`), with empty pilot names and `pilotPresentationHash = 0`.
  GVS unit ids follow the OB scheme and shared units point at the same unit
  shell archive (`1001001` is `0x7C45E54C` in both games).

## Naming

`SS` and `nn` come from the GVS voice key `VO_SS_Pnn`; the last digit is a
variant reserved for a second vot of the same audio (all 159 slots are `0`).

| Item | Example (`VO_01_P01`, Amuro Ray) |
|---|---|
| Slot stem | `GVS_01_P01_0` |
| `voiceKey` / `pilotPresentationHash` | `CRC32("GVS_01_P01_0")` = `0xD087B2D8` |
| `streamPathId` | `CRC32("STREAMPATH_ST_GVS_01_P01_0")` |
| raw_path_id `source` | `091waveform/voice/pilot/gvs_01/GVS_01_P01_0_01_ST_01.nus3audio` |
| Loose audio file | `E:\OBHK0.3_v27\data\x64\091waveform\voice\pilot\gvs_01\GVS_01_P01_0_01_ST_01.nus3audio` |
| vot pack | `0x%08X` of `CRC32("GVS_01_P01_0_vot")`, workspace `E:\XB\mod\090sound\vot\0x........\` |
| vot file / `selfId` | `gvs_01_p01_0_01.vot`, `selfId = CRC32("gvs_01_p01_0_01")` |
| Bank pack | `CRC32("GVS_01_P01_0_01_ST_01_bank")`, workspace `E:\XB\mod\091waveform\voice\pilot\GVS_01_P01_0\` |
| Bank file / BINF | `GVS_01_P01_0_01_ST_01.nus3bank`, BINF name `GVS_01_P01_0_01_ST_01` |
| Staging (AT9 in, BNSF out) | `<staging>\at9\gvs_01\GVS_01_P01_0_01_ST_01.nus3audio`, `<staging>\bnsf\gvs_01\...` |

### Cue names

Cue (track) names stay as GVS ships them. Reasons: every vot cue id and every
`KPKP` row is `CRC32(upper name)`, so keeping the names keeps 63,526 cue
references and the lip-sync tables valid without a rewrite; and GVS itself
loads banks with the same cue names at once (each pilot's memory and stream
banks share all their names; `GVS_14_P50_0` and `GVS_80_P42_0` share
`vo_80_p42_*`), which shows the engine resolves a cue inside the bank the
voice resource names. T2 checks the same with an OB and a GVS Amuro in one
match. If T2 fails, the fallback-free fix is a rename pass
(`vo_` -> `gvs_`, vot and `KPKP` ids recomputed) in the converter.

## Conversion rules

### Audio

1. Copy each slot's stream (`<dump>\<sha1>.nus3audio`) to the AT9 staging path
   under its new name. Bytes are unchanged.
2. EXVS2-Audio-Editor converts every non-BNSF track to BNSF / IS14 48000 Hz
   mono; track count, ids and names stay; loop points come from the WAV `smpl`
   chunk as today. A file that already is all BNSF is an error unless
   `--overwrite` is given (no silent skip of whole files).
3. TAURI checks every staged BNSF file: same track names, ids and count as its
   AT9 source, every track BNSF IS14. Any mismatch stops the build.

### Bank

`build_pilot_voice_bank` from the BNSF tracks (same path as Slot Add): the
base bank from the dplcache, TONE records copied by name / suffix, clock
`n_samples` from each BNSF track, bank name and BINF id from the stem. The
suffix match must accept any prefix and case (`VO_48_P42_ATK_10`,
`vo_80_p42_*` in `GVS_14_P50_0`); `CueNames` already compares upper-case.

### vot

1. Parse the GVS file with the OB layout, accepting `version` 0 and 1 and a
   missing deferred table (`+0x10 == 0`); any other deviation is an error.
2. Write `version = 1`, `selfId = CRC32("{lower stem}_01")`, an empty deferred
   table, and the rows below. The result must parse with
   `voice_order_table::parse_bytes`.
3. Situation rows: kind 0 unchanged. Kind 4 (`unit id == key`): the key maps
   to every OB row of that unit: `1_000_000_000 + id` when that GVS port row
   exists, and `id` itself when OB has row `id` and both games name the same
   unit shell archive. One row per mapped id (same situation id, same cues;
   OB picks among passing rows at random, and only one passes per unit). A
   row with no mapped id is dropped and listed in the report.
4. Dialogue rows, per condition:
   * kind 0: unchanged.
   * kind 4: as above; a row with several mapped ids is written once per
     combination.
   * kind 5 (`voice key == key`): the GVS resource key maps to the stem CRC of
     the slot that holds that record. A key of a slot without data (table C)
     drops the row (reported).
   * kind 1 / 2 / 3 (group): the key stays; the group gets the new members
     (see [Voice category groups](#voice-category-groups)).
   * Speaker-2 lines play the partner's cue; it resolves in the partner's bank
     when the partner is a ported slot (names kept). Aliasing a partner to an
     OB vanilla voice is out of scope for the first pass.
5. Report per slot: rows kept, duplicated, dropped (with reason), cue ids not
   in the slot's bank (only `0x9CEF2C6C` in `GVS_23_P01_0` is expected), and
   situation ids absent from OB (2 known).

### KPKP

Copy the GVS `0001.kpkp` as vot pack file 1 after checking: magic `KPKP`,
rows sorted by cue id, every cue id in the slot's bank, blocks inside the file.

### Voice resource rows (vrtbl)

Append one row per slot (159): `voiceKey`, `votPackage`, `dummyPackage =
0x147BC38E`, `bankPackage`, `streamPathId`, written with
`pilot_voice_resource::build_bytes`. Existing rows are kept in place.

### raw_path_id

Add 159 JSON entries (`STREAMPATH_ST_<stem>`, `kind: stream`, `hash`, `path`,
`source`, params 0) and rebuild the `.vgsht1` from the JSON with the existing
codec (sorted ids, string offsets shifted).

### Voice category groups

New Rust codec for OB's three `.vctbl` files (`voicecategorytable_character`
/ `_pilot` / `_condition`), byte-exact round trip of the OB files first.

* Pilot groups (kind 2): for each GVS group, add the stem CRC of every
  ported slot whose GVS resource key is a member.
* Character groups (kind 1): for each GVS group, add every mapped OB row id of
  its GVS unit members. The 3 GVS-only groups are inserted (keys sorted).
* Condition groups (kind 3, 7 keys, 68 dialogue conditions): the record
  layout (`0x20` bytes) is not decoded yet; until task O6 decodes it, rows
  with a kind-3 condition are dropped and reported.

### character_list

For each row of table D: `pilotPresentationHash = CRC32(stem)`,
`pilotNameShort` / `pilotNameFull` = the GVS Japanese names with `·` (U+00B7)
written as `・` (U+30FB) like OB. The `.json` and the `.bin` are written by the
Rust Character List codec in one step (u32 values as their 32-bit pattern, see
the Character List save trap in
`docs/agent-sessions/2026-08-23-custom-pilot-voice-vo-1000.md`). A row whose
name text is missing (`1101002001`, `GVS_01_P51_0`) keeps its current names
and is reported. Rows outside table D are not touched.

## Implementation tasks

### EXVS2-Audio-Editor (`E:\research\EXVS2-Audio-Editor`)

- [x] A1 Move the batch core of `ui/main_area/bnsf_convert.rs` (vgmstream batch
  decode + parallel IS14 batch encode, no UI store) into a library module
  `nus3bank::bnsf_batch`: `convert_file(input, output) -> FileReport`. The More
  menu's "convert all to BNSF" keeps working through it. *Done as*
  `encode_payloads_to_bnsf` + `convert_nus3audio_file` in
  `ui/main_area/bnsf_convert.rs` (the vgmstream batch helper lives in the UI
  layer) and the folder walk in the top-level `bnsf_batch` module.
- [x] A2 CLI flag in `main.rs` next to `--debug-json`:
  `--convert-bnsf-dir <input dir> <output dir> [--overwrite]`. Walks
  `*.nus3audio` recursively, keeps relative paths, one file at a time, writes
  through a temp file and rename, prints one JSON line per file and a summary,
  exits non-zero on any failure.
- [x] A3 Tests: a temp folder of two `.nus3audio` files with sine WAV tracks
  (output equals the More-menu result byte for byte); env-gated real AT9
  folder test.
- [x] A4 `cargo check` and the tests; README / locale text for the flag.

### TAURI: GVS crate (`src-tauri/crates/gvs`)

- [x] G1 `text.rs`: NTXL decode + lookup (above), all members of `system` /
  `out` / `commandlist`; tests against the workspace files (key counts 3364 /
  1340 / 1157 for Japanese).
- [x] G2 `voice.rs`: voice resource table codec (member 4, byte-exact
  rebuild); fix the `voice_slots` schema entry (member 2 is not a voice table)
  and add `pilot_voice_resources`; name `0x3B22BD60` `default_pilot_id` in the
  character_list schema.
- [x] G3 vot reader for GVS (`version` 0 / 1, no deferred table), voice
  category reader, `KPKP` check.
- [x] G4 `voice_inventory`: slots, names, units, default pilots, sources,
  missing data; deterministic, sorted as the GVS table. Provenance headers per
  `tools/stamp_mbon_gvs_notices.py`. *Done in* `voice_port/inventory.rs`: it
  also reads the OB workspace, so it belongs to the adapter (ADR 0010).

### TAURI: OB format modules (`src-tauri/src/format`)

- [x] O1 Stem grammar: `parse_voice_stem` accepts `GVS_dd_Pdd_d` as a second,
  explicit form; `stem_for_voice_key` also maps `GVS_00..99_P00..99_0`.
- [x] O2 `pilot_voice_build.rs`: bank-pack id helper in Rust
  (`bank_package_for_stem`, same formula as the TypeScript one); vot pack
  writer takes a given `KPKP` instead of the empty one.
- [x] O3 `voice_order_table.rs`: builder entry for converted tables (the
  parser stays version 1 only).
- [x] O4 `voice_category_table.rs` (new): character / pilot / condition
  codec, byte-exact on the three OB files, member add / group insert.
- [x] O5 `characterlist.rs`: batch bind (hash + names) for a list of rows.
  *Done in* `voice_port/build.rs` (`update_character_list`) through the
  existing entry JSON codec; `characterlist.rs` is unchanged.
- [x] O6 Decode the condition-category record (`0x20` bytes) with OB IDA
  (condition evaluator `0x1405DE080`), then map kind-3 conditions. *Not
  needed:* the 12 GVS condition records are byte-identical to OB's, so kind-3
  conditions are kept as they are; the record stays undecoded.

### TAURI: port adapter (`src-tauri/src/gvs/voice_port/`)

The only GVS code that imports OB modules lives here, as the MBON stage port
does (ADR 0010).

- [x] P1 `plan`: inventory + naming + id checks (collisions with the
  dplcache, mod folder, vrtbl, raw_path_id; bank id range) -> plan JSON with
  every file it will write.
- [x] P2 `stage_audio`: copy the 159 streams to the AT9 staging folder.
- [x] P3 `build`: read the BNSF staging folder, check it, build every bank /
  vot / KPKP / structure JSON, vrtbl, raw_path_id, vctbl and character_list in
  memory; then write all files (`.orig` backups as the existing writers do)
  and copy the BNSF files into the game `091waveform\voice\pilot\gvs_SS\`.
  Nothing is written when any step fails. *Changed:* Build writes only the
  workspace; copying the streams into the game and repacking is a separate
  **Deploy** step (`voice_port/deploy.rs`), so the mod folder stays the single
  source for later edits.
- [x] P4 Report JSON + markdown: per slot rows kept / duplicated / dropped,
  unresolved cues, character_list changes, packs to repack. *Done as* the JSON
  report, rendered by the panel's Build report view (no markdown file).
- [x] P5 Tauri commands (`spawn_blocking`) and a CLI binary
  `gvs_tool voice-port plan|stage|build` (debug builds only, single target dir).

### TAURI: frontend

- [x] F1 GVS Voice Port panel (GVS workspace, Sound group): inventory table
  (table A with search), path inputs that remember their last value (GVS game
  folder, GVS workspace, OB workspace, game data folder, staging folder),
  Plan / Stage audio / Build buttons, the report. Data processing stays in
  Rust.
- [x] F2 i18n `en-US` / `zh-CN`.
- [x] F3 The new rows appear in the existing Test Editor pages (Pilot Voice
  Table, VOT, Pilot Voice Bank, Raw Path ID, Character List) with `GVS_` stems
  shown; check each page parses them. *Checked* in code and tests: the stem
  grammar (`soundChainModel.ts`, Rust `parse_voice_stem`), the vrtbl stem map,
  Raw Path ID preview and `pilotVoiceSourceForStem` take `GVS_` stems.

### Docs

- [x] D1 Move the verified formats of this report into
  `docs/exvs2-audio-voice-bgm-indexing.md` (GVS stems) and
  `docs/mbon-gvs/README.md` (voice table, NTXL text) as they are implemented.

## Operator steps

1. TAURI GVS workspace: extract `090sound` (`8C428AF2`), `raw_path_id`
   (`264D1CA7`), `012list/pilot_list` (`E6902738`), `012list/character_list`
   (`DFD38C70`), `010localizedtext/system` (`1212B83E`) and `out`
   (`C9D206AA`). The OB workspace `E:\XB\mod` must have `090sound`,
   `raw_path_id` and `012list/character_list` extracted.
2. GVS workspace -> Sound -> **Voice port** (or the `gvs_tool voice-port` CLI with
   the same five subcommands). Set the five folders; each input keeps its
   last path.
3. **Plan** writes `<mod>\gvs_voice\gvs_voice_port.json`. Untick slots there
   (or in the panel) to leave them out; names and bindings can be edited in
   that file before Build.
4. **Stage audio** copies the 159 AT9 streams to `<mod>\gvs_voice\at9\gvs_SS\`
   and the GVS vot members to `<mod>\gvs_voice\source\vot\<stem>\`.
5. **Convert to BNSF** runs `exvs2_audio_editor --convert-bnsf-dir` into
   `<mod>\gvs_voice\bnsf\` (see Performance for the time).
6. **Build** writes every OB file inside `<mod>` (table below) and
   `<mod>\gvs_voice\gvs_voice_port_report.json`.
7. **Deploy** copies the BNSF streams to
   `E:\OBHK0.3_v27\data\x64\091waveform\voice\pilot\gvs_SS\` and repacks the
   318 voice packs plus `0x8C428AF2` (090sound), `0x264D1CA7` (raw_path_id)
   and `0xDFD38C70` (character_list) into `E:\OBHK0.3_v27\data\x64\mod`. Packs
   it replaces are copied to `<mod>\gvs_voice\deploy_backup\` first (once).
8. In-game tests below.

## Files written

| Where | What | Count |
|---|---|---|
| `E:\XB\mod\090sound\vot\0x........\` | `0.vot`, `1.bin` (KPKP), structure JSON | 159 packs |
| `E:\XB\mod\091waveform\voice\pilot\GVS_SS_Pnn_0\` | `.nus3bank`, structure JSON | 159 packs |
| `E:\XB\mod\090sound\090sound\` | `pilotvoiceresourcetable.vrtbl` (+159 rows), three `.vctbl` | 1 pack |
| `E:\XB\mod\090sound\raw_path_id\` | `raw_path_id_release.json` / `.vgsht1` (+159) | 1 pack |
| `E:\XB\mod\012list\character_list\` | `character_list.json`, `character_list.bin` (135 rows) | 1 pack |
| `E:\XB\mod\gvs_voice\` | plan, report, `at9\`, `bnsf\`, `source\vot\`, `deploy_backup\` | the port's own files |
| `E:\OBHK0.3_v27\data\x64\091waveform\voice\pilot\gvs_SS\` | BNSF `.nus3audio` (Deploy) | 159 files, about 1.5 GB |
| `E:\OBHK0.3_v27\data\x64\mod\` | 321 repacked `.fhm2d` (Deploy) | 318 voice packs + 3 table packs |

## Validation gates (automated, before any write)

- Every vot cue id resolves in its slot's bank, or is listed in the build
  report. The build found 5 such ids in 3 slots, each a track of a sibling
  slot of the same series (`GVS_18_P03_0`, `GVS_23_P01_0`, `GVS_28_P07_0`; see
  the process log). The research survey above counted 1; the build checks
  every own cue of every slot and is the number to use.
- `KPKP` rows are sorted and inside the table; rows whose cue the bank lacks
  are counted, not removed (229 in all).
- Every BNSF track matches its AT9 source (name, id, count) and is IS14.
- Bank ids `>= 0x10000` and unique; pack ids, voice keys and stream ids
  unique against the dplcache, the mod folder, vrtbl and raw_path_id.
- Untouched vrtbl rows, raw_path_id rows and vctbl groups rebuild byte for
  byte; the three `.vctbl` and the vrtbl parse back.
- character_list: only table D rows change, only the three fields.

## In-game tests

2026-10-17: the user tested the deployed port in game and reported no problem.

| Test | Setup | Pass |
|---|---|---|
| T1 | `1001001001` (GVS Gundam, `GVS_01_P01_0`) in versus | Select line, battle lines, mouth moves |
| T2 | OB Gundam `1001001` vs GVS Gundam `1001001001` | Each plays its own Amuro recording |
| T3 | Any slot after all 159 rows are in | No load error, voices play (table sizes) |
| T4 | A slot whose GVS vot was `version 0` | Same as T1 |
| T5 | Two GVS slots with a dialogue pair (kind 5) | The paired lines play |
| T6 | A situation id from the 28 dialogue ids not in the template | It plays, or it is listed as unsupported |

## Performance

- The IS14 encoder is CPU bound and external: 248 tracks (9.9 MB AT9) took
  11.7 s with all cores. Measured on the full run: 69,199 tracks in 2,755 s
  (46 minutes, 25 tracks/s), BNSF 1,523 MB. Converting one file at a time
  keeps memory at one file's PCM (about 120 MB for the largest).
- Build reads each BNSF file once for the bank clocks and copies it once.
- The plan step only reads tables and stream headers (no audio decode).

## Open points

- The 11 slots of table C need the GVS DLC data.
- `0x44` / `0x48` / `0x4C` / `0x50` of the GVS voice record and the condition
  category record (O6) are not decoded.
- Units with several pilots in GVS (for example `8003001`: Shiro, Karen,
  Sanders) bind only the default pilot; the other slots are ported and can be
  chosen per row in the Character List editor.

## Inventory

Generated from the data on 2026-10-17; the P1 plan step regenerates it.

### A. Voice slots to port (159)

`*` marks a unit whose GVS default pilot (character_list field `0x3B22BD60`) is
this slot's pilot.

| # | OB stem | GVS voice key | Pilot (EN) | Pilot (JA) | Voice actor | GVS units | Tracks | AT9 MB |
|---|---|---|---|---|---|---|---|---|
| 1 | `GVS_01_P01_0` | `VO_01_P01` | Amuro Ray | アムロ・レイ | Toru Furuya | *1001001 RX-78-2<br>1015001 RX-77-2<br>1016001 RX-75<br>2006001 RX-139<br>47001001 RGM-79SP<br>1014001 MS-07B | 753 | 22.2 |
| 2 | `GVS_01_P42_0` | `VO_01_P42` | Kai Shiden | カイ・シデン | Toshio Furukawa | *1015001 RX-77-2<br>1016001 RX-75 | 462 | 13.8 |
| 3 | `GVS_01_P43_0` | `VO_01_P43` | Hayato Kobayashi | ハヤト・コバヤシ | Kiyonobu Suzuki | 1015001 RX-77-2<br>*1016001 RX-75 | 452 | 13.3 |
| 4 | `GVS_01_P44_0` | `VO_01_P44` | Ryu Jose | リュウ・ホセイ | Shozo Iizuka | 1001001 RX-78-2<br>1015001 RX-77-2<br>1016001 RX-75 | 430 | 11.9 |
| 5 | `GVS_01_P02_0` | `VO_01_P02` | Char Aznable | シャア・アズナブル | Shuichi Ikeda | *1002001 YMS-14 | 323 | 6.9 |
| 6 | `GVS_01_P08_0` | `VO_01_P08` | Char Aznable | シャア・アズナブル | Shuichi Ikeda | *1008001 MS-06S | 468 | 13.7 |
| 7 | `GVS_01_P04_0` | `VO_01_P04` | Char Aznable | シャア・アズナブル | Shuichi Ikeda | *1004001 MSN-02 | 480 | 11.7 |
| 8 | `GVS_01_P07_0` | `VO_01_P07` | Cucuruz Doan | ククルス・ドアン | Kenji Nomura | *1007001 MS-06J | 474 | 14.1 |
| 9 | `GVS_01_P41_0` | `VO_01_P41` | Ramba Ral | ランバ・ラル | Shigeo Kiyama | *1014001 MS-07B | 456 | 13.7 |
| 10 | `GVS_01_P05_0` | `VO_01_P05` | M'Quve | マ・クベ | Masahiko Tanaka | *1005001 YMS-15 | 384 | 12.2 |
| 11 | `GVS_01_P46_0` | `VO_01_P46` | Gaia | ガイア | Kazuya Ichijo | *1017001 MS-09 | 405 | 15.8 |
| 12 | `GVS_01_P47_0` | `VO_01_P47` | Ortega | オルテガ | Kenichiro Matsuda | 1017001 MS-09 | 408 | 13.1 |
| 13 | `GVS_01_P48_0` | `VO_01_P48` | Mash | マッシュ | Toshihide Tsuchiya | 1017001 MS-09 | 412 | 15.1 |
| 14 | `GVS_02_P01_0` | `VO_02_P01` | Kamille Bidan | カミーユ・ビダン | Nobuo Tobita | *2001001 MSZ-006 | 420 | 10.7 |
| 15 | `GVS_02_P09_0` | `VO_02_P09` | Kamille Bidan | カミーユ・ビダン | Nobuo Tobita | *2009001 RX-178 | 469 | 11.7 |
| 16 | `GVS_02_P02_0` | `VO_02_P02` | Quattro Bajeena | クワトロ・バジーナ | Shuichi Ikeda | *2002001 MSN-00100 | 339 | 6.5 |
| 17 | `GVS_02_P05_0` | `VO_02_P05` | Emma Sheen | エマ・シーン | Maya Okamoto | *2005001 RX-178 | 351 | 7.5 |
| 18 | `GVS_02_P41_0` | `VO_02_P41` | Fa Yuiry | ファ・ユイリィ | Satomi Arai | *2012001 MSA-005<br>*2017001 MSA-003 | 389 | 10.0 |
| 19 | `GVS_02_P46_0` | `VO_02_P46` | Apolly Bay | アポリー・ベイ | Toru Okawa | *2011001 MSA-099 | 411 | 11.5 |
| 20 | `GVS_02_P44_0` | `VO_02_P44` | Amuro Ray | アムロ・レイ | Toru Furuya | 2011001 MSA-099 | 458 | 12.8 |
| 21 | `GVS_02_P10_0` | `VO_02_P10` | Jerid Messa | ジェリド・メサ | Kazuhiko Inoue | 2009001 RX-178<br>*2013001 RMS-108<br>2014001 RX-110<br>2015001 RMS-106 | 676 | 20.9 |
| 22 | `GVS_02_P16_0` | `VO_02_P16` | Jerid Messa | ジェリド・メサ | Kazuhiko Inoue | *2016001 NRX-055 | 451 | 15.1 |
| 23 | `GVS_02_P45_0` | `VO_02_P45` | Mouar Pharaoh | マウアー・ファラオ | Marika Hayashi | *2014001 RX-110 | 411 | 12.1 |
| 24 | `GVS_02_P03_0` | `VO_02_P03` | Paptimus Scirocco | パプテマス・シロッコ | Bin Shimada | *2003001 PMX-000 | 349 | 10.1 |
| 25 | `GVS_02_P04_0` | `VO_02_P04` | Paptimus Scirocco | パプテマス・シロッコ | Bin Shimada | *2004001 PMX-003 | 355 | 11.8 |
| 26 | `GVS_02_P47_0` | `VO_02_P47` | Sarah Zabiarov | サラ・ザビアロフ | Saori Yumiba | 2013001 RMS-108<br>*2015001 RMS-106 | 434 | 10.4 |
| 27 | `GVS_02_P50_0` | `VO_02_P50` | Rosamia Badam | ロザミア・バダム | Yuu Asakawa | 2016001 NRX-055 | 515 | 14.4 |
| 28 | `GVS_03_P01_0` | `VO_03_P01` | Judau Ashta | ジュドー・アーシタ | Kazuki Yao | *3001001 FA-010S | 449 | 12.4 |
| 29 | `GVS_03_P12_0` | `VO_03_P12` | Judau Ashta | ジュドー・アーシタ | Kazuki Yao | *3012001 MSZ-010 | 520 | 15.7 |
| 30 | `GVS_03_P06_0` | `VO_03_P06` | Roux Louka | ルー・ルカ | Naoko Matsui | 2001001 MSZ-006 | 467 | 14.7 |
| 31 | `GVS_03_P09_0` | `VO_03_P09` | Elle Vianno | エル・ビアンノ | Eriko Hara | 2005001 RX-178 | 503 | 13.7 |
| 32 | `GVS_03_P10_0` | `VO_03_P10` | Beecha Oleg | ビーチャ・オーレグ | Shingo Hiromori | 2002001 MSN-00100 | 498 | 12.5 |
| 33 | `GVS_03_P03_0` | `VO_03_P03` | Haman Karn | ハマーン・カーン | Yoshiko Sakakibara | *3003001 AMX-004 | 566 | 17.5 |
| 34 | `GVS_03_P41_0` | `VO_03_P41` | Ple-Two | プルツー | Youko Honda | *3002001 AMX-004-2 | 455 | 11.7 |
| 35 | `GVS_04_P01_0` | `VO_04_P01` | Seabook Arno | シーブック・アノー | Koji Tsujitani | *4001001 F91 | 328 | 7.0 |
| 36 | `GVS_04_P41_0` | `VO_04_P41` | Cecily Fairchild | セシリー・フェアチャイルド | Yumi Toma | *4004001 XM-07 | 396 | 12.2 |
| 37 | `GVS_04_P02_0` | `VO_04_P02` | Zabine Chareux | ザビーネ・シャル | Kiyoyuki Yanada | *4002001 XM-05 | 372 | 8.7 |
| 38 | `GVS_05_P01_0` | `VO_05_P01` | Uso Ewin | ウッソ・エヴィン | Daisuke Sakaguchi | *5001001 LM314V21 | 333 | 8.4 |
| 39 | `GVS_05_P11_0` | `VO_05_P11` | Marbet Fingerhat | マーベット・フィンガーハット | Akiko Kimura | 5002001 LM111E02 | 558 | 13.7 |
| 40 | `GVS_05_P02_0` | `VO_05_P02` | Junko Jenko | ジュンコ・ジェンコ | Yuko Kobayashi | *5002001 LM111E02 | 372 | 10.3 |
| 41 | `GVS_05_P09_0` | `VO_05_P09` | Mahalia Merrill | マヘリア・メリル | Mari Maruta | 5002001 LM111E02 | 600 | 14.7 |
| 42 | `GVS_05_P05_0` | `VO_05_P05` | Kite Bush | ケイト・ブッシュ | Shinobu Adachi | 5002001 LM111E02 | 589 | 15.3 |
| 43 | `GVS_05_P07_0` | `VO_05_P07` | Peggie Lee | ペギー・リー | Kae Araki | 5002001 LM111E02 | 599 | 15.6 |
| 44 | `GVS_05_P03_0` | `VO_05_P03` | Katejina Loos | カテジナ・ルース | Kumiko Watanabe | *5003001 ZMT-S33S | 480 | 15.3 |
| 45 | `GVS_08_P01_0` | `VO_08_P01` | Shiro Amada | シロー・アマダ | Nobuyuki Hiyama | *8001001 RX-79[G]Ez-8 | 326 | 7.0 |
| 46 | `GVS_08_P03_0` | `VO_08_P03` | Shiro Amada | シロー・アマダ | Nobuyuki Hiyama | *8003001 RX-79[G] | 459 | 12.0 |
| 47 | `GVS_08_P42_0` | `VO_08_P42` | Terry Sanders Jr. | テリー・サンダースJr. | Tessyo Genda | 8003001 RX-79[G] | 415 | 12.5 |
| 48 | `GVS_08_P41_0` | `VO_08_P41` | Karen Joshua | カレン・ジョシュワ | Mami Koyama | 8003001 RX-79[G] | 409 | 11.4 |
| 49 | `GVS_08_P02_0` | `VO_08_P02` | Norris Packard | ノリス・パッカード | Osamu Ichikawa | *8002001 MS-07B-3 | 342 | 9.9 |
| 50 | `GVS_10_P01_0` | `VO_10_P01` | Loran Cehack | ロラン・セアック | Romi Park | *10001001 System-∀99 | 440 | 13.7 |
| 51 | `GVS_10_P04_0` | `VO_10_P04` | Sochie Heim | ソシエ・ハイム | Akino Murata | *10004001 AMX-109 | 399 | 8.7 |
| 52 | `GVS_10_P05_0` | `VO_10_P05` | Miashei Kune | メシェー・クン | Noriko Kito | 10004001 AMX-109 | 429 | 10.5 |
| 53 | `GVS_10_P03_0` | `VO_10_P03` | Harry Ord | ハリー・オード | Tetsu Inada | *10003001 MRC-F20 | 360 | 9.0 |
| 54 | `GVS_10_P41_0` | `VO_10_P41` | Corin Nander | コレン・ナンダー | Yasuhiko Kawazu | *10005001 AMX-109 | 381 | 13.7 |
| 55 | `GVS_10_P06_0` | `VO_10_P06` | Poe Aijee | ポゥ・エイジ | Yumiko Nakanishi | *10006001 MRC-F20 | 487 | 13.9 |
| 56 | `GVS_10_P02_0` | `VO_10_P02` | Gym Ghingnham | ギム・ギンガナム | Takehito Koyasu | *10002001 CONCEPT-X6-1-2 | 426 | 16.9 |
| 57 | `GVS_13_P01_0` | `VO_13_P01` | Kou Uraki | コウ・ウラキ | Ryo Horikawa | *13001001 RX-78GP01-Fb | 357 | 8.8 |
| 58 | `GVS_13_P04_0` | `VO_13_P04` | Kou Uraki | コウ・ウラキ | Ryo Horikawa | *13004001 RX-78GP03S | 401 | 10.8 |
| 59 | `GVS_13_P42_0` | `VO_13_P42` | Chuck Keith | チャック・キース | Yoshiharu Yamada | *13006001 RGC-83 | 422 | 14.4 |
| 60 | `GVS_13_P41_0` | `VO_13_P41` | South Burning | サウス・バニング | Masashi Sugawara | *13007001 RGM-79N | 439 | 14.2 |
| 61 | `GVS_13_P02_0` | `VO_13_P02` | Anavel Gato | アナベル・ガトー | Akio Ohtsuka | *13002001 RX-78GP02A | 361 | 10.3 |
| 62 | `GVS_14_P01_0` | `VO_14_P01` | Setsuna F Seiei | 刹那・Ｆ・セイエイ | Mamoru Miyano | *14001001 GN-001 | 352 | 7.5 |
| 63 | `GVS_14_P06_0` | `VO_14_P06` | Lockon Stratos | ロックオン・ストラトス | Shin-ichiro Miki | *14006001 GN-002 | 379 | 11.6 |
| 64 | `GVS_14_P43_0` | `VO_14_P43` | Allelujah Haptism | アレルヤ・ハプティズム | Hiroyuki Yoshino | *14017001 GN-003 | 577 | 16.1 |
| 65 | `GVS_14_P15_0` | `VO_14_P15` | Tieria Erde | ティエリア・アーデ | Hiroshi Kamiya | *14018001 GN-005 | 471 | 14.8 |
| 66 | `GVS_14_P41_0` | `VO_14_P41` | Johann Trinity | ヨハン・トリニティ | Katsuyuki Konishi | *14019001 GNW-001 | 453 | 13.9 |
| 67 | `GVS_14_P42_0` | `VO_14_P42` | Michael Trinity | ミハエル・トリニティ | Daisuke Namikawa | *14020001 GNW-002 | 434 | 13.9 |
| 68 | `GVS_14_P08_0` | `VO_14_P08` | Nena Trinity | ネーナ・トリニティ | Rie Kugimiya | *14008001 GNW-003 | 692 | 20.4 |
| 69 | `GVS_14_P44_0` | `VO_14_P44` | Graham Aker | グラハム・エーカー | Yuichi Nakamura | *14021001 SVMS-01E | 417 | 12.6 |
| 70 | `GVS_14_P13_0` | `VO_14_P13` | Patrick Colasour | パトリック・コーラサワー | Kenji Hamada | 14023001 GNX-603T | 840 | 27.1 |
| 71 | `GVS_14_P45_0` | `VO_14_P45` | Sergei Smirnov | セルゲイ・スミルノフ | Unsho Ishizuka | *14023001 GNX-603T | 452 | 13.3 |
| 72 | `GVS_14_P14_0` | `VO_14_P14` | Soma Peries | ソーマ・ピーリス | Arisa Ogasawara | *14014001 MSJ-06Ⅱ-SP<br>14023001 GNX-603T | 656 | 19.4 |
| 73 | `GVS_14_P05_0` | `VO_14_P05` | Gary Biaggi | アリー・アル・サーシェス | Keiji Fujiwara | 14020001 GNW-002 | 360 | 10.6 |
| 74 | `GVS_14_P50_0` | `VO_14_P50` | Alejandro Corner | アレハンドロ・コーナー | Yasunori Matsumoto | *14024001 GNMS-XCVII | 248 | 9.9 |
| 75 | `GVS_15_P01_0` | `VO_15_P01` | Banagher Links | バナージ・リンクス | Koki Uchiyama | *15001001 RX-0 | 536 | 15.0 |
| 76 | `GVS_15_P05_0` | `VO_15_P05` | Marida Cruz | マリーダ・クルス | Yuhko Kaida | *15005001 RX-0 | 394 | 10.6 |
| 77 | `GVS_15_P04_0` | `VO_15_P04` | Riddhe Marcenas | リディ・マーセナス | Daisuke Namikawa | *15004001 MSN-001A1<br>*15011001 RGZ-95 | 717 | 21.2 |
| 78 | `GVS_15_P41_0` | `VO_15_P41` | Nigel Garrett | ナイジェル・ギャレット | Yuichi Nakamura | *15010001 RGM-96X<br>15011001 RGZ-95 | 438 | 11.5 |
| 79 | `GVS_15_P42_0` | `VO_15_P42` | Daryl McGuinness | ダリル・マッギネス | Anri Katsu | 15010001 RGM-96X<br>15011001 RGZ-95 | 417 | 12.7 |
| 80 | `GVS_15_P43_0` | `VO_15_P43` | Watts Stepney | ワッツ・ステップニー | Hiroki Yasumoto | 15010001 RGM-96X<br>15011001 RGZ-95 | 412 | 13.0 |
| 81 | `GVS_15_P03_0` | `VO_15_P03` | Full Frontal | フル・フロンタル | Shuichi Ikeda | *15003001 MSN-06S | 439 | 13.3 |
| 82 | `GVS_15_P02_0` | `VO_15_P02` | Marida Cruz | マリーダ・クルス | Yuhko Kaida | *15002001 NZ-666 | 465 | 12.7 |
| 83 | `GVS_17_P01_0` | `VO_17_P01` | Amuro Ray | アムロ・レイ | Toru Furuya | *17001001 RX-93<br>17003001 RGZ-91 | 477 | 11.8 |
| 84 | `GVS_17_P03_0` | `VO_17_P03` | Chan Agi | チェーン・アギ | Fumiko Orikasa | 17003001 RGZ-91 | 465 | 12.9 |
| 85 | `GVS_17_P42_0` | `VO_17_P42` | Kayra Su | ケーラ・スゥ | Shinobu Adachi | *17003001 RGZ-91 | 411 | 10.3 |
| 86 | `GVS_17_P02_0` | `VO_17_P02` | Char Aznable | シャア・アズナブル | Shuichi Ikeda | *17002001 MSN-04 | 266 | 5.8 |
| 87 | `GVS_17_P04_0` | `VO_17_P04` | Gyunei Guss | ギュネイ・ガス | Koichi Yamadera | *17004001 MSN-03 | 455 | 12.5 |
| 88 | `GVS_18_P01_0` | `VO_18_P01` | Domon Kasshu | ドモン・カッシュ | Tomokazu Seki | *18001001 GF13-017NJⅡ | 361 | 8.5 |
| 89 | `GVS_18_P03_0` | `VO_18_P03` | Master Asia | 東方不敗マスター・アジア | Yosuke Akimoto | *18003001 GF13-001NHⅡ | 343 | 9.3 |
| 90 | `GVS_20_P01_0` | `VO_20_P01` | Kira Yamato | キラ・ヤマト | Soichiro Hoshi | *20001001 GAT-X105 | 206 | 4.5 |
| 91 | `GVS_20_P05_0` | `VO_20_P05` | Kira Yamato | キラ・ヤマト | Soichiro Hoshi | *20005001 ZGMF-X10A | 350 | 7.3 |
| 92 | `GVS_20_P08_0` | `VO_20_P08` | Mu La Flaga | ムウ・ラ・フラガ | Takehito Koyasu | *20008001 GAT-X105+AQM/E-YM1 | 541 | 15.5 |
| 93 | `GVS_20_P02_0` | `VO_20_P02` | Shani Andras | シャニ・アンドラス | Shunn | *20002001 GAT-X252 | 254 | 4.2 |
| 94 | `GVS_20_P10_0` | `VO_20_P10` | Clotho Buer | クロト・ブエル | Hiro Yuki | *20010001 GAT-X370 | 407 | 11.2 |
| 95 | `GVS_20_P03_0` | `VO_20_P03` | Rau Le Creuset | ラウ・ル・クルーゼ | Toshihiko Seki | *20003001 ZGMF-X13A | 265 | 8.9 |
| 96 | `GVS_20_P06_0` | `VO_20_P06` | Yzak Joule | イザーク・ジュール | Tomokazu Seki | *20006001 GAT-X102 | 383 | 9.3 |
| 97 | `GVS_20_P09_0` | `VO_20_P09` | Nicol Amalfi | ニコル・アマルフィ | Romi Park | *20009001 GAT-X207 | 421 | 11.0 |
| 98 | `GVS_20_P11_0` | `VO_20_P11` | Dearka Elsman | ディアッカ・エルスマン | Akira Sasanuma | *20011001 GAT-X103 | 433 | 11.4 |
| 99 | `GVS_21_P14_0` | `VO_21_P14` | Athrun Zala | アスラン・ザラ | Akira Ishida | *20012001 GAT-X303 | 725 | 24.8 |
| 100 | `GVS_23_P01_0` | `VO_23_P01` | Kinkedo Now | キンケドゥ・ナウ | Koji Tsujitani | *23001001 XM-X1 Kai | 348 | 9.6 |
| 101 | `GVS_23_P03_0` | `VO_23_P03` | Zabine Chareux | ザビーネ・シャル | Kiyoyuki Yanada | *23003001 XM-X2ex | 308 | 9.9 |
| 102 | `GVS_23_P04_0` | `VO_23_P04` | Tobia Aronnax | トビア・アロナクス | Kappei Yamaguchi | *23004001 XM-X3 | 460 | 16.3 |
| 103 | `GVS_23_P02_0` | `VO_23_P02` | Tobia Aronnax | トビア・アロナクス | Kappei Yamaguchi | *23002001 - | 406 | 12.1 |
| 104 | `GVS_23_P05_0` | `VO_23_P05` | Phonto Bow | フォント・ボー | Kaito Ishikawa | *23005001 EMS-TC02 | 411 | 14.9 |
| 105 | `GVS_26_P01_0` | `VO_26_P01` | Amuro Ray | アムロ・レイ | Toru Furuya | *26001001 RX-93-ν2 | 279 | 5.6 |
| 106 | `GVS_26_P02_0` | `VO_26_P02` | Char Aznable | シャア・アズナブル | Shuichi Ikeda | *26002001 MSN-04Ⅱ | 446 | 15.2 |
| 107 | `GVS_28_P01_0` | `VO_28_P01` | Heero Yuy | ヒイロ・ユイ | Hikaru Midorikawa | *28001001 XXXG-00W0 | 547 | 14.0 |
| 108 | `GVS_28_P08_0` | `VO_28_P08` | Heero Yuy | ヒイロ・ユイ | Hikaru Midorikawa | 28002001 OZ-13MS | 475 | 12.5 |
| 109 | `GVS_28_P04_0` | `VO_28_P04` | Duo Maxwell | デュオ・マックスウェル | Toshihiko Seki | 28001001 XXXG-00W0 | 482 | 17.4 |
| 110 | `GVS_28_P12_0` | `VO_28_P12` | Duo Maxwell | デュオ・マックスウェル | Toshihiko Seki | *28012001 XXXG-01D2 | 539 | 17.6 |
| 111 | `GVS_28_P05_0` | `VO_28_P05` | Trowa Barton | トロワ・バートン | Shigeru Nakahara | 28001001 XXXG-00W0 | 492 | 14.4 |
| 112 | `GVS_28_P11_0` | `VO_28_P11` | Trowa Barton | トロワ・バートン | Shigeru Nakahara | *28011001 XXXG-01H2 | 581 | 15.3 |
| 113 | `GVS_28_P03_0` | `VO_28_P03` | Quatre Raberba Winner | カトル・ラバーバ・ウィナー | Ai Orikasa | 28001001 XXXG-00W0 | 481 | 18.4 |
| 114 | `GVS_28_P10_0` | `VO_28_P10` | Quatre Raberba Winner | カトル・ラバーバ・ウィナー | Ai Orikasa | *28010001 XXXG-01SR2 | 522 | 18.3 |
| 115 | `GVS_28_P06_0` | `VO_28_P06` | Chang Wufei | 張五飛（チャン・ウーフェイ） | Ryuzou Ishino | 28001001 XXXG-00W0 | 521 | 17.0 |
| 116 | `GVS_28_P09_0` | `VO_28_P09` | Chang Wufei | 張五飛（チャン・ウーフェイ） | Ryuzou Ishino | *28009001 XXXG-01S2 | 495 | 16.8 |
| 117 | `GVS_28_P02_0` | `VO_28_P02` | Milliard Peacecraft | ミリアルド・ピースクラフト | Takehito Koyasu | *28002001 OZ-13MS | 475 | 19.8 |
| 118 | `GVS_28_P07_0` | `VO_28_P07` | Milliard Peacecraft | ミリアルド・ピースクラフト | Takehito Koyasu | 28001001 XXXG-00W0 | 478 | 17.1 |
| 119 | `GVS_28_P41_0` | `VO_28_P41` | Zechs Merquise | ゼクス・マーキス | Takehito Koyasu | *28014001 OZ-00MS | 436 | 16.0 |
| 120 | `GVS_28_P13_0` | `VO_28_P13` | Treize Khushrenada | トレーズ・クシュリナーダ | Ryotaro Okiayu | *28013001 OZ-00MS2 | 471 | 20.3 |
| 121 | `GVS_33_P01_0` | `VO_33_P01` | Flit Asuno | フリット・アスノ | Toshiyuki Toyonaga | *33001001 AGE-1 | 406 | 10.5 |
| 122 | `GVS_33_P02_0` | `VO_33_P02` | Asemu Asuno | アセム・アスノ | Takuya Eguchi | *33002001 AGE-2 | 508 | 14.1 |
| 123 | `GVS_33_P05_0` | `VO_33_P05` | Zeheart Galette | ゼハート・ガレット | Hiroshi Kamiya | *33005001 xvm-zgc | 475 | 14.4 |
| 124 | `GVS_33_P06_0` | `VO_33_P06` | Yurin Luciel | ユリン・ルシェル | Saori Hayami | *33006001 xvb-xd | 812 | 31.2 |
| 125 | `GVS_42_P01_0` | `VO_42_P01` | Bellri Zenam | ベルリ・ゼナム | Mark Ishii | *42001001 YG-111 | 437 | 13.0 |
| 126 | `GVS_42_P03_0` | `VO_42_P03` | Bellri Zenam | ベルリ・ゼナム | Mark Ishii | *42003001 YG-111 | 451 | 13.5 |
| 127 | `GVS_42_P41_0` | `VO_42_P41` | Raraiya Akuparl | ラライヤ・アクパール | Yukari Fukui | 42001001 YG-111 | 438 | 12.8 |
| 128 | `GVS_42_P02_0` | `VO_42_P02` | Mask | マスク | Takuya Sato | *42002001 CAMS-05 | 422 | 12.4 |
| 129 | `GVS_42_P04_0` | `VO_42_P04` | Aida Surugan | アイーダ・スルガン | Yu Shimamura | *42004001 MSAM-033 | 446 | 12.9 |
| 130 | `GVS_43_P01_0` | `VO_43_P01` | Mikazuki Augus | 三日月・オーガス | Kengo Kawanishi | *43001001 ASW-G-08 | 474 | 15.1 |
| 131 | `GVS_43_P03_0` | `VO_43_P03` | Akihiro Altland | 昭弘・アルトランド | Yasuaki Takumi | *43003001 ASW-G-11 | 391 | 9.7 |
| 132 | `GVS_43_P04_0` | `VO_43_P04` | Gaelio Bauduin | ガエリオ・ボードウィン | Masaya Matsukaze | *43004001 ASW-G-66 | 411 | 12.8 |
| 133 | `GVS_45_P41_0` | `VO_45_P41` | Travis Kirkland | トラヴィス・カークランド | Fuminori Komatsu | *45001001 RX-79[G] SW | 457 | 12.4 |
| 134 | `GVS_45_P46_0` | `VO_45_P46` | Fred Reber | フレッド・リーバー | Kenji Nojima | *45004001 RX-78XX<br>45005001 MS-08TX | 456 | 14.0 |
| 135 | `GVS_45_P43_0` | `VO_45_P43` | Chloe Croce | クロエ・クローチェ | Mamiko Noto | *45002001 RX-80PR | 379 | 12.0 |
| 136 | `GVS_45_P42_0` | `VO_45_P42` | Vincent Gleissner | ヴィンセント・グライスナー | Takahiro Sakurai | *45003001 MS-14BR | 423 | 10.7 |
| 137 | `GVS_45_P47_0` | `VO_45_P47` | Doug Schneid | ダグ・シュナイド | Hiroki Yasumoto | *45005001 MS-08TX | 433 | 14.9 |
| 138 | `GVS_46_P01_0` | `VO_46_P01` | Io Fleming | イオ・フレミング | Yuichi Nakamura | *46001001 FA-78 | 661 | 22.2 |
| 139 | `GVS_46_P03_0` | `VO_46_P03` | Io Fleming | イオ・フレミング | Yuichi Nakamura | *46003001 RX-78AL | 661 | 22.2 |
| 140 | `GVS_46_P02_0` | `VO_46_P02` | Daryl Lorenz | ダリル・ローレンツ | Ryohei Kimura | *46002001 MS-06R | 457 | 13.7 |
| 141 | `GVS_47_P41_0` | `VO_47_P41` | Master Pierce Rayer | マスター・ピース・レイヤー | Koichi Yamadera | *47001001 RGM-79SP | 436 | 11.6 |
| 142 | `GVS_48_P42_0` | `VO_48_P42` | Garret Schmitzer | ゲラート・シュマイザー | Unsho Ishizuka | *48002001 MS-05S | 435 | 14.0 |
| 143 | `GVS_48_P41_0` | `VO_48_P41` | Eiger | エイガー | Kazuya Nakai | *48001001 RX-78-6 | 373 | 10.2 |
| 144 | `GVS_49_P01_0` | `VO_49_P01` | Mikazuki Augus | 三日月・オーガス | Kengo Kawanishi | *49001001 ASW-G-08 | 405 | 11.9 |
| 145 | `GVS_51_P01_0` | `VO_51_P01` | Reiji | レイジ | Sachi Kokuryu | *51001001 GAT-X105B/FP | 480 | 15.4 |
| 146 | `GVS_52_P01_0` | `VO_52_P01` | Meijin Kawaguchi | メイジン・カワグチ | Takuya Sato | *52001001 BN-876β | 422 | 14.9 |
| 147 | `GVS_01_P51_0` | `VO_01_P51` | (no text for its label) | | Toru Furuya | *101002001 101gundam_002bygzam_001 | 253 | 9.8 |
| 148 | `GVS_80_P43_0` | `VO_80_P43` | Lalah Sune | ララァ・スン | | 601005001 601gundam_005elmeth_001 | 224 | 6.9 |
| 149 | `GVS_80_P04_0` | `VO_80_P04` | Dimitri | デミトリー | | 601001001 601gundam_001zkrelo_001<br>608002001<br>617001001 | 233 | 4.7 |
| 150 | `GVS_80_P14_0` | `VO_80_P14` | Dozle Zabi | ドズル・ザビ | | 601002001 601gundam_002bygzam_001 | 253 | 9.8 |
| 151 | `GVS_80_P44_0` | `VO_80_P44` | Four Murasame | フォウ・ムラサメ | | 602001001 602zgundm_001psygnd_001 | 257 | 8.7 |
| 152 | `GVS_80_P05_0` | `VO_80_P05` | Rosamia Badam | ロザミア・バダム | | 602002001 602zgundm_002psygn2_001 | 274 | 7.2 |
| 153 | `GVS_80_P49_0` | `VO_80_P49` | Ple-Two | プルツー | | 603001001 603zzgndm_001psygn2_001<br>603002001 603zzgndm_002quinmn_001 | 455 | 11.7 |
| 154 | `GVS_80_P11_0` | `VO_80_P11` | Aina Sahalin | アイナ・サハリン | | 608001001 608gndm08_001apsrs2_001 | 224 | 5.0 |
| 155 | `GVS_80_P46_0` | `VO_80_P46` | Poe Aijee | ポゥ・エイジ | | 610001001 610turnag_001wodom0_001 | 296 | 11.0 |
| 156 | `GVS_80_P16_0` | `VO_80_P16` | Kou Uraki | コウ・ウラキ | | 613001001 613gndmsm_001dendro_001 | 401 | 10.8 |
| 157 | `GVS_80_P09_0` | `VO_80_P09` | Lockon Stratos | ロックオン・ストラトス | | 614001001 614gndm00_001gnamtd_001 | 267 | 7.2 |
| 158 | `GVS_80_P42_0` | `VO_80_P42` | Alejandro Corner | アレハンドロ・コーナー | | 614002001 614gndm00_002alvtre_001 | 248 | 9.9 |
| 159 | `GVS_80_P15_0` | `VO_80_P15` | Loni Garvey | ロニ・ガーベイ | | 615001001 615gndmuc_001shmblo_001 | 227 | 6.8 |

The GVS sources of each slot (vot / memory bank / stream bank archives and the
stream file) come from the voice resource record; the P1 plan JSON lists them.
Example: `GVS_01_P01_0` = records 0, 1, 5, 30, 31, 152, 158, 159, 160, 162,
163; vot `06AA2A62`, memory bank `176F51AB`, stream bank `DB5F8AE8`, stream
`3ae59a48241f8af48289430d7d28049bf8216872.nus3audio`.

### C. Slots whose data is not in this dump (11)

| OB stem | GVS record | Pilot (EN) | Pilot (JA) | GVS units |
|---|---|---|---|---|
| `GVS_02_P07_0` | 27 | Reccoa Londe | レコア・ロンド | 2003001 PMX-000 |
| `GVS_02_P06_0` | 29 | Yazan Gable | ヤザン・ゲーブル | 2006001 RX-139 |
| `GVS_03_P07_0` | 38 | Iino Abbav | イーノ・アッパーブ | 3012001 MSZ-010 |
| `GVS_05_P04_0` | 45 | Uso Ewin | ウッソ・エヴィン | 5004001 LM312V04 |
| `GVS_15_P09_0` | 84 | Riddhe Marcenas | リディ・マーセナス | 15005001 RX-0 |
| `GVS_22_P05_0` | 109 | Canard Pars | カナード・パルス | 22005001 022astray_005hyperi_001 |
| `GVS_22_P04_0` | 110 | Prayer Reverie | プレア・レヴェリー | 22004001 022astray_004drednt_001 |
| `GVS_33_P03_0` | 134 | Kio Asuno | キオ・アスノ | 33003001 |
| `GVS_33_P07_0` | 136 | Zeheart Galette | ゼハート・ガレット | 33007001 |
| `GVS_33_P08_0` | 138 | Captain Ash | キャプテン・アッシュ | 33008001 |
| `GVS_45_P45_0` | 151 | Guy Helmuth | ギー・ヘルムート | 1001001 RX-78-2 |

### D. character_list rows to bind (135)

Rows `1_000_000_000 + GVS unit id` already in
`E:\XB\mod\012list\character_list\character_list.json`. "Default pilot" = the
GVS default pilot of the unit; "sole slot" = a boss unit only one slot names.

| entryId | characterName | OB stem | Rule | pilotPresentationHash | pilotNameShort | pilotNameFull |
|---|---|---|---|---|---|---|
| 1001001001 | Gundam | `GVS_01_P01_0` | default pilot | `0xD087B2D8` | アムロ | アムロ・レイ |
| 1001002001 | Char's Gelgoog | `GVS_01_P02_0` | default pilot | `0xD2C10C81` | シャア | シャア・アズナブル |
| 1001004001 | Zeong | `GVS_01_P04_0` | default pilot | `0xD64C7033` | シャア | シャア・アズナブル |
| 1001005001 | Gyan | `GVS_01_P05_0` | default pilot | `0xD78E1A04` | マ・クベ | マ・クベ |
| 1001007001 | Doan's Zaku II | `GVS_01_P07_0` | default pilot | `0xD40ACE6A` | ドアン | ククルス・ドアン |
| 1001008001 | Char's Zaku II | `GVS_01_P08_0` | default pilot | `0xDF568957` | シャア | シャア・アズナブル |
| 1001014001 | Gouf Custom | `GVS_01_P41_0` | default pilot | `0x5FE5258F` | ラル | ランバ・ラル |
| 1001015001 | Guncannon | `GVS_01_P42_0` | default pilot | `0x5DA39BD6` | カイ | カイ・シデン |
| 1001016001 | Guntank | `GVS_01_P43_0` | default pilot | `0x5C61F1E1` | ハヤト | ハヤト・コバヤシ |
| 1001017001 | Dom | `GVS_01_P46_0` | default pilot | `0x5AAA330A` | ガイア | ガイア |
| 1002001001 | Zeta Gundam | `GVS_02_P01_0` | default pilot | `0xE16FA845` | カミーユ | カミーユ・ビダン |
| 1002002001 | Hyaku-Shiki | `GVS_02_P02_0` | default pilot | `0xE329161C` | クワトロ | クワトロ・バジーナ |
| 1002003001 | Messala | `GVS_02_P03_0` | default pilot | `0xE2EB7C2B` | シロッコ | パプテマス・シロッコ |
| 1002004001 | THE.0 | `GVS_02_P04_0` | default pilot | `0xE7A46AAE` | シロッコ | パプテマス・シロッコ |
| 1002005001 | Gundam MK-II | `GVS_02_P05_0` | default pilot | `0xE6660099` | エマ | エマ・シーン |
| 1002009001 | Gundam mk-II (Black) | `GVS_02_P09_0` | default pilot | `0xEF7CF9FD` | カミーユ | カミーユ・ビダン |
| 1002011001 | Rick Dias | `GVS_02_P46_0` | default pilot | `0x6B422997` | アポリー | アポリー・ベイ |
| 1002012001 | Methuss | `GVS_02_P41_0` | default pilot | `0x6E0D3F12` | ファ | ファ・ユイリィ |
| 1002013001 | Marasai | `GVS_02_P10_0` | default pilot | `0x5811A517` | ジェリド | ジェリド・メサ |
| 1002014001 | Gabthley | `GVS_02_P45_0` | default pilot | `0x690497CE` | マウアー | マウアー・ファラオ |
| 1002015001 | Hizack | `GVS_02_P47_0` | default pilot | `0x6A8043A0` | サラ | サラ・ザビアロフ |
| 1002016001 | Baund Doc | `GVS_02_P16_0` | default pilot | `0x5C9CD9A5` | ジェリド | ジェリド・メサ |
| 1002017001 | Nemo | `GVS_02_P41_0` | default pilot | `0x6E0D3F12` | ファ | ファ・ユイリィ |
| 1003001001 | Full Armor ZZ Gundam | `GVS_03_P01_0` | default pilot | `0x4718A3F1` | ジュドー | ジュドー・アーシタ |
| 1003002001 | Qubeley MK-II | `GVS_03_P41_0` | default pilot | `0xC87A34A6` | プルツー | プルツー |
| 1003003001 | Qubeley | `GVS_03_P03_0` | default pilot | `0x449C779F` | ハマーン | ハマーン・カーン |
| 1003012001 | ZZ Gundam | `GVS_03_P12_0` | default pilot | `0xFDE27ACD` | ジュドー | ジュドー・アーシタ |
| 1004001001 | Gundam F91 | `GVS_04_P01_0` | default pilot | `0x82BF9D7F` | シーブック | シーブック・アノー |
| 1004002001 | Berga-Giros | `GVS_04_P02_0` | default pilot | `0x80F92326` | ザビーネ | ザビーネ・シャル |
| 1004004001 | Vigna-Ghina | `GVS_04_P41_0` | default pilot | `0x0DDD0A28` | セシリー | セシリー・フェアチャイルド |
| 1005001001 | V2 Gundam | `GVS_05_P01_0` | default pilot | `0x24C896CB` | ウッソ | ウッソ・エヴィン |
| 1005002001 | Gun EZ | `GVS_05_P02_0` | default pilot | `0x268E2892` | ジュンコ | ジュンコ・ジェンコ |
| 1005003001 | Gottrlatan | `GVS_05_P03_0` | default pilot | `0x274C42A5` | カテジナ | カテジナ・ルース |
| 1008001001 | Gundam Ez8 | `GVS_08_P01_0` | default pilot | `0x451FF70B` | シロー | シロー・アマダ |
| 1008002001 | Gouf Custom | `GVS_08_P02_0` | default pilot | `0x47594952` | ノリス | ノリス・パッカード |
| 1008003001 | Gundam Ground Type | `GVS_08_P03_0` | default pilot | `0x469B2365` | シロー | シロー・アマダ |
| 1010001001 | Turn A | `GVS_10_P01_0` | default pilot | `0xBA5AB9F2` | ロラン | ロラン・セアック |
| 1010002001 | Turn X | `GVS_10_P02_0` | default pilot | `0xB81C07AB` | ギンガナム | ギム・ギンガナム |
| 1010003001 | Gold SUMO | `GVS_10_P03_0` | default pilot | `0xB9DE6D9C` | ハリー | ハリー・オード |
| 1010004001 | Kapool | `GVS_10_P04_0` | default pilot | `0xBC917B19` | ソシエ | ソシエ・ハイム |
| 1010005001 | Corin's Kapool | `GVS_10_P41_0` | default pilot | `0x35382EA5` | コレン | コレン・ナンダー |
| 1010006001 | Silver SUMO | `GVS_10_P06_0` | default pilot | `0xBF15AF77` | ポゥ | ポゥ・エイジ |
| 1013001001 | Gundam GP01Fb | `GVS_13_P01_0` | default pilot | `0x8BB2A36F` | コウ | コウ・ウラキ |
| 1013002001 | Gundam GP02 | `GVS_13_P02_0` | default pilot | `0x89F41D36` | ガトー | アナベル・ガトー |
| 1013004001 | Gundam GP03S | `GVS_13_P04_0` | default pilot | `0x8D796184` | コウ | コウ・ウラキ |
| 1013006001 | GM Cannon II | `GVS_13_P42_0` | default pilot | `0x06968A61` | キース | チャック・キース |
| 1013007001 | GM Custom | `GVS_13_P41_0` | default pilot | `0x04D03438` | バニング | サウス・バニング |
| 1014001001 | Gundam Exia | `GVS_14_P01_0` | default pilot | `0x4E159DE1` | 刹那 | 刹那・Ｆ・セイエイ |
| 1014006001 | Gundam Dynames | `GVS_14_P06_0` | default pilot | `0x4B5A8B64` | ロックオン | ロックオン・ストラトス |
| 1014008001 | Gundam Throne Drei | `GVS_14_P08_0` | default pilot | `0x41C4A66E` | ネーナ | ネーナ・トリニティ |
| 1014014001 | Tieren Taozi | `GVS_14_P14_0` | default pilot | `0xF062386F` | ソーマ | ソーマ・ピーリス |
| 1014017001 | Gundam Kyrios | `GVS_14_P43_0` | default pilot | `0xC2F3DED8` | アレルヤ | アレルヤ・ハプティズム |
| 1014018001 | Gundam Virtue | `GVS_14_P15_0` | default pilot | `0xF1A05258` | ティエリア | ティエリア・アーデ |
| 1014019001 | Gundam Throne Eins | `GVS_14_P41_0` | default pilot | `0xC1770AB6` | ヨハン | ヨハン・トリニティ |
| 1014020001 | Gundam Throne Zwei | `GVS_14_P42_0` | default pilot | `0xC331B4EF` | ミハエル | ミハエル・トリニティ |
| 1014021001 | Graham's Union Flag Custom | `GVS_14_P44_0` | default pilot | `0xC7BCC85D` | グラハム | グラハム・エーカー |
| 1014023001 | GN-X | `GVS_14_P45_0` | default pilot | `0xC67EA26A` | セルゲイ | セルゲイ・スミルノフ |
| 1014024001 | Alvaaron | `GVS_14_P50_0` | default pilot | `0x780907E4` | アレハンドロ | アレハンドロ・コーナー |
| 1015001001 | Unicorn Gundam | `GVS_15_P01_0` | default pilot | `0xE8629655` | バナージ | バナージ・リンクス |
| 1015002001 | Kshatriya | `GVS_15_P02_0` | default pilot | `0xEA24280C` | マリーダ | マリーダ・クルス |
| 1015003001 | Sinanju | `GVS_15_P03_0` | default pilot | `0xEBE6423B` | フロンタル | フル・フロンタル |
| 1015004001 | Delta Plus | `GVS_15_P04_0` | default pilot | `0xEEA954BE` | リディ | リディ・マーセナス |
| 1015005001 | Banshee | `GVS_15_P05_0` | default pilot | `0xEF6B3E89` | マリーダ | マリーダ・クルス |
| 1015010001 | GVS GUNDAM | `GVS_15_P41_0` | default pilot | `0x67000102` | ナイジェル | ナイジェル・ギャレット |
| 1015011001 | ReZEL | `GVS_15_P04_0` | default pilot | `0xEEA954BE` | リディ | リディ・マーセナス |
| 1017001001 | Nu Gundam | `GVS_17_P01_0` | default pilot | `0x7FFD877C` | アムロ | アムロ・レイ |
| 1017002001 | Sazabi | `GVS_17_P02_0` | default pilot | `0x7DBB3925` | シャア | シャア・アズナブル |
| 1017003001 | Re-GZ | `GVS_17_P42_0` | default pilot | `0xF2D9AE72` | ケーラ | ケーラ・スゥ |
| 1017004001 | Jagd Doga | `GVS_17_P04_0` | default pilot | `0x79364597` | ギュネイ | ギュネイ・ガス |
| 1018001001 | Burning Gundam | `GVS_18_P01_0` | default pilot | `0x89B5F795` | ドモン | ドモン・カッシュ |
| 1018003001 | Master Gundam | `GVS_18_P03_0` | default pilot | `0x8A3123FB` | 東方不敗 | 東方不敗マスター・アジア |
| 1020001001 | Strike Gundam | `GVS_20_P01_0` | default pilot | `0x34D5BE11` | キラ | キラ・ヤマト |
| 1020002001 | Forbidden Gundam | `GVS_20_P02_0` | default pilot | `0x36930048` | シャニ | シャニ・アンドラス |
| 1020003001 | Providence Gundam | `GVS_20_P03_0` | default pilot | `0x37516A7F` | ラウ | ラウ・ル・クルーゼ |
| 1020005001 | Freedom Gundam | `GVS_20_P05_0` | default pilot | `0x33DC16CD` | キラ | キラ・ヤマト |
| 1020006001 | Duel Gundam Assault Shroud | `GVS_20_P06_0` | default pilot | `0x319AA894` | イザーク | イザーク・ジュール |
| 1020008001 | Aegis Gundam | `GVS_20_P08_0` | default pilot | `0x3B04859E` | ムウ | ムウ・ラ・フラガ |
| 1020009001 | Blitz Gundam | `GVS_20_P09_0` | default pilot | `0x3AC6EFA9` | ニコル | ニコル・アマルフィ |
| 1020010001 | Raider Gundam | `GVS_20_P10_0` | default pilot | `0x8DABB343` | クロト | クロト・ブエル |
| 1020011001 | Buster Gundam | `GVS_20_P11_0` | default pilot | `0x8C69D974` | ディアッカ | ディアッカ・エルスマン |
| 1020012001 | Aegis Gundam | `GVS_21_P14_0` | default pilot | `0x2CD5102B` | アスラン | アスラン・ザラ |
| 1023001001 | Crossbone Gundam X1 Kai | `GVS_23_P01_0` | default pilot | `0x053DA48C` | キンケドゥ | キンケドゥ・ナウ |
| 1023002001 | X1 Full Cloth | `GVS_23_P02_0` | default pilot | `0x077B1AD5` | トビア | トビア・アロナクス |
| 1023003001 | Crossbone Gundam X2 Kai | `GVS_23_P03_0` | default pilot | `0x06B970E2` | ザビーネ | ザビーネ・シャル |
| 1023004001 | Crossbone Gundam X3 | `GVS_23_P04_0` | default pilot | `0x03F66667` | トビア | トビア・アロナクス |
| 1023005001 | Phantom Gundam | `GVS_23_P05_0` | default pilot | `0x02340C50` | フォント | フォント・ボー |
| 1026001001 | Hi-NuGundam | `GVS_26_P01_0` | default pilot | `0x57058B2B` | アムロ | アムロ・レイ |
| 1026002001 | Nightingale | `GVS_26_P02_0` | default pilot | `0x55433572` | シャア | シャア・アズナブル |
| 1028001001 | Wing Gundam Zero | `GVS_28_P01_0` | default pilot | `0x073AF076` | ヒイロ | ヒイロ・ユイ |
| 1028002001 | Gundam Epyon | `GVS_28_P02_0` | default pilot | `0x057C4E2F` | ミリアルド | ミリアルド・ピースクラフト |
| 1028009001 | Altron Gundam | `GVS_28_P09_0` | default pilot | `0x0929A1CE` | 五飛 | 張五飛（チャン・ウーフェイ） |
| 1028010001 | Gundam Sandrock Custom | `GVS_28_P10_0` | default pilot | `0xBE44FD24` | カトル | カトル・ラバーバ・ウィナー |
| 1028011001 | Gundam Heavyarms Custom | `GVS_28_P11_0` | default pilot | `0xBF869713` | トロワ | トロワ・バートン |
| 1028012001 | Gundam Deathscythe H | `GVS_28_P12_0` | default pilot | `0xBDC0294A` | デュオ | デュオ・マックスウェル |
| 1028013001 | Tallgeese II | `GVS_28_P13_0` | default pilot | `0xBC02437D` | トレーズ | トレーズ・クシュリナーダ |
| 1028014001 | Tallgeese | `GVS_28_P41_0` | default pilot | `0x88586721` | ゼクス | ゼクス・マーキス |
| 1033001001 | Gundam AGE-1 | `GVS_33_P01_0` | default pilot | `0xC997A412` | フリット | フリット・アスノ |
| 1033002001 | Gundam AGE-2 | `GVS_33_P02_0` | default pilot | `0xCBD11A4B` | アセム | アセム・アスノ |
| 1033005001 | Zeydra | `GVS_33_P05_0` | default pilot | `0xCE9E0CCE` | ゼハート | ゼハート・ガレット |
| 1033006001 | Farsia | `GVS_33_P06_0` | default pilot | `0xCCD8B297` | ユリン | ユリン・ルシェル |
| 1042001001 | G-Self | `GVS_42_P01_0` | default pilot | `0x6525A6BF` | ベルリ | ベルリ・ゼナム |
| 1042002001 | Mark's Mark Knife | `GVS_42_P02_0` | default pilot | `0x676318E6` | マスク | マスク |
| 1042003001 | G-Self（Perfect Park) | `GVS_42_P03_0` | default pilot | `0x66A172D1` | ベルリ | ベルリ・ゼナム |
| 1042004001 | G-Arcane (Full Dress) | `GVS_42_P04_0` | default pilot | `0x63EE6454` | アイーダ | アイーダ・スルガン |
| 1043001001 | Gundam Barbatos | `GVS_43_P01_0` | default pilot | `0xC352AD0B` | 三日月 | 三日月・オーガス |
| 1043003001 | Gundam Gusion Rebake | `GVS_43_P03_0` | default pilot | `0xC0D67965` | 昭弘 | 昭弘・アルトランド |
| 1043004001 | Gundam Kimaris Trooper | `GVS_43_P04_0` | default pilot | `0xC5996FE0` | ガエリオ | ガエリオ・ボードウィン |
| 1045001001 | Slave Wraith | `GVS_45_P41_0` | default pilot | `0x2FE00F66` | トラヴィス | トラヴィス・カークランド |
| 1045002001 | Pale Rider (Ground) | `GVS_45_P43_0` | default pilot | `0x2C64DB08` | クロエ | クロエ・クローチェ |
| 1045003001 | Vicent's Gelgoog | `GVS_45_P42_0` | default pilot | `0x2DA6B13F` | ヴィンセント | ヴィンセント・グライスナー |
| 1045004001 | Fred's Pixy | `GVS_45_P46_0` | default pilot | `0x2AAF19E3` | フレッド | フレッド・リーバー |
| 1045005001 | Schneid's Efreet | `GVS_45_P47_0` | default pilot | `0x2B6D73D4` | ダグ | ダグ・シュナイド |
| 1046001001 | Full Armor  Gundam | `GVS_46_P01_0` | default pilot | `0x916A82AC` | イオ | イオ・フレミング |
| 1046002001 | Psycho Zaku | `GVS_46_P02_0` | default pilot | `0x932C3CF5` | ダリル | ダリル・ローレンツ |
| 1046003001 | Atlas Gundam | `GVS_46_P03_0` | default pilot | `0x92EE56C2` | イオ | イオ・フレミング |
| 1047001001 | GM Sniper ll (White Dingo) | `GVS_47_P41_0` | default pilot | `0xB87F1E4F` | レイヤー | マスター・ピース・レイヤー |
| 1048001001 | Mudrock | `GVS_48_P41_0` | default pilot | `0x4E376EA6` | エイガー | エイガー |
| 1048002001 | Garret Schmitzer's Zaku I | `GVS_48_P42_0` | default pilot | `0x4C71D0FF` | ゲラート | ゲラート・シュマイザー |
| 1049001001 | Gundam Barbatos Lupus | `GVS_49_P01_0` | default pilot | `0x6722F245` | 三日月 | 三日月・オーガス |
| 1051001001 | Build Strike Gundam | `GVS_51_P01_0` | default pilot | `0x9867BCBC` | レイジ | レイジ |
| 1052001001 | Hot Scramble Gundam | `GVS_52_P01_0` | default pilot | `0xA98FA621` | メイジン | メイジン・カワグチ |
| 1101002001 | Big-Zam(user) | `GVS_01_P51_0` | default pilot | `0xE75942EA` | (kept) | (kept) |
| 1601001001 | Zakrello | `GVS_80_P04_0` | sole slot | `0xA3DE6032` | デミトリー | デミトリー |
| 1601002001 | Big-Zam | `GVS_80_P14_0` | sole slot | `0x1B620757` | ドズル | ドズル・ザビ |
| 1601005001 | Elmeth | `GVS_80_P43_0` | sole slot | `0x29F3E1E0` | ララァ | ララァ・スン |
| 1602001001 | Psyco Gundam Four | `GVS_80_P44_0` | sole slot | `0x2CBCF765` | フォウ | フォウ・ムラサメ |
| 1602002001 | Psyco Gundam MK-II Rosamia | `GVS_80_P05_0` | sole slot | `0xA21C0A05` | ロザミア | ロザミア・バダム |
| 1603001001 | Psyco Gundam MK-II Ple-Two | `GVS_80_P49_0` | sole slot | `0x24646436` | プルツー | プルツー |
| 1603002001 | Quin Mantha | `GVS_80_P49_0` | sole slot | `0x24646436` | プルツー | プルツー |
| 1608001001 | Apsaras II | `GVS_80_P11_0` | sole slot | `0x1DA9C5BC` | アイナ | アイナ・サハリン |
| 1610001001 | Wadom | `GVS_80_P46_0` | sole slot | `0x2F38230B` | ポゥ | ポゥ・エイジ |
| 1613001001 | Gundam GP03 Dendrobium | `GVS_80_P16_0` | sole slot | `0x18E6D339` | コウ | コウ・ウラキ |
| 1614001001 | GN Armor Type-D | `GVS_80_P09_0` | sole slot | `0xAB06F361` | ロックオン | ロックオン・ストラトス |
| 1614002001 | Alvatore | `GVS_80_P42_0` | sole slot | `0x28318BD7` | アレハンドロ | アレハンドロ・コーナー |
| 1615001001 | Shamblo | `GVS_80_P15_0` | sole slot | `0x1AA06D60` | ロニ | ロニ・ガーベイ |

### E. GVS port rows left without a voice (110)

108 rows are units that no GVS voice record names (zako and support units;
GVS gives them no pilot voice): 1601003001, 1601006001, 1701001001,
1701002001, 1701003001, 1701004001, 1701005001, 1701006001, 1701009001,
1701011001, 1701012001, 1701013001, 1702001001, 1702002001, 1702003001,
1702004001, 1703001001, 1703002001, 1704001001, 1704002001, 1704003001,
1704004001, 1705003001, 1705004001, 1705005001, 1705006001, 1705007001,
1705008001, 1705009001, 1705010001, 1708001001, 1708004001, 1710001001,
1710002001, 1710003001, 1710004001, 1713001001, 1713002001, 1713003001,
1713004001, 1713005001, 1714001001, 1714003001, 1714004001, 1714005001,
1714006001, 1715001001, 1715002001, 1715004001, 1715006001, 1715008001,
1715009001, 1715010001, 1717001001, 1717002001, 1717003001, 1720001001,
1720002001, 1720004001, 1720005001, 1720006001, 1720007001, 1720008001,
1720009001, 1720010001, 1723001001, 1723002001, 1726001001, 1728002001,
1728003001, 1728004001, 1728007001, 1728008001, 1733001001, 1733002001,
1733003001, 1733004001, 1733005001, 1733006001, 1733007001, 1733009001,
1733010001, 1733011001, 1733012001, 1733013001, 1733014001, 1733015001,
1742001001, 1742002001, 1742003001, 1742004001, 1743001001, 1743002001,
1743003001, 1743004001, 1743005001, 1743006001, 1743007001, 1743008001,
1743009001, 1745002001, 1745003001, 1746001001, 1746002001, 1746003001,
1746004001, 1746005001, 1746006001.

| entryId | characterName | GVS package | Why |
|---|---|---|---|
| 1022004001 | GVS GUNDAM | 022astray_004drednt_001 | voice data not in this dump (table C) |
| 1022005001 | GVS GUNDAM | 022astray_005hyperi_001 | voice data not in this dump (table C) |
