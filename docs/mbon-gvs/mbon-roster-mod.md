# MBON roster mod: every NPC, boss and battleship in the unit select

First MBON mod (2026-10-27). It makes the 146 non-playable units of PS4 MBON
(CUSA15006) that have data appear in the unit select with their names and
thumbnails. Workspace: `E:\XB\mbon_mod` (OB / GVS route-folder layout:
`012list\character_list`, `010localizedtext\system`, ...). The four rebuilt
archives go to the game's mod folder `E:\shadps4\PKG\CUSA15006\mod\XX\HASH.bin`,
which the patched eboot loads first ([`mbon-mod-folder.md`](mbon-mod-folder.md)).

Tool: `tools/mbon_roster_mod.py` (with `tools/vs2_table.py` for VS2 field tables
and `tools/mbon_ntxl.py` for MBON text files). Evidence: E2 (IDA on the MBON
eboot + data over every row); in-game run pending (section 9). User decisions:
reuse the original unit ids, no full-screen art, as few changes as possible.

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
* 146 are added: 36 bosses (all of `boss_list`), 68 NPC-class units (the 65
  `zako_list` rows plus 70201, 70371, 70411, which have the NPC flag but no row),
  and 42 player-class units (10 battleships 60011-60101, 28 NPCs 71011-71331,
  70491, 80034, 80035, 80121).

Names: the system text (`010localizedtext/system`, 6 languages) already holds
`F<stem>` (unit name) for 142 of them; stem = `SSUU0F` for unit id `SSUUF`
(`70011 -> F700101`). Missing and added: `F/S702001` Bug, `F/S703701` Nuclear
Missile, `F/S704101` Gaga, `F/S704901` Barun (names from descatal's BoostStudio
unit list, English in every language) and `S801201` (the short name of 80121,
copied from its `F801201` in each language).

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
| `DFD38C70` | `012list/character_list` (7 members) | +146 rows (186 -> 332) |
| `C5E73FE8` | `012list/zako_list` | `538A6909` := own right art in 65 rows; rows 70201 / 70371 / 70411 added |
| `367CF942` | `012list/boss_list` | `538A6909` := own right art in 36 rows |
| `1212B83E` | `010localizedtext/system` (6 members) | 9 keys added per language (9520 -> 9529) |

No image archive is written; every image field names an archive the game ships.
Rules per added `character_list` row (template: row 1011 of the same member):

* NPC / boss with its own list row: every field the list shares with
  `character_list` is copied (series excepted for NPCs, whose list has 0), fields
  the list lacks are 0, left art = right art.
* Player-class unit: the images of the unit whose English name is the same
  (80034 / 80035 take the boss art of 80201 / 80311, 71211 takes 42021, 71281 /
  71291 take 17041, 71301 takes 20111); otherwise the game's own
  `ms_vs_l_unknown` (`775FF5F0`) / `ms_vs_r_unknown` (`135D6C13`) silhouettes as
  left / right art and 0 elsewhere. Unit sound 0, pilot 0.
* Name keys `F<stem>` / `S<stem>`, profile key `MS_INFO_<stem>`, model number /
  weight / height `UNKNOWN` (the game's own value for units without a profile).
* `selectable` 1, DLC / unlock 0. Series: bosses keep their `boss_list` series,
  80034 / 80035 the series of their art donor (GUNDAM EXA), everything else
  `SERIES_100`. Rows of five after the last row of the series.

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

`build` refuses a `character_list` that already has the rows (re-extract with
`mbon_tool unpack ... --overwrite` first). Checks run on 2026-10-27: every field
table of the workspace and all 18 MBON text files rebuild byte for byte through
`vs2_table.py` / `mbon_ntxl.py check`; the four repacked archives extract back to
the edited members byte for byte.

| Mod file | Size |
| --- | ---: |
| `mod\DF\DFD38C70.bin` | 1 404 432 |
| `mod\C5\C5E73FE8.bin` | 79 064 |
| `mod\36\367CF942.bin` | 73 280 |
| `mod\12\1212B83E.bin` | 4 652 728 |

## 9. In-game test plan (pre-registered)

| # | Check | Prediction | Falsifier |
| --- | --- | --- | --- |
| 1 | Free Battle unit select | A "Maxi Boost ON" series page with battleships and NPCs in rows of five; bosses at the end of their series pages | Pages missing (mod file not loaded), crash on the select |
| 2 | Names | Unit names in every language; Bug / Nuclear Missile / Gaga / Barun in English | Blank or raw keys |
| 3 | Art on hover | Own art for NPCs and bosses, UNKNOWN silhouette for ships and most 71xxx | Gundam art (fallback) |
| 4 | Pick an NPC / boss / ship and start | The battle loads the unit | Crash at load |
| 5 | Play it | Unknown: NPC-class units may lack player controls, boost or HUD data | |

Known risks to watch: pilot 0 on the pilot / result screens, cost 0 for NPC and
boss classes (they are hidden in cost-filtered modes), duplicated `REPLAY_ID`.

## 10. Reproduction notes (local)

Analysis scripts and dumps under `tmp/mbon-roster/` (gitignored); the unit-port
research it builds on (asset table, roster, IDB) is in `local-note/mbon-unit-port/`
(local only).
