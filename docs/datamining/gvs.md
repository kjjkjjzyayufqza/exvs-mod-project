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

## Leads

- **G1** Read the GVS roster with `gvs_tool` and split the 124 complete main
  rows into playable and hidden, as for EXVS2.
- **G2** Run a motion-usage pass on GVS packs. GVS archives use the PS4 FHM
  layout (`gvs_tool`), so `fhm2d_reader.py` does not read them; extend the
  GVS reader's CLI rather than writing a second parser.
- **G3** GVS mission scripts (`docs/mbon-gvs/mission-scripts.md`): list the
  boss and NPC ids each mission spawns, then compare with the id table.
