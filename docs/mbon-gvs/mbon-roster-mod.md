# MBON roster mod: every NPC, boss and battleship in the unit select

First MBON mod (2026-10-27). It makes the 143 non-playable units of PS4 MBON
(CUSA15006) that have data and load as a player unit appear in the unit select
with their names and thumbnails. Workspace: `E:\XB\mbon_mod` (OB / GVS
route-folder layout: `012list\character_list`, `010localizedtext\system`, ...).
The four rebuilt archives go to the game's mod folder
`E:\shadps4\PKG\CUSA15006\mod\XX\HASH.bin`, which the patched eboot loads first
([`mbon-mod-folder.md`](mbon-mod-folder.md)); the same eboot fills the HUD
lip-sync column of the NPCs and battleships (section 11), without which their
battle load never finishes.

Tool: `tools/mbon_roster_mod.py` (with `tools/vs2_table.py` for VS2 field tables
and `tools/mbon_ntxl.py` for MBON text files). Evidence: E2 (IDA on the MBON
eboot + data over every row + a shadPS4 allocation trace); in-game run 1 crashed
on an Extreme Gundam phase (section 10, fixed by leaving three units out), run 2
played a boss, run 3 hung on a battleship (section 11, root cause traced and
fixed in the eboot), run 4 played two battleships. User decisions: reuse the
original unit ids, no full-screen art, as few changes as possible.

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
* 3 crash the battle load: 80034 / 80035 (Extreme Gundam Mystic / Dystopia
  phase) and 80121 (Big-Rang). Member 4 of their data archive is not a voice table
  (section 10). They stay out.
* 143 are added: 36 bosses (all of `boss_list`), 68 NPC-class units (the 65
  `zako_list` rows plus 70201, 70371, 70411, which have the NPC flag but no row),
  and 39 units without a `CCharaIdUtil` entry (10 battleships 60011-60101, 28 NPCs
  71011-71331, 70491). The 97 NPCs and 9 of the battleships need the eboot's HUD
  lip-sync fill (section 11).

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
| `eboot.bin` | unit asset table `0xF0CE60` | c12 of 106 units `0xFFFFFFFF` -> `E21416F4` (`tools/mbon_eboot_mod_loader.py`, section 11) |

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
mod file holds the stock rows plus 143, all of 60011-60101 and none of 80034,
80035, 80121 (checked again 2026-10-28 after the HUD lip-sync fix).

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
| 1b | Start a battle with each class (one battleship, one 70xxx NPC, one 71xxx NPC, one boss) | The battle loads | Crash or endless loading (another unit the player loader cannot take) |
| 2 | Names | Unit names in every language; Bug / Nuclear Missile / Gaga / Barun in English | Blank or raw keys |
| 3 | Art on hover | Own art for NPCs and bosses, UNKNOWN silhouette for ships and most 71xxx | Gundam art (fallback) |
| 4 | Pick an NPC / boss / ship and start | The battle loads the unit | Crash at load |
| 5 | Play it | Unknown: NPC-class units may lack player controls, boost or HUD data | |

Known risks to watch: pilot 0 on the pilot / result screens, cost 0 for NPC and
boss classes (they are hidden in cost-filtered modes), duplicated `REPLAY_ID`.

## 10. In-game run 1: crash on an Extreme Gundam phase, and again after a reboot

### 10.1 Report and timeline (2026-10-27)

User in-game test: with the first build (146 units) picking a boss crashed the
game, and it crashed again after a reboot.

* The run in which the unit was picked first is not in the logs: shadPS4
  rewrites `user\log\shad_log.txt` on each boot. The log at hand is the next
  boot, from 23:31:33 to the crash at 23:31:56 (23 seconds).
* `shadps4.log` is the launcher log; `CUSA15006.log` is from March and unrelated.

### 10.2 What the log shows

1. The eboot load base: `LoadModuleToMemory: Loading module eboot.bin to
   0x5460000` (line 274).
2. The mod folder works: `/app0/mod/12/1212B83E.bin` and the other three mod
   files open from `mod`; every other archive logs `Opening path
   /app0/mod/XX/HASH.bin failed, file does not exist` and then opens from
   `archives` ([`mbon-mod-folder.md`](mbon-mod-folder.md) confirmed).
3. 23:31:55.83: two `SaveThread` threads run, then `DB00706C` (85 MB) and a
   series of 840x672 art archives load. Run 3 (section 11) shows the same
   sequence right after the user confirms a unit: the game saves the selection
   when a battle starts, then loads the VS / loading screen and the units. So in
   this boot the battle with 80035 was started again (the save had left the
   cursor on it).
4. 23:31:56.196-.205: the archives of unit 80035 (asset row of 80035, columns
   c02-c07 and c10): `A19C86F3` (data, 75 316 bytes), `128DFD57`, `0005EFF5`,
   `D2F388A3`, `7E457FF8`, `3DDB4FE2`, `0339403C`. Nothing else opens after them.
5. 23:31:56.212: `SignalHandler: Unhandled Exception code 0xc0000005 at
   0x58847a0` (access violation).

`0x58847A0 - 0x5460000 = 0x4247A0`: text address `0x4247A0` in the IDB, inside
`sub_424680`.

### 10.3 Code path (IDA)

The battle load reads each player's unit data. (Hovering a unit in the select
does not: in run 3 no archive of the asset table opened between the select
opening at 00:00:56 and the confirm at 00:01:05, section 11.1.)

1. `sub_6E3620` (size `0x1AA7`) is the unit data loader, one step of the
   function table at `0x1254B10` (`0x6E2EE0`, `0x6E35D0`, ..., `0x6E3620` at
   `0x1254B28`, `0x6E5110`) that follows the vtable of
   `GAM::CResourceManagerVSTG` (`0x1254AD0`). At `0x6E4D9F` it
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

The stock select never lists these three, so the stock game never loads them as
a player unit. 80311 (the
`boss_list` row also named "Extreme Gundam (Dystopia Phase)") is a separate unit
with a version 2 table and stays in the mod.

### 10.5 Fix in the mod

`mbon_roster_mod.py plan` reads member 4 of every candidate's data archive
(`container_payload`, `voice_table_version`) and leaves out every unit whose first
big-endian word is not 1 or 2 (`VOICE_TABLE_VERSIONS`). Output of the rebuilt
plan at that point (section 11.6 has the current build): `143 units: {'default': 39, 'zako': 68, 'boss': 36}` and `left out, member 4
of the data archive is not a voice table: [80034, 80035, 80121]`.

Rebuild (2026-10-27): the four packages re-extracted from the stock archives
(`mbon_tool init <game> E:\XB\mbon_mod <hash> --overwrite` for `DFD38C70`,
`C5E73FE8`, `367CF942`, `1212B83E`), `build`, `repack --mod-root
E:\shadps4\PKG\CUSA15006\mod`, then the mod `DFD38C70.bin` extracted again and
compared with the stock one: each of the 7 members holds the stock rows plus 143,
none of the three units. The text archive loses `S801201`, which only 80121
needed.

### 10.6 Why it crashed again after the reboot

The system save remembers the free battle selection (record 0 of save block
`948563D4`) and the select opens with the cursor on that unit. After run 1 the
record was `(80035, 0, 101, 1)`; confirming it again started the same battle load
and the same crash (10.2 item 3). A first version of this page said the select
preview itself loads the unit; run 3 disproved that (hovering loads no unit data).
The save is encrypted (xorshift128 XOR + HMAC-SHA384); format, decryption method
and tool: [`mbon-system-save.md`](mbon-system-save.md). The recent-units history
(block `26ADCC2E`) did not hold 80035.

### 10.7 Repair of the save

Backed up to `E:\shadps4\user\home\1000\savedata\CUSA15006_backup_20261027`, then
`tools/mbon_save.py replace-unit ... 80035 1011` on `memory.dat` and
`sce_backup\memory.dat` ([`mbon-system-save.md`](mbon-system-save.md) section
10). Decoded payloads before and after differ only in the unit id and the fourth
word of record 0. In the light of run 3 the repair moved the cursor away from
80035; booting itself never needed it.

### 10.8 Run 2 (after the fix)

shadPS4 log of 23:53:27: the game boots with the repaired save and no crash; the
user picked 80311 (boss "Extreme Gundam (Dystopia Phase)"); the battle starts
(`CBattleApp::CBattleApp() -- BATTLE_APP` at 23:54:20, battle messages until at
least 23:57:20, the game still running at that point). The save written at
23:54:10 holds `(80311, 0, 101, 1)` in record 0 (seed `68708432`). Like 80035
before, the boss record has 1 in word 4; 1011 records have 0.

## 11. In-game runs 3-4: endless battle load of battleships (and NPCs), traced and fixed

### 11.1 Report and log (2026-10-28)

User in-game test: picking a battleship hangs on the loading screen forever; no
crash. shadPS4 log of 00:00:31:

| Time | Event |
| --- | --- |
| 00:00:54-00:00:56 | menu, then the unit select (`28DDDC1E`, `ADB0F8BF` and art archives) |
| 00:01:00.72-.87 | stage select (about 60 archives of 115 808 bytes) |
| 00:01:04.89-.94 | back to the select group (`28DDDC1E` ... `ADB0F8BF`) |
| 00:01:05.27 | the save is written (`memory.dat` modification time); its record 0 is `(60011, 0, 101, 2)` |
| 00:01:05.41 | `DB00706C` (85 MB) and the 840x672 art archives of the VS / loading screen, among them `775FF5F0` (`ms_vs_l_unknown`, 60011's left art) |
| 00:01:05.589-.596 | unit 60011 (White Base): c02 `65B1A893` (95 348 bytes), c03 `D6A0D337`, c04 `4C61370C`, c05 `16DEA6C3` (8 061 392), c06 `3333338E`, c07 `70AD0394` |
| 00:01:05.639-.660 | unit 27031 (the opponent): c02-c07 and c10 |
| 00:01:05.669-.738 | non-unit archives `90474CCF`, `C9E0D2BB`, `FF29CD96`, `82E02309`, `89EB4F27` (8.6 MB), `6A6A4068`, a `.nus3audio` |
| 00:01:05.738 | first `[Kernel.Vmm] <Error> (Game:Main) memory.cpp:271 Allocate: Unable to find free direct memory area: size = 0x100000` |
| until the user closed it | the same error, `Skipped ~1300 duplicate messages` per 5 seconds (about 260 per second, 4 per 60 Hz frame); nothing else is loaded |

Archive-to-unit mapping: every opened `archives/XX/HASH.bin` was looked up in the
14 archive columns of the eboot asset table (`mbon_roster_mod.read_asset_table`).

### 11.2 What fails

* `0x100000` is the engine's page size: `sub_95BA0` sets `qword_1622240 =
  0x100000` and the page count from `sceKernelGetDirectMemorySize`.
* `sub_96420(pages, kind, ...)` (callers: the heap growth `sub_94F90`,
  `sub_94710`, `sub_93C70`, `nu::Instance::vptr_write0`) hands kinds 1 / 2 to
  `sub_95D00`, which takes direct memory page by page with
  `sceKernelAllocateDirectMemory(0, size, 0x100000, 0x10000, ...)`. When a page
  fails it releases every page it took for the request
  (`sceKernelCheckedReleaseDirectMemory`) and returns 0.
* So every logged error is the last page of a request that does not fit in the
  free direct memory, and the request is repeated 4 times per frame without end.
  The game does not crash because nothing dereferences the failed allocation;
  the loading screen waits for it.

The shadPS4 log only shows the failing page, so the request itself was traced
with an emulator diagnostic (11.4).

### 11.3 First reaction: battleships left out (superseded)

Before the trace, the 10 battleships were left out by their class flag: the eboot
unit class table `0xF0BF80` (361 `{id, flags}`) gives 1 to the 210 player units,
2 / 4 to bosses, 8 / 16 to NPCs, `0x40` to 89011 and `0x20` to exactly
60011-60101, and their data archives have the NPC layout rather than the player
one (data FHM file sizes, `mbon_tool extract` `001.bin` ... `010.bin`):

| Unit | Sizes |
| --- | --- |
| 1011 (player) | 1508, 3316, 16, 572, 9056, 836, 4820, 10820, 912, 15424 |
| 27031 (player) | 1988, 12084, 16, 856, 12480, 2128, 13700, 14120, 1320, 38052 |
| 80311 (boss, run 2 played it) | 1508, 3540, 16, 572, 8016, 768, 4820, 40520, 1048, 76688 |
| 70011 (NPC) | 1508, 596, 16, 572, 6064, 156, 24, 320, 640, 68 |
| 60011 (battleship) | 2868, 596, 1032, 1424, 6064, 156, 980, 15320, 1048, 68 |

Neither fact was the cause; the trace below found it, and the exclusion was
removed again.

### 11.4 Trace: who holds the direct memory

Emulator setup of the user's game: `isNeo: true`, `isDevKit: true`, so shadPS4
gives 7936 MB total and `SetupMemoryRegions` logs `flexible size = 0x1c000000,
direct size = 0x1d0000000` (7424 MB direct, about 2 GB more than a retail PS4
Pro). The battleship still exhausted it, so the request had to be far larger than
any unit needs.

Diagnostic build of shadPS4 (`E:\research\shadps4`, branch `mbon-dmem-trace`, file
`src/core/libraries/kernel/memory.cpp`; the launcher's selected version is that
tree's `Build\x64-Clang-Release\shadps4.exe`):

* Every `sceKernelAllocateDirectMemory` records `{physical address -> size, guest
  call stack}`; `sceKernelReleaseDirectMemory` / `sceKernelCheckedReleaseDirectMemory`
  drop the records in the released range.
* Guest call stack: the return address plus a scan of up to 64 KB of the stack
  above the HLE frame for values inside the eboot module that sit right after a
  `call` (`E8 rel32` or `FF /2` with any ModRM / SIB / displacement form, optional
  REX). The game omits frame pointers in many functions (for example
  `CBattleFlowInitPhase::vf6` addresses locals through `rsp`), so an `rbp` chain
  walk would not work.
* Every candidate page is checked with `VirtualQuery` (committed, readable, no
  guard) before its bytes are read. The first build lacked this check and crashed
  at `movzbl -0x5(%r11)` (`shadps4.exe` RVA `0x225A26`, image base
  `0x700000000000`) on a stack value that pointed into an unmapped gap of the
  eboot range (log kept as `shad_log_mbon_dmem_trace_scan_av.txt`).
* On the first three allocation failures it logs the failed request, the direct
  memory by type (`MemoryManager::GetDirectUsageByType`, new), the largest free
  block and the 12 call stacks that hold the most memory.

Result (log `shad_log_mbon_dmem_trace_battleship.txt`, 2026-10-28 00:26:14, White
Base selected):

```text
dmem trace #1: failed len=0x100000 range=[0x0, 0x1d0000000) alignment=0x10000 type=0
  callers: eboot+0x95e05 <- 0x96510 <- 0x94755 <- 0x99c78 <- 0x950cf <- 0x94e68
           <- 0x6e2dd2 <- 0x6f8935 <- 0x9a396 <- 0x94dbc
free = 0x0f0000, allocated = 0x106100000 (4193 MB), mapped = 0xc9e10000 (3230 MB)
4351 live allocations, 7423 MB by 45 call stacks:
  4177 MB in 4177 allocations: (the same stack as the failed request)
  2048 MB in 1 allocation:     eboot+0x685a80 (NU::Draw::RequestInitialState)
  1024 MB in 1 allocation:     eboot+0x685999 (NU::Draw::RequestInitialState)
  37 MB, 18 MB, 18 MB, 10 MB, ... (ordinary heaps)
```

The 3 GB of `NU::Draw` are the game's boot-time GPU pools. The 4177 MB are the
pages of the one request in progress: `sub_95D00` takes 1 MiB pages until none is
left, fails, frees them all and is called again. The game code at the top of that
stack is `sub_6E2970` (return `0x6E2DD2`) called from
`GAM::CInstanceHandle_FrameworkHud::vf4` (return `0x6F8935`).

### 11.5 Root cause: the HUD loads asset column c12 without a check

`sub_6E2970(out, manager, archive_hash, flags, ...)` acquires one archive for the
resource manager (`GAM::CResourceManagerVSTG`):

1. It classifies the hash by the asset column it appears in (`v17`: 1 = list
   `qword_F121D0`, 2 = c02, 3 = c07, 4 = c08, 5 = c09, 6 / 7 = the hashes
   `EFDF0BC6` / `E3EA0E88`, 8 = c03, 9 = c04, 0 = anything else) and picks the
   class's budget entry in `qword_1254AF0` (24 bytes per class).
2. It looks the hash up by binary search in the sorted archive size table at
   `qword_1E4F608` (`+4` count, hashes from `+0x10`, then 8-byte `{size, size}`
   records; `flags & 1` picks which word). **When the hash is not found the size
   stays `0xFFFFFFFF`.**
3. Unless the manager uses pooled slots (`byte [manager+0x5158]`) and the class is
   1, it calls `j_memalign(16, size)` (`0x6E2DC5`, return `0x6E2DD2`). With
   `0xFFFFFFFF` that is a 4 GB request.

`GAM::CInstanceHandle_FrameworkHud::vf4` (`0x6F6CA0`) sets up the battle HUD. For
five unit ids (one picked at `0x6F7846` from `[r13+0xAC+4*n]`, then
`[r13+0x174]`, `+0x178`, `+0x17C`, `+0x180`; a zero id is skipped) it searches
the asset table for the row (`0x6F7857`, `0x6F8993`, `0x6F8A1E`, `0x6F8AAE`,
`0x6F8B3E`), loads `[row+0x30]` (column **c12**: `0x6F891D`, `0x6F89B6`,
`0x6F8A46`, `0x6F8AD6`, `0x6F8B69`) and calls `sub_6E2970` with it. There is no
test for `0xFFFFFFFF`.

c12 holds a one-file FHM with a `KPKP` table: the pilot cut-in lip-sync table
(cue id -> mouth movement, [`pilot-voice-port.md`](pilot-voice-port.md)). Survey of
the asset table (column c12, 356 rows):

| c12 | Units |
| --- | --- |
| `KPKP` archive with rows | the other player units, the bosses, battleship 60101 (214 archives) |
| empty `KPKP` (16 bytes, 0 rows) | 30011 (a playable unit, `E21416F4`), 80032, 80034, 80035, 80121 (5 archives) |
| empty FHM | the 24 dummy units |
| `0xFFFFFFFF` | the 97 NPCs (70xxx, 71xxx) and the battleships 60011-60091 |

The stock game never makes an NPC or a battleship a battle participant, so it
never hits this path. In the mod, picking one of these 106 units makes the HUD ask
for archive `0xFFFFFFFF`, the size lookup fails and `memalign` waits for 4 GB that
no PS4 has. The same happens on hardware (less memory still), so this is not an
emulator issue and the emulator is not changed for it.

### 11.6 Fix: give those units the empty lip-sync table

`tools/mbon_eboot_mod_loader.py` (which already builds the mod-folder eboot) now
also fills the asset table: every row whose c12 is `0xFFFFFFFF` gets the c12 of
unit 30011 (`E21416F4`), after checking that this archive is a one-file FHM whose
`KPKP` table has 0 rows. A playable unit of the stock game already uses that
empty table, so the HUD's handling of it is exercised by the stock game; the NPCs
have pilot 0 and no voice, so a non-empty table would never be used anyway.

```text
HUD lip-sync: c12 of 106 units set to E21416F4 (unit 30011)
installed eboot sha256 2faf0aca5e71c99fb1a7dda5922d02e7e2dd0134dd9ef30a77d8c5ec6915b6a9
```

The installed eboot differs from the stock one in 693 bytes: the loader block and
106 four-byte table cells (424 bytes). The battleship exclusion was removed from
`mbon_roster_mod.py`; the rebuilt mod adds 143 units again (`DFD38C70.bin`
1 403 199 bytes).

### 11.7 Run 4 (after the fix)

User in-game test, shadPS4 log of 00:32:21 (the diagnostic build, no `dmem trace`
line, no memory error, no crash):

| Time | Event |
| --- | --- |
| 00:32:50.27 | unit data 60011 (White Base), 00:32:50.34 opponent 21071 |
| 00:32:50.83 | `E21416F4` (the empty lip-sync table) opened |
| 00:32:59.68 | `CBattleApp::CBattleApp() -- BATTLE_APP` (battle starts) |
| 00:33:54.20 | `CBattleApp::~CBattleApp()` (battle ends normally) |
| 00:34:04.44 | unit data 60041, opponent 20031; `E21416F4` opened at 00:34:04.83 |
| 00:34:13.85 | second battle starts |

NPCs (70xxx / 71xxx) go through the same HUD path and get the same fill; no NPC
battle is in this log yet. The save after run 4 holds `(60041, 0, 101, 1)` in
record 0.


## 12. Reproduction notes (local)

Analysis scripts and dumps under `tmp/mbon-roster/` (gitignored); the unit-port
research it builds on (asset table, roster, IDB) is in `local-note/mbon-unit-port/`
(local only).
