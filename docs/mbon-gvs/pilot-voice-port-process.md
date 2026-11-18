# GVS pilot voice port: development log

How the plan in [pilot-voice-port.md](pilot-voice-port.md) was implemented,
what was run on 2026-10-17, and where every file of the port lives. GVS
findings are kjjkjjzyayufqza's own results for EXVS Mod Project, built on this
repository's VS2 / Over Boost research.

## Status (2026-10-17)

**Done and tested in game.** The user played the deployed port and found no
problem.

- 159 GVS voice slots run in Over Boost under `GVS_SS_Pnn_0` stems: 69,199
  tracks converted to BNSF / IS14 (0 failed), vot / `KPKP` / bank packs built,
  vrtbl and `raw_path_id` +159 rows each, voice category groups extended, 135
  `character_list` rows bound (`.bin` and `.json`).
- In the game: 159 streams in
  `E:\OBHK0.3_v27\data\x64\091waveform\voice\pilot\gvs_SS\`, 321 packs in
  `E:\OBHK0.3_v27\data\x64\mod`.
- Source of every later change: `E:\XB\mod` (plan, staging, built packs,
  tables, backups; [section 6](#6-changing-the-port-later)).
- Left out on purpose or by data: 11 slots whose data is DLC (not in the dump);
  7 dialogues whose voice condition names one of them; 5 own cues in 3 slots
  that GVS points at a sibling slot's track (kept as GVS ships them).
- Code is not committed yet.

## 1. Code

### TAURI: GVS crate (`src-tauri/crates/gvs`)

| File | What |
|---|---|
| `src/text.rs` | NTXL text: the eboot `sub_577720` cipher (magic fix-up, byte inversion of `4..16`, LCG stream from `0x10`), the CRC16 index lookup, UTF-16LE values. `read_text_table` gives `key -> text` for one language member (0 Japanese, 1 English, 8 Traditional Chinese HK). |
| `src/voice.rs` | `090sound` member 4 voice resource table (`version 2`, 84-byte records), byte-exact writer, the category group reader of members 5 / 7, `stream_path_id` / `voice_key_for_stream`. |
| `src/schema.rs` | `voice_slots` (member 2) is a per-unit sound table, retitled; the id stays because the GVS tab list uses it. |

### TAURI: OB format modules (`src-tauri/src/format`)

| File | Change |
|---|---|
| `raw_path_id.rs` | `parse_voice_stem` takes `GVS_dd_Pdd_d` as a second form; the stream source folder of a GVS stem is `gvs_SS`. |
| `pilot_voice_resource.rs` | The vrtbl stem map also holds every `GVS_00..99_P00..99_0..9` stem, so a vrtbl save keeps the GVS rows' names (the writer drops rows whose stem it cannot name). |
| `pilot_voice_build.rs` | `load_bank_base`, `write_voice_packs` (vot + a given `KPKP` + bank), `bank_package_for_stem`. |
| `voice_order_table.rs` | `parse_legacy_bytes`: GVS `version 0 / 1` vot without a deferred table, accepted only when the OB writer lays it out byte for byte. |
| `voice_category_table.rs` (new) | Character / pilot / condition `.vctbl` codec. Payload order is kept (OB's pilot table is in file order, not key order); new groups go into the sorted index, new payloads at the end. |
| `character_id_preview.rs` | `character_model_hashes` for the unit shell comparison. |

### TAURI: adapter (`src-tauri/src/gvs/voice_port/`)

The only code that reads GVS data and writes OB data (ADR 0010).

| File | Step |
|---|---|
| `mod.rs` | Manifest types (`gvs_voice_port.json`), folder layout under `<mod>\gvs_voice\`. |
| `inventory.rs` | **plan** and **stage**. |
| `convert_audio.rs` | **convert**: runs the Audio Editor CLI and checks every slot got a BNSF file. |
| `convert.rs` | GVS vot -> OB vot, `KPKP` check, category groups. |
| `build.rs` | **build**: every OB file, in memory first, then written. |
| `deploy.rs` | **deploy**: streams into the game folder, repack into the mod output folder, backups. |
| `cli.rs`, `src/bin/gvs_tool.rs` | `gvs_tool voice-port plan|stage|convert|build|deploy`. |
| `commands.rs` | Tauri commands for the panel (`gvs_voice_port_*`). |

### Frontend

| File | What |
|---|---|
| `src/games/gvs/voicePort.ts` | Command bindings, types, filters and formatting. |
| `src/games/gvs/editors/GvsVoicePortTab.tsx` | GVS workspace -> Sound -> **Voice port**: five path inputs (each keeps its last path in `settings.json`), the five steps, slot table with enable switches, DLC-missing list, character_list bindings, build report. |
| `src/page/TestEditor/components/sound-table/soundChainModel.ts` | GVS stems in the stem grammar and `pilotVoiceSourceForStem`. |

### EXVS2-Audio-Editor (`E:\research\EXVS2-Audio-Editor`)

| File | What |
|---|---|
| `src/ui/main_area/bnsf_convert.rs` | `encode_payloads_to_bnsf` (one vgmstream batch decode + one IS14 encoder run per core), shared by the More menu and `convert_nus3audio_file`. |
| `src/bnsf_batch.rs` | `--convert-bnsf-dir <in> <out> [--overwrite]`: folder walk, one file at a time, `.partial` + rename, JSON line per file. |
| `src/main.rs`, `README.md` | The flag and its documentation. |

## 2. Decisions made while building

- **Build and deploy are separate.** Build writes only `E:\XB\mod`; deploy
  copies the streams to the game and repacks. A rebuild after an edit never
  touches the game folder, and the mod folder stays the source of every later
  change.
- **Kind-3 conditions are kept.** The 12 GVS condition category records are
  byte-identical to OB's, so the condition record did not need decoding (task
  O6).
- **Situations are duplicated per OB row.** A GVS unit condition becomes one
  situation per OB row of that unit: the GVS port row (`1_000_000_000 + unit`)
  and the OB row with the same id when both games use the same unit shell
  (compared through `character_id_table` model hashes).
- **Partner lines need a ported partner.** A dialogue whose partner speaks a
  line keeps only the port rows as partner condition, because the line's cue
  is in the partner's GVS bank.
- **Unported voices drop the dialogue.** A dialogue whose kind-5 voice
  condition names a voice that no enabled slot ports cannot pass in OB and is
  left out (counted in the report).
- **The editor needs its `tools` folder.** vgmstream is resolved from the
  working folder, so the convert step runs the editor in its own folder and
  checks `tools\vgmstream-cli.exe` and `tools\encode.exe` first.
- **Deploy checks before it writes.** Every BNSF file and every structure
  JSON must exist before the first copy; packs it replaces in the mod output
  folder are copied once to `gvs_voice\deploy_backup\`.
- **Packer.** Deploy uses `repack_fhm2d_from_structure`, the same packer as
  the Test Editor Repack command.

## 3. Problems found and fixed

| Problem | Fix |
|---|---|
| The GVS stem regex in the frontend did not exist, so GVS stream keys showed as unknown. | `VOICE_STEM` covers both grammars; Rust and TypeScript agree (tests on both sides). |
| `pilotVoiceSourceForStem` built `vo__01_` for a GVS stem. | Folder chosen by prefix (`gvs_SS` / `vo_dddd`). |
| `nus3audio::Nus3audioFile::open` panics on a bad file. | The CLI reads through `try_from_bytes` and reports the file. |
| The editor's PERF line went to stdout and broke the JSON line stream. | It goes to stderr. |
| Editor events carried `\\?\` paths (canonical roots). | Events use the folders as given. |
| `cargo test --lib` does not compile because of unrelated tests in `effect_folder.rs` / `fhm2d.rs`. | The adapter tests are integration tests (`tests/gvs_voice_port_test.rs`); `ConvertContext::from_parts` makes them possible. |
| Deploy copied streams before it knew the build existed. | Inputs checked first. |

## 4. Tests

| Test | Covers |
|---|---|
| `crates/gvs` unit tests (19) | NTXL round trip and rejection, voice table round trip, stream key reversal; env-gated real-file checks. |
| `tests/voice_category_table_format_test.rs` | Handmade table round trip, group / value insert, trailing bytes; `OB_VCTBL_DIR` rebuilds the three OB tables byte for byte (passed on `E:\XB\mod\090sound\090sound`). |
| `tests/voice_order_table_format_test.rs` | Legacy vot read and rebuild, rejection; `GVS_VOT_DIR` reads every GVS vot (passed on all 159). |
| `tests/raw_path_id_format_test.rs`, `tests/pilot_voice_resource_format_test.rs` | GVS stem grammar, stream source, stem map. |
| `tests/gvs_voice_port_test.rs` | Condition mapping, partner rule, dropped dialogue, unresolved cue report, `KPKP` check. |
| Audio Editor `bnsf_batch` / `bnsf_convert` tests | Folder tree convert, existing outputs kept, nested folders rejected, flag parsing, file convert equals the track encoder byte for byte. |
| `src/games/gvs/voicePort.test.ts`, `soundChainModel.test.ts` | Slot filter, convert progress, review list, formatting; GVS stems in the Test Editor model. |

Gates: `cargo check --lib --bins` with no warnings; the stamp check reports no
new notice problems; `tsc` shows no error in the new files (the ten it reports
are in unrelated files).

A two-slot trial (`GVS_01_P01_0`, `GVS_01_P02_0`) was built and deployed into
scratch folders first. Every repacked file extracted with `fhm2d_tool extract` was
byte-identical to the workspace file it came from: vot, `KPKP`, bank, vrtbl,
the three vctbl, `raw_path_id_release.vgsht1` and `character_list.bin`.

## 5. Run on 2026-10-17

Inputs: GVS dump `E:\shadps4\PKG\GundamV`, mod folder `E:\XB\mod`, game data
`E:\OBHK0.3_v27\data\x64`, editor
`E:\research\EXVS2-Audio-Editor\target\debug\exvs2_audio_editor.exe`. Every
step ran through `gvs_tool voice-port` (debug build).

| Step | Result | Time |
|---|---|---|
| plan | 159 slots, 11 not in the dump, 69,199 tracks, 2,041,118,972 bytes AT9, 135 character_list rows to bind, 110 rows without a voice | seconds |
| stage | 159 streams and 159 vot packs copied into `E:\XB\mod\gvs_voice` | 1.6 s |
| convert | 159 / 159 files, 0 failed; BNSF total 1,523,140,736 bytes (0.746 of the AT9 size) | 2,755 s (25 tracks/s) |
| build | 159 slots, 321 structure JSONs | 3.9 s |
| deploy | 159 streams into 28 `gvs_SS` folders, 321 packs into `data\x64\mod`, 3 replaced packs backed up | 1.3 s |

Build report totals (`E:\XB\mod\gvs_voice\gvs_voice_port_report.json`):

| What | Count |
|---|---|
| Situations | 23,581 in GVS -> 24,459 in OB (one per OB row of a unit condition), 0 dropped |
| Dialogues | 12,376 -> 15,508, 7 dropped (`GVS_15_P01_0` 1, `GVS_46_P03_0` 1, `GVS_48_P42_0` 5: their voice condition names a voice that is not in this dump) |
| Cue references | 56,956, of them 1,170 partner lines |
| `KPKP` rows | 6,779; 229 name a cue the slot's bank does not have (the game never asks for them) |
| vrtbl | +159 rows |
| raw_path_id | +159 rows (468 in all) |
| Pilot voice groups | 193 groups, +536 values |
| Character voice groups | 26 groups, +198 values |
| character_list | 135 rows bound in `character_list.bin` and `character_list.json` |

Own cues that are not in the slot's bank, all of them a track of a sibling
slot of the same series (GVS ships the vot that way; the port keeps it):

| Slot | Cue id | Track | Bank that has it |
|---|---|---|---|
| `GVS_18_P03_0` | `0x1CA44FD5` | `vo_18_p01_lock_las2_b_s_01` | `GVS_18_P01_0` |
| `GVS_23_P01_0` | `0x9CEF2C6C` | `vo_23_p04_lock_s_01` | `GVS_23_P04_0` |
| `GVS_28_P07_0` | `0x39960C3F` | `vo_28_p06_destroy2_b_s_01` | `GVS_28_P06_0` |
| `GVS_28_P07_0` | `0x43CD0A92` | `vo_28_p06_lock_las_a_s_01` | `GVS_28_P06_0` |
| `GVS_28_P07_0` | `0x8B6F7C8C` | `vo_28_p06_lock_las2_b_s_01` | `GVS_28_P06_0` |

Checks after deploy:

- All 159 streams exist under `E:\OBHK0.3_v27\data\x64\091waveform\voice\pilot\gvs_SS\`
  with the size of their BNSF file (sample SHA-1 equal); all 318 voice packs
  exist in `data\x64\mod`, none of them was there before.
- The deployed `0x8C428AF2`, `0x264D1CA7`, `0xDFD38C70` and three sample slots
  (`GVS_01_P01_0`, `GVS_15_P43_0`, `GVS_80_P15_0`) extract byte-identical to
  the workspace files.
- `raw_path_id`: `STREAMPATH_ST_GVS_01_P01_0` has hash `0xBDD7439F` and source
  `091waveform/voice/pilot/gvs_01/GVS_01_P01_0_01_ST_01.nus3audio`;
  character_list row `1001001001` has voice key `0xD087B2D8` (`GVS_01_P01_0`),
  `アムロ` / `アムロ・レイ`.
- The repack prints "missing legacy field(s) [unk2_1, unk4]" for
  `012list\character_list_structure.json`: that structure in the mod folder is
  in the older layout and the packer writes 0 for them, as the Test Editor
  Repack does.

In-game test (2026-10-17): the user played the deployed port and reported no
problem.

## 6. Changing the port later

Everything lives in the mod folder `E:\XB\mod`:

| Path | Role |
|---|---|
| `gvs_voice\gvs_voice_port.json` | The plan: `enabled` per slot, pilot names, units, character_list bindings (`pilotNameShort` / `pilotNameFull`, `stem`), unit rows. Edit it, then Build. |
| `gvs_voice\at9\gvs_SS\` | The GVS streams as staged (source for the BNSF check). |
| `gvs_voice\bnsf\gvs_SS\` | The streams Build and Deploy use. Replacing one with an edited BNSF `.nus3audio` that has the same track names changes the voice. |
| `gvs_voice\source\vot\<stem>\` | GVS vot (`0.vot`) and lip sync (`1.kpkp`) as staged. |
| `gvs_voice\gvs_voice_port_report.json` | The last build report. |
| `gvs_voice\deploy_backup\` | The three table packs from `data\x64\mod` as they were before the first deploy. |
| `090sound\vot\0x........\`, `091waveform\voice\pilot\GVS_SS_Pnn_0\` | Built vot and bank packs; the Test Editor VOT / Pilot Voice Bank pages open them. |
| `090sound\090sound\`, `090sound\raw_path_id\`, `012list\character_list\` | The shared tables with the GVS rows. |

Build is safe to repeat: voice and stream rows are replaced by key, group
values are added only once, bindings are written again. Run Deploy after
every Build. Plan with "replace" starts the plan file over and drops edits
made in it.
