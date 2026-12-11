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

## Leads

- **B1** Run the motion-usage method on MBON: decompile all MBON MSC (the
  unit-port corpus) and match motion hashes per unit, as done for OB.
- **B2** Compare the MBON unit table with its roster and the 146-entry
  inventory to find rows with no data, as in
  [exvs2-vs2-xb-ob.md](exvs2-vs2-xb-ob.md) section 1.1.
