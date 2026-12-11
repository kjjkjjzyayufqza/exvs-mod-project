# Maxi Boost ON (PS4) data mining

Prior work indexed, 2026-12-11. Index: [README.md](README.md).

MBON's non-player units were already inventoried and their moves recorded
during the MBON NPC / boss work (local notes, not committed): 146 entries,
39 bosses and mobile armors, 10 warships and 97 NPCs, each with its MSC and
param archive hashes, action-selection architecture and per-unit move
records. Committed references: `docs/mbon-native/README.md` (native class
dump), `docs/mbon-gvs/mbon-roster-mod.md`, `tools/mbon_hidden_moves.py`.

Cautions carried over from that work:

- An empty 68-byte action table can sit next to a complete script-driven
  moveset; table size says nothing about how many moves a unit has.
- Several entries were repaired structurally during the mod work; a repaired
  header does not restore missing moves, and some entries still lack action
  resources.
- An input path must be traced before a move is called AI-only.

## Native pass (2026-12-11, E2)

Database: the rebased MBON eboot IDB (`local-note`, local only).

- **Unit table versus data (C1).** The eboot's unit asset table (file offset
  `0xF10E60`, 356 rows of 60 bytes, recorded in the local unit-port notes)
  lists 356 units, and every one has a decompiled MSC in the unit-port
  corpus: MBON has no registered-but-empty rows like OB's. All 257 unit tags
  in `docs/mbon-native/class-catalog.tsv` map to a table row, so there are no
  unit classes without a unit either.
- **Debug and test features (C2).** The eboot still builds a debug LAN battle
  menu: the strings `(debug) LAN BATTLE` and `(debug) LAN BATTLE ROOM
  [CLIENT]` are written into a menu item by virtual methods (`sub_4B52A0`,
  `sub_4B5770`, `sub_4B5E70`; vtable data at `0x123A648`), next to a
  `[DEBUG] 1st:` .. `4th:` result printer (`sub_4BC810`), a
  `SOutgameDataSource_DebugSelector` HUD source (out-game HUD id 12003) and
  `CFwkSeqDebugBaseInfoForRelease`. The text key
  `TXT_MENU_MS_DEVELOPMENT_TREE` exists with no reference. GVS's eboot has
  the same debug LAN battle strings and the same unreferenced key (see
  [gvs.md](gvs.md)), so they are inherited.
- Output: `D:\exvs_research\mbon\ida\debug_strings.json`,
  `D:\exvs_research\mbon\classes_without_unit.json`.
- **Debug LAN battle screens (B3).** The three menu functions are virtual
  methods of HUD creator classes in an anonymous namespace:
  `SCreater_kHUDID_ST_LANBATTLE_TOP` (HUD 11300, `sub_4B52A0`: title plus
  "(debug) create room" / "(debug) find room"),
  `SCreater_kHUDID_ST_LANBATTLE_CREATE_ROOM` (`sub_4B5370`, with an option
  table of "(debug) 1on1 / 2on2 / 3on3" and "(debug) free / shuffle / fixed")
  and `SCreater_kHUDID_ST_LANBATTLE_ENTRANCE` (HUD 11302, `sub_4B5770`: "LAN
  BATTLE ROOM [HOST]" / "[CLIENT]"). The static initializer `sub_C15D0`
  registers them in the HUD creator switch `sub_43F7C0` (cases 11300,
  11302). No code in the eboot requests these HUD ids by constant and no eboot
  data holds them, so the screens are either opened from game data (not
  searched) or unreachable. The room setup lists a 3on3 team size next to
  1on1 and 2on2.

## Motion usage (C3, E1)

`tools/datamine/mbon_motion_usage.py` reads the eboot's unit asset table and
every unit's motion, param and main-script archive. 356 units, 35,265
unit-motion pairs (a motion archive shared by several units counts once per
unit; 24 units have an empty motion archive):

- 29,580 motions are named by the unit's own main script, 5,677 only by its
  param archive (action table), 8 only by another unit: three NPC rows
  (`71101`, `71151`, `71291`) share a motion archive with eight other NPCs and
  do not use 2-3 of its clips themselves.
- **No motion is unreferenced.** MBON has nothing like OB's 130 orphan
  clips; every clip in every unit archive is addressed by a script or table.

Output: `D:\exvs_research\mbon\motion_usage.json`.

## Leads

- **B1** (done: motion usage above.)
- **B2** (done above: no data-less rows.)
- **B3** Search the MBON GUI / flow data for HUD ids 11300-11302 to find the
  entry to the debug LAN battle screens, if any.
