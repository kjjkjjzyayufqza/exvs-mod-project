# Gundam Versus (PS4) data mining

Id-table pass, 2026-12-11. Index: [README.md](README.md).

Source: the GVS id table as already extracted for the GVS → OB port work
(638 rows with pack-existence flags for the model, effect and sound packs;
the param, MSC and motion columns were not part of that extract). Output:
`D:\exvs_research\gvs\id_table_presence.json`. Evidence grade E1.

## Rows by range

| Range | All three packs present | Some present | None present |
|---|---:|---:|---:|
| Main series | 124 | 38 | 4 |
| Assist `5xx` | 244 | 27 | 29 |
| Boss `6xx` | 15 | 0 | 5 |
| Mob `7xx` | 106 | 10 | 20 |
| `9xx` | 0 | 16 | 0 |

## Registered rows without assets

- **Main series:** 2006001 (Hambrabi), 5004001 (V Gundam), 33003001
  (AGE-3), 33007001 (Legilis). GVS registered these ids with no data; all
  four are playable in EXVS2 data.
- **Bosses:** 601004001 Gallop, 608002001 Apsalus III, 617001001 α Azieru,
  643001001 Graze Ein, 647001001 `647colony_001rincrs_001`. Graze Ein
  later became an OB boss; the other four are still data-less in OB
  ([exvs2-vs2-xb-ob.md](exvs2-vs2-xb-ob.md) section 1.1): these slots
  have been reserved since GVS.
- **Mobs (20)** and **assists (29)**: ids in
  `D:\exvs_research\gvs\id_table_presence.json` (`anyPresent: false`).

## Native pass (2026-12-11, E2)

GVS's eboot carries the debug LAN battle menu strings (`(debug) LAN BATTLE`,
`(debug) LAN BATTLE ROOM [CLIENT]`, used by `sub_872120`, `sub_872420`,
`sub_872790`) and the unreferenced text key `TXT_MENU_MS_DEVELOPMENT_TREE`,
both later inherited by MBON. Output: `D:\exvs_research\gvs\ida\debug_strings.json`.

## Roster (G1, E1)

The selectable roster is `012list/character_list` (`DFD38C70`, 13 members
for the release schedule, 132 rows each, keyed by the plain unit id). All
124 complete main-series rows are in it: GVS has no complete but hidden
main-series unit. Eight roster rows lack assets: the four no-data rows above
plus `15012001` (RGZ-95), `33008001`, `50001001` and `50002001` (partial).
An unnamed column (`0x869F08CE`) is 0 on those eight and on three complete
rows (22004001, 22005001, 101002001) and 1 on the other 121; if it is a
selectable flag, those three are the hidden candidates (not verified).
Output: `D:\exvs_research\gvs\roster_split.json`.

**Cross-title:** GVS and OB share the Character ID table, hashes included.
12 of OB's 17 data-less main-series rows and 11 of its 15 data-less bosses
are complete GVS units (the 12 main rows are in this roster), so EXVS2's
"units with no data" are mostly GVS units whose packs EXVS2 never imported
([exvs2-vs2-xb-ob.md](exvs2-vs2-xb-ob.md) section 1.1).

## Mission scripts (G3, E1)

The 295 mission script packages named by `051mission/sceneidtable` were
scanned for every id of the id table (MSC literals are big endian; no
little-endian hit). 350 of the 638 table ids occur in at least one mission:
main 121 / 165, `5xx` 108 / 300, `6xx` 15 / 20, `7xx` 105 / 136, `9xx`
0 / 16.

- No mission names an id whose row has no assets. One mob with partial
  assets, 701007001, appears in 21 missions.
- The five `6xx` rows no mission names are exactly the five boss slots
  without assets (Gallop, Apsalus III, α Azieru, Graze Ein,
  `647colony_001rincrs`): reserved slots with no mission, no data.
- 31 `7xx` rows are named by no mission (among them the runs 733016001-
  733024001, 747001001-747005001 and 748001001-748003001).
- 55 sceneidtable rows (R011, R012 and the `900DEVELOP*` developer scenes)
  point at archives that do not ship, so their spawns are unknown.
- A byte match shows that a script carries the id, not that it spawns it.

Output: `D:\exvs_research\gvs\mission_spawn_ids.json` (per scene key, ids by
range).

## Leads

- **G1** (done, see "Roster".) Remaining: name column `0x869F08CE` and
  read it per release-schedule member.
- **G2** Run a motion-usage pass on GVS packs. GVS archives use the PS4 FHM
  layout (`gvs_tool`), so `fhm2d_reader.py` does not read them; extend the
  GVS reader's CLI rather than writing a second parser.
- **G3** (done, see "Mission scripts" above.) Remaining: decompile the
  scripts to tell spawn calls from other uses of an id.
