# Boot packages and GUI/HUD package inventory (OB v27)

## Goal

Step 1 of the GUI / HUD / image modding work for the EXVS2 workspace: find
every FHM2D package and resource the EXE loads at startup, what each one
holds, how the game finds it, and which code uses it. No code changes in this
step.

Status (2026-10-16): **complete for boot.** Every pack the boot sequence
requests is listed below with its requester, its contents and its readers.
Remaining unknowns are in [Open questions](#open-questions).

Next steps: the editor work is planned in
[`2026-10-16-gui-pack-editing.md`](../superpowers/plans/2026-10-16-gui-pack-editing.md).

## Sources

| Source | What it gave |
|---|---|
| `HUD_PACKAGE_INDEX.md` (repo root, 2026-10-07) | `hudidtable` format and the HUD type → pack lookup |
| IDA, OB `vsac27_Release.exe` (instance `ida-47380`) | boot sequence, requesters, accessors, readers (functions below) |
| `E:\OBHK0.3_v27\EXVS2-debug-20261015-212843.log` | `[GAME-LOG]<dplid>` lines: real load order of one boot → title → machine select → training battle run |
| `E:\OBHK0.3_v27\data\x64\dplcache_release` | the packs, unpacked with `fhm2d_tool extract -t list -l folder` |

Unpacked copies and machine-readable inventories (gitignored):

- `tmp/fhm2d-extract/boot-packs/` and `boot-packs/inventory.json`: 69 boot packs
- `tmp/fhm2d-extract/hud-packs/` and `hud-packs/inventory.json`: 61 HUD packs

## How the EXE boots

```text
Engine_InitAndMainLoop (0x14044CBE0)
  sub_14010B610({Boot_LoadRenderPipeline_B7F64336, Boot_LoadSoundConfig_77197DDE})
      framework init; creates the one process-wide DPL loader; the two callbacks
      load 0xB7F64336 and 0x77197DDE synchronously
  ServiceResidentData_Create (0x140456C60)   -> CServiceResidentData, global qword_142112D80
  sub_1406B1C50                              -> creates SEQ::CAcSeqBootFirst (chain below)
  main loop

SEQ::CAcSeqBootFirst            (vtable 0x141352178, entry vtbl[11])
  SeqBootFirst_RequestLocalizedText  0x1406B1CC0   0x1212B83E, 0x2FBC5CED
  SeqBootFirst_WaitLocalizedText     0x1406B21A0
SEQ::CAcSeqBootCreatePernament  (vtable 0x141353FD8)
  SeqBootCreatePernament_CreateManagers 0x1406BF0B0
      SEQ::CAcSeqServiceCpnSystemService (task priority 2000)
      EXVS2::CSystemMessage              (priority 3000) -> requests fonts + white
      VDK::GAM::HUD::CHudManager         (priority 1000)
SEQ::CAcSeqBootLoadPernamentData (vtable 0x141357F08), step names are strings in .rdata
  SeqBootLoadPerm_RequestResidentShader 0x1406D9310  0xA9CF7488
  SeqBootLoadPerm_WaitResidentShader    0x1406D9410
  SeqBootLoadPerm_RequestDataFramework  0x1406D9360  0x2427A9A9
  SeqBootLoadPerm_WaitDataFramework     0x1406D9460
  SeqBootLoadPerm_RequestGameParam      0x1406D8EB0  17 table packs -> CResidentDataGame
  SeqBootLoadPerm_WaitGameParam         0x1406D94F0
  SeqBootLoadPerm_RequestGameAsset      0x1406D8A60  common effect + 13 sound banks
  SeqBootLoadPerm_WaitGameAsset         0x1406D94A0  then sub_1408F3760
  SeqBootLoadPerm_RequestService        0x1406D93D0  ServiceResidentData_RequestAllSlots
  SeqBootLoadPerm_WaitService           0x1406D9170  hands slot 13 to CHudManager
  sub_1406D91E0                         next sequence
SEQ::CAcSeqBootLaunch           (vtable 0x141358700, entry 0x1406DCF70)
```

Every pack request goes through the one DPL loader, which opens
`dplcache_release/0x%08X.fhm2d` (upper-case hex). The DPLID is the only key on
disk; no path is hashed.

## How packs are indexed

There are four ways the game gets a DPLID. Boot uses the first two; the GUI
uses the last two.

1. **Hard-coded in the EXE.** Every boot pack's DPLID is an immediate or an
   `.rdata` constant in its requester (tables below). These cannot be renamed
   without patching the EXE, but their contents can be replaced.
2. **Slot of a resident manager.** Boot tables land in numbered slots of
   `CServiceResidentData` (32 slots) or `CResidentDataGame`. Code reads them by
   slot, never by DPLID (see [Resident data access](#resident-data-access)).
3. **Rows of a boot table.** Most GUI image and LMB packs are referenced from
   columns of boot tables (`character_list`, `hud_list`, `stamp_list`, …). See
   [GUI pack references in boot tables](#gui-pack-references-in-boot-tables).
4. **`hudidtable` and screen code.** A screen asks `CHudManager` for a HUD type;
   `hudidtable` maps it to a pack. Extra packs come from ids hard-coded in the
   HUD class or from boot-table rows.

## Formats

### FHM2D type field

The structure JSON `Magic` field differs by pack kind and must be kept when a
pack is rebuilt:

| `Magic` | Packs |
|---|---|
| 0 | tables, sound banks, common model |
| 5 | `0xA9CF7488` shader set |
| 6 | `0x2427A9A9` effect library |
| 30 | `0x1587139A` common effect |
| 31 | `0x10601D9E` white |
| 40 | the three fonts |
| 50 | the two localized text packs |
| 1000 | every LMB screen pack (61 of 61 `hudidtable` packs) |

### Payload magic

File types are named from magic bytes, not from the structure JSON `fileType`
(which stores most payloads as `.bin`):

| Magic | Type |
|---|---|
| `A9 B8 AB CD` | field table (vgsht2 with hashed columns) |
| `A9 B8 AB CE` | id table (sorted keys, then fixed-size records) |
| `A3 FE AD F6` | encrypted `NTXL` localized text |
| `NUF\0` + `KERN` + `.nutexb` | font: glyph table, kerning table, atlas |
| `LMB\0` | LMB (flash UI movie) |
| `NUS3` | nus3bank |
| `EFXB` | efx effect |
| `HBSS` | SSBH (model, shader, material) |
| `BSFO` | mission briefing |

### Field table (`A9 B8 AB CD`)

Header `0x20` bytes: `+0x10` row count, `+0x14` field count, `+0x18` row size.
Then field hashes (`u32` each, sorted), field descriptors (`offset, flags, kind`,
12 bytes each), row ids (`u32`, sorted), rows. Kinds: `1` u32, `2` i32, `5` f32,
`7` text. A text cell is an offset to an obfuscated string (same transform as
`src-tauri/crates/gvs/src/obf.rs`). Same layout as
`src-tauri/src/format/param_bin_format.rs`.

The EXE reads one cell with `VgTable_LookupCell(table, &value, &kind, rowId,
fieldHash)` (`0x140533EF0`): binary search on the field hashes, then on the row
ids. Code that scans a table walks the row-id array and calls the same function.

**Field hash = CRC-32 of the field name.** Both cases occur. List tables use
lower snake case (`dpl_id` = `0x338558B9`, `dplid` = `0x7E82C1E7`, `index` =
`0x80736701`); game-param tables use upper case (`COST`, `BOOST_MAX`, the
`CAMERA_*` columns). Names recovered so far are in [Field names](#field-names).

### Id table (`A9 B8 AB CE`)

`+0x10` count, `+0x14` record size, keys (`u32`, ascending, binary searched),
then one record per key. `hudidtable` and `characteridtable` use this layout.

### Localized text (`NTXL`)

Read by `Ntxl_RegisterTextTable` (`0x14030F930`). A file is either plain
(`NTXL` magic) or encrypted (`0xF6ADFEA3`). `Ntxl_DecryptInPlace`
(`0x14030F680`) decrypts:

1. bytes 0–3: `-0x55, +0x56, -0x55, +0x56` → `NTXL`;
2. bytes 4–15: bitwise NOT;
3. bytes 16..size: `key = size`; for each byte `enc`:
   `plain = enc - ((22695477 * key + 1) >> 16)` (32-bit math, low byte kept),
   then `key = (20021 * key + 1 + enc) & 0xFFFF`.

Decrypted header: `NTXL`, `u16` version `2`, `u8` language id, `u8 0`, `u32`
size, then section offsets (`+0x10` index, `+0x14`, `+0x1C` strings). An entry
is a UTF-16LE string followed by its ASCII key (for example `CARD_DUMMY_0`).
The manager accepts up to 13 files per pack, one per language.

Language ids seen: `1` Japanese, `2` English, `4`–`7` English variants, `8`
Korean, `9` (empty, 144-byte file), `11` and `12` Traditional Chinese variants.
The region setting (`sub_14044D690`) picks the id; the same switch picks the
font set.

### Fonts

`CSystemMessage_AddFontSlots` (`0x1408F4C80`) fills 16 slots of 40 bytes at
`CSystemMessage+1176`: `{active, pack DPLID, font name hash}`. The three rows
are `0x8A1C3423` → `0xA216A6EF`, `0xA2BA960C` → `0x3586B0B9`, `0x4299E057` →
`0x29FF272F`. The hash is a CRC-32 of a font name; the names are not recorded
in this repository.

## Boot load phases

Order and counts are from the 2026-10-15 log. "Workspace" means an OB EXVS2
workspace editor or init entry references the pack.

### Phase A: framework, text, fonts, game param (27 packs)

| # | DPLID | Package | Contents | Requested by | Workspace |
|---|---|---|---|---|---|
| 0 | `0xB7F64336` | `005renderinfo/shader` | 17 nushdb, 7 nufxlb, 6 nutexb, 1 nurpdb; built into one `NuRenderPipelineData` and `NuShader` objects | `Boot_LoadRenderPipeline_B7F64336` (sync) | no |
| 1 | `0x77197DDE` | `091waveform/config/config` | sound config; the code picks file 0 or 1 by a flag, OB ships one file | `Boot_LoadSoundConfig_77197DDE` (sync) | no |
| 2 | `0x1212B83E` | `010localizedtext/system` | 5 NTXL files (languages 1, 11, 2, 8, 12), ~3100 keys | `SeqBootFirst_RequestLocalizedText` | no |
| 3 | `0x2FBC5CED` | `010localizedtext/commandlist` | 10 NTXL files, 914 keys: weapon names per language | same | no |
| 4 | `0x10601D9E` | `009gui/image/white` | 1 nutexb | `CSystemMessage_RequestFontsAndWhite` | no |
| 5 | `0x8A1C3423` | `009gui/font/ac_common` | font (glyphs, kerning, atlas) | same | no |
| 6 | `0xA9CF7488` | `005renderinfo/shader` | 2 nushdb | `SeqBootLoadPerm_RequestResidentShader` | no |
| 7 | `0xA2BA960C` | `009gui/font/ac_tag` | font | `CSystemMessage_RequestFontsAndWhite` | no |
| 8 | `0x4299E057` | `009gui/font/eu_head` | font (glyphs, kerning, atlas) | same | no |
| 9 | `0x2427A9A9` | `005renderinfo/shader/efx/efxeffectlibrary3rd` | 1 nufxlb | `SeqBootLoadPerm_RequestDataFramework` | no |
| 10–26 | | game param set | see [Game param set](#game-param-set-cresidentdatagame) | `SeqBootLoadPerm_RequestGameParam` | |

### Game param set (`CResidentDataGame`)

`ResidentDataGame_RequestParamSet` (`0x1405B8920`) puts each pack in a slot of
`VDK::GAM::CResidentDataGame` (global `qword_142115630`, created by
`ResidentDataGame_Create`). Slot `n` is read at manager offset `24 + 16·n`.

| # | DPLID | Package | Contents | Slot | Workspace |
|---|---|---|---|---|---|
| 13 | `0x37AB517D` | projectile depiction (common) | field table 139 × 15 | 0 | no |
| 12 | `0xCB665375` | `002chara/000common_000common_001` | 14 field tables, camera files, SHL, jnttbl, 1 model, 5 nutexb | 1 (has a load callback) | camera table only |
| 15 | `0xC789EB4B` | `missionsetidtable` | id table 17 × 32 B | 2 | no |
| 16 | `0xB3C28017` | `scenariosetidtable` | id table 4 × 28 B | 3 | no |
| 17 | `0x89EDD580` | `releasescenarioidtable` | id table 3 × 16 B | 4 | no |
| 10 | `0xA073DA71` | `sceneidtable` | field table 354 × 1 (`dplid` → mission script packs) | 5 | yes |
| 11 | `0x036B9E67` | `characteridtable` | id table 961 × 24 B | 7 | yes |
| 18 | `0x11B8D5D8` | `trialset` | 5 id tables | 8 | no |
| 19 | `0x1A3B5671` | `challengesetidtable` | id table 116 × 48 B | 13 | no |
| 14 | `0x6FCC0FBA` | `navi_list` | field table 125 × 12 | 15 | yes |
| 20 | `0x264D1CA7` | `raw_path_id` | id table 307 × 24 B + JSON (`hash` → `source` path), read at +280 by `sub_1405DDB40` | 16 | yes |
| 21 | `0x5E92AAEC` | `bgm_table` | field table 135 × 5 | 17 | yes |
| 22 | `0x8C428AF2` | `090sound` | 7 sound tables; members 0–6 are registered as sound tables 18–24 | 18 | yes (pilot voice) |
| 23 | `0xF7B91DE7` | `outmission` | 341 BSFO, read at +344 by `sub_14053C560` (find by id) | 20 | yes |
| 24 | `0xC91627E8` | `bgm_list` | field table 115 × 5 | 21 | yes |
| 25 | `0x3AE3FB89` | `difficulty_table` | 2 field tables | 22 | no |
| 26 | `0x80113E3D` | `pilot_name_list` | field table 74 × 1 | 23 | yes |

`characteridtable` and `sceneidtable` are also slots 6 and 12 of
`CServiceResidentData`. The log shows one line for each, here; the later slot
requests print none.

### Phase B: common effect and system sound (14 packs)

`SeqBootLoadPerm_RequestGameAsset` passes `0x1587139A` and a key → bank map to
`CResidentDataGame` (`+416`). Each bank entry is `{key, DPLID, (group,
index), extra}`. Group `6` holds the five BGM banks, group `1` the eight SE
banks.

| # | DPLID | Package | Contents | Key | (group, index) | Workspace |
|---|---|---|---|---|---|---|
| 27 | `0x1587139A` | `006effect/chara/000common/…` | 354 efx, 198 nutexb, 122 model sets, 122 empty files | — | — | init extract only |
| 28 | `0xE902DF5B` | `091waveform/bgm/bgm_01` | nus3bank | 1 | (6, 0) | no |
| 29 | `0x700B8EE1` | `091waveform/bgm/bgm_02` | nus3bank | 2 | (6, 1) | no |
| 30 | `0x070CBE77` | `091waveform/bgm/bgm_out` | nus3bank | 3 | (6, 2) | no |
| 31 | `0x955FD0B3` | `090sound/bgm_ac27_update_01` | nus3bank | 4 | (6, 5) | no |
| 32 | `0x0C568109` | `090sound/bgm_ac27_update_02` | nus3bank | 5 | (6, 6) | yes |
| 34 | `0xEDBF551E` | `091waveform/se/system/se_system_01` | nus3bank | 6 | (1, 0) | no |
| 35 | `0x7DC29671` | `091waveform/se/system/se_system_out_01` | nus3bank | 7 | (1, 4) | no |
| 36 | `0xB698D5A4` | `091waveform/se/system/se_system_update_01` | nus3bank | 8 | (1, 5) | no |
| 37 | `0xEA09ACF2` | `090sound/se_system_update_ac25_01` | nus3bank | 9 | (1, 6) | no |
| 38 | `0xF4595DA2` | `091waveform/se/battle/se_battle_01` | nus3bank | 10 | (1, 1) | no |
| 39 | `0x379B5877` | `090sound/se_battle_update_01` | nus3bank | 11 | (1, 7) | no |
| 40 | `0x8AF55175` | `091waveform/se/stage/se_stage_01` | nus3bank | 13 | (1, 2) | no |
| 33 | `0x5044A8AB` | `091waveform/se/stage/se_stage_amb_01` | nus3bank | 14 | (1, 3) | no |

### Phase C: `CServiceResidentData` (30 slot requests)

`ServiceResidentData_RequestAllSlots` (`0x140457600`) requests 30 slots of
`EXVS2::CServiceResidentData` (a `VDK::FWK::CResidentData<32>`). Slot DPLIDs are
`u32` constants in `.rdata` `0x1412E3138`–`0x1412E31AC`. There are no requests
for slots 4 and 11.

| Slot | DPLID | Package | Contents | Workspace |
|---|---|---|---|---|
| 0 | `0xB7367090` | `012list/series_list` | field table 63 × 6 | yes |
| 1 | `0xDFD38C70` | `012list/character_list` | field table 250 × 103 | yes |
| 2 | `0xC5E73FE8` | `012list/zako_list` | field table 151 × 12 | no |
| 3 | `0x367CF942` | `012list/boss_list` | field table 14 × 23 | no |
| 5 | `0xE6902738` | `012list/pilot_list` | field table 180 × 10 | no |
| 6 | `0x036B9E67` | `characteridtable` | (phase A) | yes |
| 7 | `0xFEEB79F0` | `041cpm/striker/strikertable` | id table 151 × 8 B | yes |
| 8 | `0xCE74091E` | `012list/stage_list` | field table 100 × 17 | yes |
| 9 | `0x11A431BE` | `012list/echelon_list` | rank classes 58 × 15 (with a `name` text column) + 20 × 6 | no |
| 10 | `0xC8A33B52` | `012list/title_plate_list/titleplatetable` | id table 446 × 48 B | no |
| 12 | `0xA073DA71` | `sceneidtable` | (phase A) | yes |
| 13 | `0x1BC41B9E` | `009gui/hudidtable` | id table 64 × 4 B: HUD type → GUI pack | no |
| 14 | `0xFF832E7F` | `041cpm/for_outgame` | 3 field tables (load callback pushes them to `CServiceResidentData+536`) | yes |
| 15 | `0xA8FCC349` | `041cpm/for_outgame/foroutgamearmsparam_striker` | field table 353 × 1 | no |
| 16 | `0x232B8111` | `800etcetera/commandlist` | field table 902 × 9 (load callback registers it with the command list manager) | no |
| 17 | `0xE49263F1` | `012list/tag_list` | 3 field tables: backgrounds (22), plates (124), achievement tags (161) | no |
| 18 | `0xE952325A` | `012list/triad_battle_list` | 3 field tables | yes |
| 19 | `0x1E21646B` | unnamed | field table 11 × 2: number → image pack | no |
| 20 | `0xE4359F1E` | `012list/comment_list` | comment templates 849 (`str_base`) + word parts 2745 (`str_parts`) | no |
| 21 | `0x0C948B3A` | `012list/shougou_list` | 4 field tables: titles (4074, image + LMB each) and three reward lists (867, 442, 279) | no |
| 22 | `0x54440854` | `012list/hud_list` | field table 323 × 3: custom battle HUD number → pack | no |
| 23 | `0xB338D64D` | `012list/skill_list` | 33 skills: name text, `skill_idx`, `lv`, icon pack | no |
| 24 | `0x1AEF6904` | `012list/mastery_list` | 2 field tables (thresholds by `index`) | no |
| 25 | `0xED5C1B36` | `012list/stamp_list` | 398 stamps: left and right image packs | no |
| 26 | `0xCC4F0D6B` | `012list/navi_familiarity_list` | field table 7 × 4 | no |
| 27 | `0x096EDC67` | `012list/led_list` | 6 small integer tables, no pack references (role inferred from the name only) | no |
| 28 | `0x1A21B525` | unnamed | field table 25 × 9 (same columns as `echelon_list`) | no |
| 29 | `0x89C1564B` | unnamed | field table 100 × 2: threshold → `level` | no |
| 30 | `0x89407144` | unnamed | reward item catalog: 333 + 70 + 1 rows, number → image pack + `debug_name` | no |
| 31 | `0xC99BA964` | unnamed | field table 41 × 3: level `index` → `exp`, `step` | no |

## Resident data access

`ServiceResidentData_Get` (`0x140456E40`) returns the object. Slot `n` is a
resource pointer at `+0x10·(n + 1)`. Small accessor functions read it and return
file `k` of the pack. Most load callbacks are empty; only slots 14 and 16 (and
`CResidentDataGame` slot 1) do work on load.

| Slot | Accessors (file) | Readers | Columns read |
|---|---|---|---|
| 0 series_list | `0x140457150` | `0x140900F00`–`0x1409010D0` | `0x1111D441`, `0x6CA1A996`, `0x8C18E794`, `0xAF69BF4B`, `0xC0922304` |
| 1 character_list | `0x140456D50` | `CharacterList_*` (13 functions) | 14 columns, incl. `character_unique_id` |
| 2 zako_list, 3 boss_list | `0x1404575C0`, `0x140456CB0` | same `CharacterList_*` functions | fallback when a character id is not in `character_list` |
| 6 characteridtable | `0x140456D20` | `IdResolver_BindResidentIdTables` | |
| 7 strikertable | `0x140457340` | `IdResolver_BindResidentIdTables` | |
| 8 stage_list | `0x1404572C0` | 10 functions incl. `IdResolver_BindResidentIdTables` | 12 columns |
| 12 sceneidtable | `0x140457050` | `sub_1407562E0` | `dplid` |
| 13 hudidtable | `0x140456E00` | `SeqBootLoadPerm_WaitService` (→ `CHudManager`), `IdResolver_BindResidentIdTables` | |
| 17 tag_list | `0x1404573C0` (0), `0x140457380` (1), `0x140457400` (2) | pairs `0x140A038B0/…930`, `0x140A036B0/…730`, `0x140A03AB0/…B30` | `dplid`, `0x1111D441` |
| 18 triad_battle_list | `0x140457480`, `0x140457500`, `0x1404574C0` | about 30 functions | columns of all 3 files; already covered by the Triad route editor |
| 19 `0x1E21646B` | `0x140457540` | `0x140A7CF30`, `0x140A7CFC0` | `dplid`, `0x1111D441` |
| 20 comment_list | `0x140456D80`, `0x140456DC0` | `0x140854200` | `str_base`, `str_parts`, `0x1111D441` |
| 21 shougou_list | `0x140457200`, `0x140457240`, `0x1404571C0`, `0x140457180` | 11 functions in `0x140A02C30`–`0x140A03650` | image/flash `dplid` columns, `0x1111D441`, `0xFE2E83D0` |
| 22 hud_list | `0x140457580` | `HudList_GetDplIdByRowKey`, `HudList_FindRowKeyByNumber` | `dpl_id`, `0x1111D441`, `0xFE2E83D0` |
| 23 skill_list | `0x140457280` | `0x1409B5330`, `0x1409B53A0`, `0x1409B5450` | icon `dplid`, `skill_idx`, `0x1111D441` |
| 24 mastery_list | `0x140457010`, `0x140457440` | `0x1409B36F0`–`0x1409B3CD0` | `index` and two values |
| 25 stamp_list | `0x140457300` | `0x1408F7320`, `0x1408F74E0` | `dplid_l`, `dplid_r`, `0x1111D441`, `0xFE2E83D0` |
| 26 navi_familiarity_list | `0x140457090` | `0x14098E7B0`–`0x14098EC70` | 3 columns |
| 27 led_list | 6 accessors `0x140456E50`–`0x140456F90` | `0x140918A40`, `0x140918C20` | |
| 29 `0x89C1564B` | `0x140456CE0` | `0x1409B5100`, `0x1409B52C0` | both columns |
| 30 `0x89407144` | `0x1404570D0` (0), `0x140457110` (1) | `0x140A6EE10/…E90`, `0x140A6F010/…090` | `dplid`, `0x1111D441` |
| 31 `0xC99BA964` | `0x140456FD0` | `0x1408F75A5`–`0x1408F7BF0` | `index`, `exp`, `step` |

**Loaded but never read in OB v27:** slots 5 (`pilot_list`), 9
(`echelon_list`), 10 (`titleplatetable`), 15 (`foroutgamearmsparam_striker`),
28 (`0x1A21B525`), and file 2 of slot 30. None has an accessor, none has a
non-empty load callback, and no code reads their slot offsets before fetching a
resource. Editing them has no in-game effect in this build.

### The common GUI table pattern

Most GUI tables share two columns and two reader functions:

- `0x1111D441`: the item **number** shown to players and stored in card data
  (0–371 for `hud_list`). Name not recovered.
- `0xFE2E83D0`: **enabled** flag.
- A `dplid` column (or `dpl_id`, `dplid_l` / `dplid_r`): the GUI pack.

Reader A takes a row key and returns the pack id. Reader B walks the rows, finds
the one whose number matches, and returns its row key only when enabled. Row
keys are opaque `u32` values; they are not the CRC-32 of the pack name.

`hud_list` example: `HudList_FindRowKeyByNumber(n)` → row key;
`HudList_GetDplIdByRowKey(key)` → `dpl_id`, falling back to row `0x437D0FBF`
(number 0, `hud_000` = `0x61BF1FD2`) when the key is 0 or missing. Number `N`
maps to `009gui/flash/ingamehud/custom/hud_NNN` in 322 of 323 rows; number 255
points at `hud_000`. 316 rows are enabled. `hud_000` is the pack the training battle loaded in the 2026-10-15 log.

## GUI pack references in boot tables

Columns whose values are real packs in `dplcache_release` (at least a quarter of
the non-zero values). These columns are how almost every image and LMB pack is
indexed.

| Table | Column | Refs | Packs |
|---|---|---|---|
| `character_list` | ~30 columns | 250 rows | `009gui/image/ms` (ms_ms_l/s, ms_vs_l/r, ms_igh_r, ms_crs, ms_mn, rnk_m_l), `009gui/image/pilot` (vs_p_l/r and C02–C04, sc_p), `009gui/flash/pilot` (st_p / ex_p LMB), ms_sticker, ms_tracker |
| `zako_list`, `boss_list` | `0x086A965D`, `0x11A659D4`, … | 151 / 14 | ms and pilot images, pilot LMB |
| `navi_list` | 6 columns | 125 | navi voice, navi images, `009gui/flash/navi` |
| `stage_list` | `0x509DC39F`, `0x5E464BAD`, `0xAC448CB5`, `0x56DF265C` | 100 | `009gui/image/stage` (3 image sizes) and the stage pack |
| `shougou_list` | 0: `0x5E34905E`, `0xF7F96DC3`; 1–3: `dplid` | 4074 / 867 / 442 / 279 | `009gui/image/shogo`, `009gui/flash/shogo`, unnamed `img_*` packs |
| `tag_list` | `dplid` | 22 / 124 / 161 | `009gui/flash/tag`, `009gui/image/tag` |
| `stamp_list` | `dplid_l`, `dplid_r` | 397 | `009gui/image/ingame_hud` (`un_l_*`, `un_r_*`) |
| `skill_list` | `0x43715A34` | 33 | `009gui/image/skill_icon` |
| `hud_list` | `dpl_id` | 323 | `009gui/flash/ingamehud/custom` |
| `0x89407144` | `dplid` | 333 / 70 / 1 | unnamed `009gui/img_*` packs |
| `0x1E21646B` | `dplid` | 10 | unnamed `009gui/img_*` packs |
| `sceneidtable` | `dplid` | 343 | `051mission/missionscript` |

## Field names

CRC-32 matches that also fit the data. Names marked *exe* are strings in the
EXE; *GVS* are names already proven in `src-tauri/crates/gvs/src/schema.rs`
(upper case there, same hash here).

| Hash | Name | Where |
|---|---|---|
| `0x338558B9` | `dpl_id` | hud_list |
| `0x7E82C1E7` | `dplid` | tag, shougou, 0x1E21646B, 0x89407144, sceneidtable |
| `0xC5A29798` / `0x3FADAAFB` | `dplid_l` / `dplid_r` | stamp_list |
| `0xD139963F` | `debug_name` | shougou, tag, stamp, 0x89407144 |
| `0x4283688F` / `0x2E705F17` | `str_base` / `str_parts` | comment_list |
| `0x145BB3FE` | `skill_idx` | skill_list |
| `0x31F7E25D` | `lv` (*exe*) | skill_list |
| `0x80736701` | `index` (*exe*) | mastery, navi_familiarity, 0xC99BA964 |
| `0x9AEACC13` | `level` (*exe*) | 0x89C1564B |
| `0x06BE521B` / `0x43B9FE3C` | `exp` / `step` (*exe*) | 0xC99BA964 |
| `0x5E237E06` | `name` (*exe*) | echelon_list |
| `0xB7C0BE46` / `0x6DC044C5` | `rarity` / `group` (*exe*) | triad_battle_list file 2 |
| `0xBB6B6FEF` | `difficulty` | triad_battle_list file 0 |
| `0x6DE44026` / `0x163BDAD5` | `description` / `random` (*exe*) | stage_list |
| `0x7F057C60` | `back_flg` | shougou_list file 3 |
| `0xBF396750` / `0x9F2D9C1C` / `0x51FF44D7` | `id` / `se_down` / `se_run` | 090sound member 2 |
| 34 hashes | GVS names (`COST`, `BOOST_MAX`, `CAMERA_*`, `ATK_*`, …) | `0xCB665375` game-param tables |

A brute force over 1–3 word combinations returned 264 matches; the rest are
CRC-32 collisions with meaningless words and were not kept.

## GUI packs reached through `hudidtable`

64 rows. 61 packs exist in OB `dplcache_release`; 3 do not. `0xA4955680` is a
66-byte stub with no files. Every other pack is LMB movies plus nutexb atlases,
and nothing else.

| HUD type id | DPLID | Package | Size | LMB | nutexb |
|---|---|---|---|---|---|
| 427997680 | `0xC48481FA` | `009gui/flash/attract/extreme_match/extreme_match` | 1.1 MiB | 1 | 36 |
| 429796090 | `0xFFA26CEF` | `009gui/flash/livemonitor/group_play/group_play_window` | 523.7 KiB | 1 | 8 |
| 437585949 | `0xCEBD97DA` | `009gui/flash/livemonitor/tournament/result` | 1.6 MiB | 1 | 35 |
| 448131163 | `0x031E4B34` | `009gui/flash/pilot/p_001_001/st_p_001_001_c01/st_p_001_001_c01` | 53.7 KiB | 1 | 4 |
| 467428514 | `0xA347862C` | `009gui/flash/game/briefing/briefingbg` | 28.8 MiB | 1 | 76 |
| 529873574 | `0x53D871C3` | `009gui/flash/game/vs/vs/vs` | 9.4 MiB | 2 | 240 |
| 593417444 | `0x7E38635D` | `009gui/img_img_00000_img_00023_24files` | 326.7 KiB | 1 | 35 |
| 713345729 | `0x332E0EA7` | `009gui/flash/livemonitor/tournament/pcbinfo` | 400.3 KiB | 1 | 16 |
| 780087680 | `0x2589B90F` | absent from OB dplcache | - | - | - |
| 843883979 | `0xD2099770` | `009gui/img_img_00000_img_00023_24files` | 1.8 MiB | 1 | 122 |
| 878048130 | `0xE298B42B` | `009gui/img_00000_00001` | 39.2 KiB | 2 | 4 |
| 963929661 | `0xC5774849` | `009gui/flash/game/continue` | 375.2 KiB | 2 | 26 |
| 986638342 | `0xFC4CC8E0` | `009gui/flash/common/medal/window_medal` | 282.5 KiB | 1 | 54 |
| 1068280426 | `0x979D9A27` | `009gui/flash/livemonitor/tournament` | 1.7 MiB | 2 | 186 |
| 1103254896 | `0xD785A819` | `009gui/flash/ingamehud/common_lm/lm_result` | 482.2 KiB | 1 | 58 |
| 1120236411 | `0x11D41420` | `009gui/flash/livemonitor/info/info_gundam/info_gundam` | 1.6 MiB | 1 | 6 |
| 1163019081 | `0xF537C45B` | `009gui/flash/ingamehud/common/message/message` | 183.5 KiB | 1 | 30 |
| 1164492577 | `0x33405D7C` | `009gui/flash/ingamehud/common/result` | 4.7 MiB | 2 | 352 |
| 1245967831 | `0x6B5DA773` | `009gui/img_img_00000_img_00023_24files` | 10.0 MiB | 1 | 87 |
| 1305868095 | `0x9DE99373` | `009gui/flash/attract/notice/notice` | 189.5 KiB | 1 | 15 |
| 1388991587 | `0xC87E1EBB` | absent from OB dplcache | - | - | - |
| 1458245381 | `0x06725A71` | `009gui/img_img_00000_img_00011_12files` | 411.3 KiB | 1 | 12 |
| 1520365258 | `0xA6F02F36` | `009gui/flash/ingamehud/common_lm/hud4` | 324.7 KiB | 1 | 77 |
| 1533124612 | `0x997AD24C` | `009gui/flash/game/gamemodeselect/gamemodeselect` | 6.7 MiB | 1 | 265 |
| 1544141144 | `0x81B375BA` | `009gui/flash/livemonitor/info_playspot/info_playspot` | 385.2 KiB | 1 | 6 |
| 1584673706 | `0x6046E987` | `009gui/flash/livemonitor/group_play/group_play_yoyaku` | 279.7 KiB | 1 | 53 |
| 1850781301 | `0xB13A12EF` | `009gui/flash/game/machineselect` | 2.7 MiB | 3 | 298 |
| 1890540825 | `0xAFD59FB1` | `009gui/flash/livemonitor/schedule/schedule` | 237.3 KiB | 1 | 49 |
| 1961257770 | `0x7852FD75` | `009gui/flash/outgame/loadcard/cardenterdisp` | 2.1 MiB | 1 | 187 |
| 2014434771 | `0xE546D392` | `009gui/img_img_00000_img_00004_5files` | 73.0 KiB | 1 | 5 |
| 2027900683 | `0xBF0205E7` | `009gui/flash/livemonitor/ranking` | 5.3 MiB | 11 | 1117 |
| 2125152661 | `0x4EB70599` | `009gui/flash/livemonitor/group_play/group_play_list` | 1.3 MiB | 1 | 143 |
| -2085957871 | `0xA4955680` | unnamed stub | 66 B | 0 | 0 |
| -1859258255 | `0xE1FA3F8C` | `009gui/flash/display_object/display_object` | 49.3 KiB | 1 | 37 |
| -1840200047 | `0xC2FEF2F1` | `009gui/flash/attract/gamemode_info/gamemode_info` | 1.3 MiB | 1 | 45 |
| -1764639438 | `0xE071AEB8` | `009gui/img_img_00000_img_00023_24files` | 478.3 KiB | 1 | 24 |
| -1735228371 | `0xED0A958D` | `009gui/flash/staff_roll` | 555.7 KiB | 2 | 95 |
| -1671108599 | `0xF7D3595D` | `009gui/flash/livemonitor/replay` | 2.8 MiB | 3 | 142 |
| -1494567113 | `0xC617735B` | absent from OB dplcache | - | - | - |
| -1456921666 | `0x02666697` | `009gui/flash/game/exburst_change/exburst_change` | 132.2 KiB | 1 | 27 |
| -1454982846 | `0x6D814DBB` | `009gui/flash/game/briefing/briefing` | 5.2 MiB | 1 | 185 |
| -1448274044 | `0xF8C90966` | `009gui/flash/ingamehud/common_lm` | 19.2 KiB | 2 | 8 |
| -1413737257 | `0x01D24716` | `009gui/flash/attract/attract_materials` | 828.6 KiB | 2 | 64 |
| -1400330003 | `0x32E75DEB` | `009gui/flash/test/ex35/common/ex35_cardenterdisp` | 1.5 MiB | 1 | 164 |
| -1386007273 | `0x6691B54B` | `009gui/flash/ingamehud/common/targetgauge/targetgauge` | 19.9 KiB | 1 | 8 |
| -1276392413 | `0xBDFC69D7` | `009gui/flash/game/courseselect/courseselect_start` | 347.8 KiB | 1 | 6 |
| -1210460766 | `0xC5CC098D` | `009gui/flash/game/vs/shuffle/shuffle` | 308.6 KiB | 1 | 18 |
| -1178562120 | `0x88528ED7` | `009gui/img_img_00000_img_00023_24files` | 352.6 KiB | 1 | 77 |
| -1162608351 | `0xF9EAFB87` | `009gui/flash/display_object/lm_menu` | 963.6 KiB | 1 | 63 |
| -1092945068 | `0x4283DBA9` | `009gui/flash/ingamehud/common/evaluation/evaluation` | 37.5 KiB | 1 | 13 |
| -933567100 | `0x87C32726` | `009gui/flash/game/continue/gameover` | 127.3 KiB | 1 | 5 |
| -909983290 | `0x2EA5B38B` | `009gui/flash/game/courseselect/courseselect` | 2.4 MiB | 1 | 208 |
| -874642872 | `0xA38A6243` | `009gui/flash/attract/attract_demo/attract_demo` | 6.6 MiB | 1 | 12 |
| -750901095 | `0x09DE28C7` | `009gui/flash/ingamehud/common/startend/end` | 1.1 MiB | 1 | 56 |
| -746528756 | `0x6450FF13` | `009gui/flash/livemonitor/tournament/intro` | 6.8 MiB | 1 | 72 |
| -589660157 | `0xF1A836FA` | `009gui/flash/common/window/window` | 1.5 MiB | 1 | 72 |
| -492521380 | `0x6DC46E25` | `009gui/flash/livemonitor/tournament/entry` | 1.1 MiB | 1 | 105 |
| -491561657 | `0x40762866` | `009gui/flash/livemonitor/tournament/title` | 28.8 KiB | 1 | 5 |
| -355700370 | `0x1D1D547E` | `009gui/flash/ingamehud/common/intrude/intrude` | 364.9 KiB | 1 | 28 |
| -354085976 | `0x5654AB22` | `009gui/flash/common/medal/window_medal_lm` | 1.6 MiB | 1 | 67 |
| -345243274 | `0x2E3C6171` | `009gui/flash/game/vs/gamemode/gamemode` | 13.8 MiB | 1 | 119 |
| -236287782 | `0x87DB00C8` | `009gui/flash/livemonitor/group_play/group_play_info` | 1.5 MiB | 1 | 39 |
| -204237172 | `0xA793477C` | `009gui/flash/attract/title/title` | 11.4 MiB | 1 | 39 |
| -8010131 | `0xA8A2ADF2` | `009gui/flash/game` (training machine select) | 2.3 MiB | 2 | 252 |

## GUI packs loaded without `hudidtable`

Seen in the same log, not rows of `hudidtable`. These come from ids the screen
or HUD code supplies itself (`HUD_PACKAGE_INDEX.md` § Hardcoded ids), or from
boot-table rows (`character_list`, `stage_list`, `hud_list`, …).

| Log # | DPLID | Package | When |
|---|---|---|---|
| 68 | `0x0255A27A` | `009gui/flash/navi/navi_window` | attract |
| 78 | `0xED280D76` | `009gui/img_img_00000_img_00023_24files` | game mode select |
| 79–84 | `0xC82F8EE8`, `0x6F68F2AE`, `0xC0D74CAC`, `0x6D5182CA`, `0x9FE3087D`, `0x0A1C6130` | `009gui/rank`, `name_rank`, `rank_class`, `name_rank_class` | game mode select |
| 86–88 | `0x279D5D96`, `0x82067E11`, `0x04F4B2A6` | `ms_ms_s_random`, `ms_ms_l_random`, `vs_p_l_random` | machine select |
| 89–90 | `0xA0253AA0`, `0x8756231D` | `009gui/image/ser/ser_ms` (series icons) | machine select |
| 91–94 | `0x3CC8B10B`, `0x0CEE3991`, `0xF911EB16`, `0xFEE076D4` | `009gui/image/stage/ms_s_s`, `ms_s_l`, random variants | machine select |
| 95–96 | `0x366109C2`, `0x1990D05B` | `ms_ms_l_001_001_001`, `vs_p_l_001_001_c01` (from `character_list`) | machine select |
| 101 | `0x26C66020` | `009gui/image/stage/vs_sn` | training |
| 104 | `0x546D565D` | `009gui/flash/ingamehud/common/startend/start` | battle |
| 105 | `0x61BF1FD2` | `009gui/flash/ingamehud/custom/hud_000` (from `hud_list`) | battle |
| 106 | `0xA62FF374` | `009gui/flash/ingamehud/common` | battle |
| 107–110 | `0xDB2F12DE`, `0x8A97335F`, `0x616F4CA9`, `0x12BE1240` | `alert`, `lockon`, `charainfo`, `subwindow_frame` | battle |
| 113 | `0xB8B89D83` | `009gui/flash/ingamehud/common` | battle |
| 114 | `0x07D48515` | `009gui/flash/pilot` `ex_p_001_001_c01` (from `character_list`) | battle |
| 137–138 | `0x01335BC0`, `0xCA6AEBB6` | `ms_vs_l_001_001_001`, `sc_p_001_001_c01` (from `character_list`) | battle result |
| 139 | `0xCF58CCCF` | `009gui/flash/shogo/shogo` | battle result |

## Scale of 009gui in OB `dplcache_release`

13,691 packs, about 4.6 GiB, grouped by name-map path:

| Group | Packs | Size |
|---|---|---|
| `009gui/image/*` | 6,219 | 1.5 GiB |
| `009gui/flash/*` | 1,454 | 1.5 GiB |
| `009gui/img_*` (no meta path, named by file pattern) | 1,705 | 1.0 GiB |
| `009gui/font` | 3 | 9 MiB |
| other single-name packs (`ms_crs_*`, `info_playspot_bg*`, …) | rest | small |

Largest image families: `image/shogo` 2,307, `image/ms` 2,276 (1.2 GiB),
`flash/pilot` 513 (1.0 GiB), `image/pilot` 649, `image/ingame_hud` 564,
`flash/ingamehud` 429.

## Current workspace coverage

- GUI editors: `gui.card-icons` (`0x49235031`), `gui.series-icons`
  (`0xA0253AA0`), `gui.stage-icons` (`0x3CC8B10B`, `0x0CEE3991`), in
  `src/services/testEditorWorkspace/contentCatalog.ts`.
- MiscTools has an FHM2D image viewer (`src/page/MiscTools/components/fhm2d-image-view/`).
- Not covered: fonts, `NTXL` localized text, `hudidtable`, `hud_list`,
  `shougou_list`, `tag_list`, `stamp_list`, `skill_list`, `comment_list`, the
  unnamed GUI tables, any LMB screen, in-game HUD packs, pilot LMB packs
  (`st_p_*` / `ex_p_*`, research only in
  `2026-08-23-exclusive-pilot-lmb-ui-copy.md`), and the image families above
  other than series/stage/card icons.

## IDA names added (instance `ida-47380`, not saved to the IDB yet)

`Engine_InitAndMainLoop`, `Boot_LoadRenderPipeline_B7F64336`,
`Boot_LoadSoundConfig_77197DDE`, `ServiceResidentData_Create`,
`ServiceResidentData_Get`, `ServiceResidentData_RequestAllSlots`,
`ResidentData_AddSlotRequest`, `SeqBootFirst_RequestLocalizedText`,
`SeqBootFirst_WaitLocalizedText`, `SeqBootCreatePernament_CreateManagers`, the ten
`SeqBootLoadPerm_*` steps, `CSystemMessage_RequestFontsAndWhite`,
`CSystemMessage_AddFontSlots`, `VgTable_LookupCell`, `HudList_GetDplIdByRowKey`,
`HudList_FindRowKeyByNumber`, `Ntxl_RegisterTextTable`, `Ntxl_DecryptInPlace`,
`LocalizedText_FormatMissingKey`, `LocalizedTextManager_Update`,
`ResidentDataGame_Create`, `ResidentDataGame_RequestParamSet`,
`IdResolver_BindResidentIdTables`.

## Open questions

1. Slots 22 (`hud_list`) and 30 (`0x89407144`) are requested and read, but the
   2026-10-15 log has no `[GAME-LOG]` line for them. The other 28 slot requests
   print one. Not checked why.
2. Slots 4 and 11 have no request in `ServiceResidentData_RequestAllSlots`, and
   no accessor reads `+0x50` or `+0xC0`. They look unused in OB.
3. Font editing is out of scope (see the plan), so the font name hashes are
   left unresolved here.
4. Column `0x1111D441` (the shared item number) and the remaining unnamed
   columns have no recovered name.
5. Where player data stores the `hud_list` choice (number or row key) was not
   traced. `HudList_GetDplIdByRowKey` has 8 callers in in-game HUD setup.
6. `hudidtable` rows `780087680`, `1388991587` and `-1494567113` point at packs
   that are not in OB `dplcache_release`. Not checked whether the game ever
   opens those HUD types.
7. `NTXL` index and key-hash layout (sections at `+0x10`, `+0x14`) is not fully
   decoded; the strings and keys are readable after decryption.
