# Maxi Boost (arcade) data mining

Prior work indexed, 2026-12-11. Index: [README.md](README.md).

Maxi Boost research so far lives outside this repository (the MB research
workspace and a local stage-name report). Findings from it that belong to
this project's questions:

## Stages

- `SStageList` (child 3 of list-table pack `EB3A9691`) has 63 records. The
  select-image slot of the hidden boss stages and of the unused id 63 points
  at the 4×4 placeholder tiles; every other record shows its own stage.
- Conquest arenas (ids 39-62) carry placeholder "Side 7" name banners; their
  type comes only from the select image and their environment from the sky
  panorama.
- Across the 21 versions that ship `EB3A9691`, `SStageList` changes once:
  patch 1.35 sets stage id 2's random weight to 0.

## Tables with test or unfinished names

The same list-table pack holds 74 named tables, among them
`SCharacterEnemyList`, `dummy_ghost_data`, `dummy_ghost_dpl`, `msedit_list`,
`skill_id_list` and the `conquest_*` tuning tables.

## Movies

The 60 encrypted STREAM PAC files are PAMF movies; the cipher is solved and
all 60 convert to MP4 (tool in the MB research workspace).

## Leads

- **M1** `SCharacterEnemyList`: compare with `SCharacterList` for enemy-only
  units and bosses.
- **M2** `msedit_list`, `skill_id_list`: decode the records and check whether
  any shipped mode reads them.
- **M3** Movies: match each of the 60 movies to a caller; list the ones no
  code or table names.
