# MBON roster mod: every NPC, boss and battleship in the unit select

First MBON mod (2026-10-27). It makes the 143 non-playable units of PS4 MBON
(CUSA15006) that have data and load as a player unit appear in the unit select
with their names and thumbnails. Workspace: `E:\XB\mbon_mod` (OB / GVS route-folder layout:
`012list\character_list`, `010localizedtext\system`, ...). The four rebuilt
archives go to the game's mod folder `E:\shadps4\PKG\CUSA15006\mod\XX\HASH.bin`,
which the patched eboot loads first ([`mbon-mod-folder.md`](mbon-mod-folder.md)).

Tool: `tools/mbon_roster_mod.py` (with `tools/vs2_table.py` for VS2 field tables
and `tools/mbon_ntxl.py` for MBON text files). Evidence: E2 (IDA on the MBON
eboot + data over every row); in-game run 1 crashed on an Extreme Gundam phase
(section 10, fixed by leaving three units out); run 2 pending (section 9). User
decisions: reuse the original unit ids, no full-screen art, as few changes as
possible.

## 1. The PS4 unit select reads the VS2 lists, not `SCharacterList`

* `sub_BBDF0` registers 30 resident archives (`VDK::FWK::CResidentData<30>`):
  index 0 `012list/series_list` (`B7367090`), 1 `012list/character_list`
  (`DFD38C70`, literal at `0xBBED5`), 2 `zako_list` (`C5E73FE8`), 3 `boss_list`
  (`367CF942`), 4 `pilot_list`, ... (hash table at `0xC10178`). These are the
  VS2-era field tables the GVS editors already read (magic `0xCDABB8A9`).
* The BoostStudio `SCharacterList` / `SCharacterEnemyList` (list info `EB3A9691`,
  187 / 105 rows) are arcade leftovers on PS4: none of the 105 enemy rows and only
  187 of 4 872 `SCharacterList` hash cells (the KPKP voice tables) name an archive
  that exists; the arcade sprite archives (`511A264D`, `6AAD7190`, `DC38B066`)
  are not in the dump.

## 2. How the select builds its pages

* `sub_BBCF0` returns `character_list` member 0-6: the archive holds 7 versions
  of the table, picked per mode / network state (resident slot at object `+32`).
  Every version must carry the new rows.
* `sub_42CB10(table, out, series, ...)` (callers `sub_4E2400` per series,
  `sub_CB690`) walks every row id and keeps a row when `series_id` equals the page
  (when a series is given), `selectable` is non-zero, the cost filter passes
  (`sub_42C570`, only when the mode passes a cost class) and the DLC checks pass
  (`DLC_ID` 0 always passes). It returns `{id, select_order,
  select_order_minor}`, sorted by both.
* `sub_4E2400` groups consecutive entries with the same `select_order` into a row
  and five rows into a page (`cmp rdx, 5`); a series with more rows gets more
  pages. The page array is reserved for `character_list rows + 20` entries
  (`0x4E24A3`) and an overflow throws `bad_alloc`, so the capacity grows with the
  rows we add. Shipped rows hold up to five units (`select_order_minor` 0-4).
* `EXVS2::HUD::COutHudMachineSelectBranch::vf3` (`0x4D0C00`) is a second select
  with the same `selectable` / `series_id` / DLC checks.
* Series pages come from `series_list`. `SERIES_100` ("Mobile Suit Gundam:
  Extreme Vs. Maxi Boost ON", row `2710766843`) has a logo and a name but no
  unit, so it never showed; the mod puts the NPCs there.

## 3. Every other field is read through the unit's class

`(anonymous)::CCharaIdUtil` (vtable `0x1202A38`, instance `0x1E4CF30`) searches a
291-entry `{id, flags}` table at `0xC0E680` (implicit binary-heap order):

| Slot | Test | Use |
| --- | --- | --- |
| vf0 `0xA1470` | id is in the table | |
| vf1 `0xA14C0` | flags bit 7 | (no entry has it) |
| vf2 `0xA1510` | flags & `0x06` | boss: getters read `boss_list` (resident `+64`) |
| vf3 `0xA1560` | `100 000 000 <= id < 200 000 000` | id range test |
| vf4 `0xA1570` | flags & `0x18` | NPC: getters read `zako_list` (resident `+48`) |

Flags in the table: 186 player units `0x1`, 62 + 6 NPCs `0x8` / `0x10`, 36 bosses
`0x2` / `0x4`, one `0x40` (89011, no asset row). Ids that are not in the table
(battleships, the 71xxx NPCs, 70491, 80034, 80035, 80121) count as players.

Getters: `sub_42BC50(id, field)` (text), `sub_42E990(out, id, field)` (u32),
`sub_42C0A0(id)` (pilot id from `0xAD37A40B`), all `vf4 ? zako_list : vf2 ?
boss_list : character_list`. Consequence: an NPC or boss shows the images and
names of its own `zako_list` / `boss_list` row even when its `character_list` row
says otherwise; only the selection fields of section 2 come from
`character_list`.

Image fields fall back to unit 1011 (`0x3F3`) when the value is 0: full art
`0x4DF3FD`, left art `0x49ABE6` (`COutHudFreeBattle::vf3`); the battle HUD tile has
its own fallback (`0x6F890C`). A unit sound value 0 is skipped (`0x5FCA1F`).

## 4. Why the original unit ids are kept

The unit loader `GAM::CInstanceHandle_ManipulatorBaseActor::vf4` (`0x765230`)
finds the unit's archives by a linear search of the eboot asset table
(`0xF0CE60`, 356 rows of `{id, 14 archive hashes}`, bound `0x163`) and
dereferences the result without a check; `sub_6E3620` and the battle HUD
(`GAM::CInstanceHandle_FrameworkHud::vf4`, five sites) search the same table, and the flags table
`0xF0BF80` (361 `{id, flags}`) is keyed by id as well. A new id (for example the
original id plus an offset, as suggested from the OB practice) has no row there
and would crash the battle load unless the eboot tables or these 7 search sites
were patched; the unit's sound, cost, projectile and voice tables are keyed by
the original id too. The original ids already work in missions, so the mod
reuses them and only adds select rows.

## 5. Inventory

The asset table has 356 units; `character_list` lists 186. Of the other 170:

* 24 have no data: their script and model columns name the 65 556-byte dummy
  archive (1111, 1121, 3141, 4031, 5121, 7051, 14151, 18081, 21141, 22071, 22101,
  23061, 23071, 32011, 33091, 33101, 34061, 34071, 38011, 39011, 41011, 43021,
  46041, 49051). They stay out.
* 3 crash the select preview: 80034 / 80035 (Extreme Gundam Mystic / Dystopia
  phase) and 80121 (Big-Rang). Member 4 of their data archive is not a voice table
  (section 10). They stay out.
* 143 are added: 36 bosses (all of `boss_list`), 68 NPC-class units (the 65
  `zako_list` rows plus 70201, 70371, 70411, which have the NPC flag but no row),
  and 39 player-class units (10 battleships 60011-60101, 28 NPCs 71011-71331,
  70491).

Names: the system text (`010localizedtext/system`, 6 languages) already holds
`F<stem>` (unit name) for 139 of them; stem = `SSUU0F` for unit id `SSUUF`
(`70011 -> F700101`). Missing and added: `F/S702001` Bug, `F/S703701` Nuclear
Missile, `F/S704101` Gaga, `F/S704901` Barun (names from descatal's BoostStudio
unit list, English in every language).

## 6. `character_list` fields used here

Names are from the GVS schema (`crates/gvs/src/schema.rs`, CRC-32 or IDA) unless
marked MBON.

| Hash | Name | Note |
| --- | --- | --- |
| `869F08CE` | selectable | `sub_42CB10` |
| `B3D560F4` / `C0922304` | select_order / select_order_minor | row and position on a series page |
| `BF885105` | series_id | `series_list` row id |
| `0643B30A` / `F795EC77` / `FBD28211` | DLC_ID / DLC_HIDDEN / UNLOCK_ID | 0 for added rows |
| `AD37A40B` | pilot id (MBON, `sub_42C0A0`) | 101 for 1011, 8001 for 80011 |
| `12C74AEC` | unit name text key (MBON) | `F010101` |
| `30746284` `3719A69D` `401E960B` `A97D333E` `AE10F727` `D917C7B1` `DE7A03A8` `DF1DE2AF` | short name keys (MBON) | `S010101`; the same eight in `zako_list` / `boss_list` |
| `321F8B3F` / `A3DB59DE` / `00615077` `D937BCEC` `3D371540` `64256AC9` | profile text key / model number / weight / height | |
| `0AFF7AC9` (= `9C53A00F`) | 144x48 tile (MBON) | battle HUD |
| `3A9B9B51` | 1920x1080 full art (MBON) | select, falls back to 1011 |
| `538A6909` / `A985546A` | 840x672 left / right art (MBON) | Free Battle select, VS screens |
| `6403A687` | 252x252 render (MBON) | battle HUD |
| `B79396A4` | 204x100 card (MBON) | battle HUD |
| `9C2AA862` | unit NUS3 bank (MBON) | 0 = none |
| `32220243` | cost (MBON) | 3000 / 2500 / 2000 / 1500 |

Image archives are single-texture containers (`NTP3`, RGBA8). `zako_list` has no
tile, full art or card column; `zako_list` and `boss_list` keep `538A6909` at 0 in
every row, so shipped NPCs and bosses would show 1011's left art.

## 7. What the mod changes

| Archive | Package | Change |
| --- | --- | --- |
| `DFD38C70` | `012list/character_list` (7 members) | +143 rows (186 -> 329) |
| `C5E73FE8` | `012list/zako_list` | `538A6909` := own right art in 65 rows; rows 70201 / 70371 / 70411 added |
| `367CF942` | `012list/boss_list` | `538A6909` := own right art in 36 rows |
| `1212B83E` | `010localizedtext/system` (6 members) | 8 keys added per language (9520 -> 9528) |

No image archive is written; every image field names an archive the game ships.
Rules per added `character_list` row (template: row 1011 of the same member):

* NPC / boss with its own list row: every field the list shares with
  `character_list` is copied (series excepted for NPCs, whose list has 0), fields
  the list lacks are 0, left art = right art.
* Player-class unit: the images of the unit whose English name is the same
  (71211 takes 42021, 71281 / 71291 take 17041, 71301 takes 20111); otherwise
  the game's own
  `ms_vs_l_unknown` (`775FF5F0`) / `ms_vs_r_unknown` (`135D6C13`) silhouettes as
  left / right art and 0 elsewhere. Unit sound 0, pilot 0.
* Name keys `F<stem>` / `S<stem>`, profile key `MS_INFO_<stem>`, model number /
  weight / height `UNKNOWN` (the game's own value for units without a profile).
* `selectable` 1, DLC / unlock 0. Series: bosses keep their `boss_list` series,
  everything else `SERIES_100`. Rows of five after the last row of the series.

Not changed (user: as few changes as possible): no full-screen art, no tile or
card for NPCs, no pilot rows, `REPLAY_ID` / BGM / indices copied from row 1011.

## 8. Build and deploy

```powershell
cd E:\TAURI_PROJECT\src-tauri
.\target\debug\mbon_tool.exe init E:\shadps4\PKG\CUSA15006 E:\XB\mbon_mod --all
cd ..
python tools\mbon_roster_mod.py plan  E:\shadps4\PKG\CUSA15006 E:\XB\mbon_mod --report tmp\mbon-roster\plan.json
python tools\mbon_roster_mod.py build E:\shadps4\PKG\CUSA15006 E:\XB\mbon_mod --report tmp\mbon-roster\build.json
# repack the four changed packages (mbon_tool status E:\XB\mbon_mod lists them)
.\src-tauri\target\debug\mbon_tool.exe repack E:\XB\mbon_mod\012list\character_list --mod-root E:\shadps4\PKG\CUSA15006\mod
python tools\mbon_eboot_mod_loader.py E:\shadps4\PKG\CUSA15006 tmp\mbon-eboot-mod --install
```

`build` refuses a `character_list` that already has the rows (re-extract the
four packages first: `mbon_tool init <game> E:\XB\mbon_mod DFD38C70 C5E73FE8
367CF942 1212B83E --overwrite`). Checks run on 2026-10-27: every field table of
the workspace and all 18 MBON text files rebuild byte for byte through
`vs2_table.py` / `mbon_ntxl.py check`; the four repacked archives extract back to
the edited members byte for byte; each of the 7 `character_list` members of the
mod file holds the stock rows plus 143 and none of 80034 / 80035 / 80121.

| Mod file | Size |
| --- | ---: |
| `mod\DF\DFD38C70.bin` | 1 403 199 |
| `mod\C5\C5E73FE8.bin` | 79 064 |
| `mod\36\367CF942.bin` | 73 280 |
| `mod\12\1212B83E.bin` | 4 652 672 |

## 9. In-game test plan (pre-registered)

| # | Check | Prediction | Falsifier |
| --- | --- | --- | --- |
| 0 | Boot with the repaired save (section 10) | The select opens on 1011 | Crash while the select loads |
| 1 | Free Battle unit select | A "Maxi Boost ON" series page with battleships and NPCs in rows of five; bosses at the end of their series pages | Pages missing (mod file not loaded), crash on the select |
| 1b | Hover every added unit | Each preview loads | Crash on hover (another unit whose data archive the player loader cannot parse) |
| 2 | Names | Unit names in every language; Bug / Nuclear Missile / Gaga / Barun in English | Blank or raw keys |
| 3 | Art on hover | Own art for NPCs and bosses, UNKNOWN silhouette for ships and most 71xxx | Gundam art (fallback) |
| 4 | Pick an NPC / boss / ship and start | The battle loads the unit | Crash at load |
| 5 | Play it | Unknown: NPC-class units may lack player controls, boost or HUD data | |

Known risks to watch: pilot 0 on the pilot / result screens, cost 0 for NPC and
boss classes (they are hidden in cost-filtered modes), duplicated `REPLAY_ID`.

## 10. In-game run 1: crash on an Extreme Gundam phase, and on every boot after

### 10.1 Report and timeline (2026-10-27)

User in-game test: with the first build (146 units) picking a boss crashed the
game, and every later boot crashed as well.

* The run in which the unit was picked is not in the logs: shadPS4 rewrites
  `user\log\shad_log.txt` on each boot. The log at hand is the next boot, from
  23:31:33 to the crash at 23:31:56 (23 seconds: boot, title, straight into the
  select).
* `shadps4.log` is the launcher log; `CUSA15006.log` is from March and unrelated.

### 10.2 What the log shows

1. The eboot load base: `LoadModuleToMemory: Loading module eboot.bin to
   0x5460000` (line 274).
2. The mod folder works: `/app0/mod/12/1212B83E.bin` and the other three mod
   files open from `mod`; every other archive logs `Opening path
   /app0/mod/XX/HASH.bin failed, file does not exist` and then opens from
   `archives` ([`mbon-mod-folder.md`](mbon-mod-folder.md) confirmed).
3. 23:31:55.83: two `SaveThread` threads run (the boot's save), then the select
   assets load (`DB00706C`, 85 MB, and a series of unit archives).
4. 23:31:56.196-.205: the archives of unit 80035 (asset row of 80035, columns
   c02-c07 and c10): `A19C86F3` (data, 75 316 bytes), `128DFD57`, `0005EFF5`,
   `D2F388A3`, `7E457FF8`, `3DDB4FE2`, `0339403C`. Nothing else opens after them.
5. 23:31:56.212: `SignalHandler: Unhandled Exception code 0xc0000005 at
   0x58847a0` (access violation).

`0x58847A0 - 0x5460000 = 0x4247A0`: text address `0x4247A0` in the IDB, inside
`sub_424680`.

### 10.3 Code path (IDA)

The select previews the unit under the cursor by loading it like a player unit:

1. `sub_6E3620` (size `0x1AA7`) is the unit data loader. At `0x6E4D9F` it
   searches the asset table (`qword_F0CE60`, 60-byte rows, `cmp [rax+8], r13d`,
   bound `0x163`) for the unit id in `r13d`.
2. It walks the members of the unit's data FHM (the c02 archive). With at least
   5 members (`cmp r10d, 5` at `0x6E4DC6` / `0x6E4DD4`) it reads member 4's
   table words (`0x6E4DDE`, byte-swapped when the archive is big-endian). When
   the entry is present it passes `FHM base + member offset` (or null when the
   entry's flag bit `0x10000` is set, `0x6E4E01`, or the offset is 0) to the
   sound function object `stru_26F2BF0.info`: `call qword ptr [rax+168h]` at
   `0x6E4E37` (slot 45, `edx` = unit id). Member 6 follows (`cmp r10d, 7`).
3. Slot 45 is `MBON_BRIDGE::CExvs2SoundFuncObject::vf45` (`0x41F6C0`): it loads
   the voice table object from `qword_1E4CB80` and jumps to
   `GAM::CSoundVoiceTable::vptr_write1` (`0x3C9060`).
4. `vptr_write1` locks the table's mutex, appends a node with the unit id to its
   list and calls `sub_424680(node, member)` at `0x3C91AF`.
5. `sub_424680` (`0x424680`) parses the voice table:
   * first word `w` (native order) with `w - 1 < 2` (1 or 2): already native, no
     swap;
   * otherwise it treats the member as big-endian: copies it to a new buffer
     sized from the last table (its offset at `+0x10` plus 24 x its count,
     rounded up to 16), byte-swaps the 16-byte header and
     the word at `+0x10`, then three tables found through header offsets: entries
     of 52 bytes (each with a count at `+44` and the offset of a `u32` list at
     `+48`, the lists are swapped too), entries of 20 bytes (count `+12`, list
     offset `+16`), entries of 24 bytes;
   * then the table version: 2 when the first swapped word is 2, else 1.

   Nothing checks the counts or offsets against the member size. `0x4247A0`
   (`mov ebx, [rsi+rax*4]`) is the swap of a 52-byte entry's `u32` list: with a
   member that is not a voice table the list offset points outside the buffer
   and the read faults.

### 10.4 Member 4 of the data FHM, per unit

How the bytes were read: asset row column c02 (`ASSET_DATA_COLUMN = 1` in
`mbon_roster_mod.py`) names the data archive; its PS4 container's logical file 0
is an FHM (big-endian, entry count at `+0x10`, offsets from `+0x14`); member 4 is
the voice table slot. The same values come from `mbon_tool extract` (`0000.fhm\005.bin`).

| Unit | Archive | First 16 bytes of member 4 |
| --- | --- | --- |
| 1011 (and every listed unit) | `3B4EDF24` | `00000002 000003F3 00000020 00001E74`: version 2, unit id 1011, offsets |
| 80034 Extreme Gundam (Mystic Phase) | `07EB8D47` | `19630F53 000138A2 00000068 00001060` |
| 80035 Extreme Gundam (Dystopia Phase) | `A19C86F3` | `19630F55 000138A3 00000068 00001060` |
| 80121 Big-Rang | `6E4196C4` | `15F2A97B 000138F9 00000068 00001060` |

The three odd members share one layout (a hash-like first word, the unit id, then
`0x68` / `0x1060`): another table type in the voice table slot. Their data FHMs
also differ from a player unit's file by file (80035 vs 1011 in `mbon_tool
extract` names: `002.bin` 532 vs 3 316 bytes, `008.bin` 304 vs 10 820, `010.bin`
68 vs 15 424).

Survey over every asset row (356 rows, first word of member 4, read big-endian):

| Group | Units | Version 2 | Other |
| --- | ---: | ---: | --- |
| dummy archive (section 5) | 24 | - | not read |
| listed in `character_list` | 186 | 186 | |
| boss class (`boss_list`) | 36 | 36 | |
| NPC class (`zako_list`) | 68 | 68 | |
| player class, not listed | 42 | 39 | 80034, 80035, 80121 |

The stock select never lists these three, so it never previews them. 80311 (the
`boss_list` row also named "Extreme Gundam (Dystopia Phase)") is a separate unit
with a version 2 table and stays in the mod.

### 10.5 Fix in the mod

`mbon_roster_mod.py plan` reads member 4 of every candidate's data archive
(`container_payload`, `voice_table_version`) and leaves out every unit whose first
big-endian word is not 1 or 2 (`VOICE_TABLE_VERSIONS`). Output of the rebuilt
plan: `143 units: {'default': 39, 'zako': 68, 'boss': 36}` and `left out, member 4
of the data archive is not a voice table: [80034, 80035, 80121]`.

Rebuild (2026-10-27): the four packages re-extracted from the stock archives
(`mbon_tool init <game> E:\XB\mbon_mod <hash> --overwrite` for `DFD38C70`,
`C5E73FE8`, `367CF942`, `1212B83E`), `build`, `repack --mod-root
E:\shadps4\PKG\CUSA15006\mod`, then the mod `DFD38C70.bin` extracted again and
compared with the stock one: each of the 7 members holds the stock rows plus 143,
none of the three units. The text archive loses `S801201`, which only 80121
needed.

### 10.6 Why every boot crashed

The system save remembers the free battle selection; the select opens on record 0
of save block `948563D4` and previews that unit at once. After run 1 the record
was `(80035, 0, 101, 1)`, so the preview crashed on every boot. The save is
encrypted (xorshift128 XOR + HMAC-SHA384); format, decryption method
and tool: [`mbon-system-save.md`](mbon-system-save.md). The recent-units history
(block `26ADCC2E`) did not hold 80035.

### 10.7 Repair of the save

Backed up to `E:\shadps4\user\home\1000\savedata\CUSA15006_backup_20261027`, then
`tools/mbon_save.py replace-unit ... 80035 1011` on `memory.dat` and
`sce_backup\memory.dat` ([`mbon-system-save.md`](mbon-system-save.md) section
10). Decoded payloads before and after differ only in the unit id and the fourth
word of record 0.

### 10.8 Run 2 (after the fix)

shadPS4 log of 23:53:27: the game boots with the repaired save and no crash; the
user picked 80311 (boss "Extreme Gundam (Dystopia Phase)"); the battle starts
(`CBattleApp::CBattleApp() -- BATTLE_APP` at 23:54:20, battle messages until at
least 23:57:20, the game still running at that point). The save written at
23:54:10 holds `(80311, 0, 101, 1)` in record 0 (seed `68708432`). Like 80035
before, the boss record has 1 in word 4; 1011 records have 0.


## 11. Reproduction notes (local)

Analysis scripts and dumps under `tmp/mbon-roster/` (gitignored); the unit-port
research it builds on (asset table, roster, IDB) is in `local-note/mbon-unit-port/`
(local only).
