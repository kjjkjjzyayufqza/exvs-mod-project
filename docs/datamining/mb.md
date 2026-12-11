# Maxi Boost (arcade) data mining

Prior work indexed, 2026-12-11. Index: [README.md](README.md).

Maxi Boost research so far lives outside this repository (the MB research
workspace and a local stage-name report). Findings from it that belong to
this project's questions:

## Stages

- `SStageList` (child 3 of list-table pack `EB3A9691`) has 64 records, ids
  0-63 (an earlier count said 63). The
  select-image slot of the hidden boss stages and of the unused id 63 points
  at the 4×4 placeholder tiles; every other record shows its own stage.
- Conquest arenas (ids 39-62) carry placeholder "Side 7" name banners; their
  type comes only from the select image and their environment from the sky
  panorama.
- Across the 21 versions that ship `EB3A9691`, `SStageList` changes once:
  patch 1.35 sets stage id 2's random weight to 0.

## Tables with test or unfinished names

The same list-table pack holds 71 named tables in its newest copy (patch
7.10), among them `SCharacterEnemyList`, `dummy_ghost_data`,
`dummy_ghost_dpl`, `msedit_list`, `skill_id_list` and the `conquest_*`
tuning tables. Each child is `u32 name offset` (= 8 + count x record size),
`u16 count`, `u16 0`, the records, then a string pool holding the table name;
52 of the 71 decode with that layout, 19 (route tables and others) use
another.

Decoded (M1, M2; E1, patch 7.10):

- `SCharacterList` 167 x 156 B (player ids 1011-39011); `SCharacterEnemyList`
  97 x 68 B with ids in a separate space: 9 in `6xxxx`, 59 in `7xxxx`, 29 in
  `8xxxx` (80011-80301). No id is in both lists, so the enemy list is the
  NPC / boss roster, not a hidden copy of player units. A field set on all 29
  `8xxxx` rows and on 1 other row suggests `8xxxx` are the bosses (in MBON's
  numbering 80301 is Extreme Gundam Mk-II); the field meaning is not proven.
- `dummy_ghost_data` 165 x 68 B and `dummy_ghost_dpl` 165 x 20 B, the same
  row count.
- `msedit_list` 4 x 88 B: small values only (4/3/2 and a run of 100), no unit
  or skill ids; what reads it is unknown.
- `skill_id_list` 56 x 20 B: skill ids 1-56, grouped in threes, with type
  hashes and 15 rows that point back to earlier rows; structured like live
  data, but no reader is proven.

Output: `D:\exvs_research\mb\list_tables.json`.

## Movies

The 60 encrypted STREAM PAC files are PAMF movies; the cipher is solved and
all 60 convert to MP4 (tool in the MB research workspace).

## Native pass (2026-12-11, E2)

`GAME_final.elf` keeps the standard arcade test menu (display, sound, input,
card reader, HDD tests, `testmode.dat`) and a `DEBUG INFO` entry; no
developer menu, test mission or test unit string was found. Output:
`D:\exvs_research\mb\ida\debug_strings.json`.

- **Movie table (D2).** All 60 STREAM movie hashes sit in one `.rodata`
  table at `0xF69F4C`: 60 records of (stream hash, movie id), ids 260-293.
  The ids appear in two runs (31 and 29 records), so most movie ids have two
  streams (two variants of the same scene); 0x117 and 0x118 have one each and
  ids 0x119-0x11B none. Every stream is registered, so no movie is orphaned
  at the executable level. Which run is chosen, and which ids the
  conquest tables (`movie_id` column, `check_movie_release`) request, was not
  traced.
- **List tables (D1, partial).** The list-table pack `EB3A9691` is one of 12
  boot packs registered in a static table (hash at `0x153E5E8`, loader
  `sub_1E7EB0`); its load callback `sub_1E76A4` stores the pack pointer at
  manager `+0xBC`. The table names (`SStageList`, `SCharacterEnemyList`,
  `msedit_list`, ...) do not occur in the ELF: consumers address tables by
  child index through virtual calls, which this PPC64 IDB does not resolve
  (TOC addressing). Per-table consumers remain open.

## Leads

- **M1** (done: the two lists have disjoint id spaces.) Name the enemy-list
  fields to confirm the boss flag.
- **M2** (decoded; readers unknown.) Trace the readers in the executable
  once the PPC TOC references are resolved (D1).
- **M3** (partly done: every movie is in the movie table.) Read the conquest
  tables' `movie_id` column to see which movie ids a mode can request.
