# B7 research — unnamed table words

Date: 2026-10-18. Package: B7. No column was renamed. A hash match is a candidate only. This note renames nothing, because no candidate has both an EXVS2 field hash and a GVS row width and value range that agree.

Measured on `tmp/gvs-ws/ws` (2026-10-18). Record tables are magic `A9 B8 AB CE`. Field tables are magic `A9 B8 AB CD`. EXVS2 field hashes were the 879 names in the command pools under `src-tauri/src/format` (the same pools `gvs/tables.rs` `vs2_names` uses). None of the hashes below is in those pools, and none is the CRC-32 of an EXVS2 pool name (`COST` checks as `0x2EB37948`).

Record columns have no field hash. "EXVS2 same hash" is "no" for every offset below.

## Stage list flags — named already

Schema `stage_list`, archive `0xCE74091E`, member 0, record, 70 rows, row `0x34`. Every word is already a schema column. `+0x08` and `+0x2C` are text and cover `+0x0C` and `+0x30` (both zero). No unnamed flag remains.

| Key | Current label | EXVS2 same hash | Result |
| --- | --- | --- | --- |
| `+0x10` | `in_select` | no | Named. IDA `sub_802C40` in `schema.rs`. Values are 0 (53 rows) or 1 (17). |
| `+0x14` | `in_select_alt` | no | Named. IDA `sub_802A10`. Values are 0 (55) or 1 (15). |

`+0x18` is `select_icon_index` (0..28), not a flag. Left as it is.

## Title plate kinds — still unknown

Schema `title_plate_table`, archive `0xC8A33B52`, member 0, record, 522 rows, row `0x30`. Named words stay: `+0x00` `id` (equals the row id, 522/522), `+0x08` `unit_id`, `+0x10` `plate_archive`, `+0x14` `title_text`, `+0x20` `text_2`. Text covers `+0x18` and `+0x24` (both zero).

| Key | Current label | EXVS2 same hash | Values | Result |
| --- | --- | --- | --- | --- |
| `+0x04` | none (`+0x04`) | no | 0×3, 1×484, 4×4, 5×2, 6×11, 7×6, 8×12 | still unknown |
| `+0x0C` | none (`+0x0C`) | no | 0×414; 27 other values, each on 4 rows | still unknown |
| `+0x1C` | none (`+0x1C`) | no | 0×133, 1×131, 2×137, 3×121 | still unknown |
| `+0x28` | none (`+0x28`) | no | 0, 1, 5, 10, 15, 30, 33, 50, 100, 500, 1000 | still unknown |
| `+0x2C` | none (`+0x2C`) | no | 0 in all 522 rows | still unknown |

No IDA reader and no GVS string names these words. The small ranges are not enough to invent a kind name.

## Trial set columns — still unknown

Archive `0x11B8D5D8`. `+0x00` is `id` and equals the row id on every row. `trial_set_2` and both members of `trial_set_3` (members 3 and 4) also name `+0x0C` `id_list` (text; `+0x10` is the high half and is zero).

`docs/mission-research/exvs2-ob-triad-mission-architecture.md` §11.1 describes the OB legacy trialset in prose (30 live rows of 256, level 1..4, a zero word, depth 4..8, node counts). GVS `trial_set_0` has the same 30/256 live rows (`+0x04` != 0), and on those rows `+0x0C` is 1..4, `+0x10` is 0, `+0x14` is 4..8, `+0x18` is 5..19. That prose is not an offset map and not a field hash. `+0x04` on the live rows is 1..14, which does not match the prose "category 0..3". Not renamed.

| Schema | Row | Key | Current label | EXVS2 same hash | Result |
| --- | --- | --- | --- | --- | --- |
| `trial_set_0` | `0x38`, 256 rows | `+0x04` `+0x08` `+0x0C` `+0x10` `+0x14` `+0x18` `+0x1C` `+0x20` `+0x24` `+0x28` `+0x2C` `+0x30` `+0x34` | none (offset) | no | still unknown |
| `trial_set_1` | `0x30`, 177 rows | `+0x04` through `+0x2C` | none (offset) | no | still unknown |
| `trial_set_2` | `0x14`, 177 rows | `+0x04`, `+0x08` | none (offset) | no | still unknown |
| `trial_set_3` | `0x14`, members 3 (7 rows) and 4 (16 rows) | `+0x04`, `+0x08` | none (offset) | no | still unknown |

`trial_set_2` `+0x08` is 0 on all 177 rows. `trial_set_3` `+0x04` and `+0x08` are small positive integers (member 3: 1..10; member 4: `+0x04` 1..9, `+0x08` 1..4). Still not a name.

## Raw path ID floats — still unknown

Schema `raw_path_id`, archive `0x264D1CA7`, member 0, record, 208 rows, row `0x18`. `+0x00` is `file_name` (text) and covers `+0x04` (zero). `+0x00` is not the row id (0/208).

| Key | Current label | EXVS2 same hash | Values | Result |
| --- | --- | --- | --- | --- |
| `+0x08` | none (`+0x08`) | no | 0 on 188 rows; `0xC1200000` (-10.0 f32) on the 20 `.mp4` rows | still unknown |
| `+0x0C` | none (`+0x0C`) | no | 0 on all 208 rows | still unknown |
| `+0x10` | none (`+0x10`) | no | same pair as `+0x08` | still unknown |
| `+0x14` | none (`+0x14`) | no | 0 on all 208 rows | still unknown |

The other 188 rows are 183 `.nus3audio`, 3 `.jpg`, and 2 `.png`, all four words zero. EXVS2 `raw_path_id.rs` uses the same stride `0x18` and reads u32 pairs at `+0x08/+0x0C` and `+0x10/+0x14` as `param01_*` / `param02_*`. Those are not field hashes, and this tree does not show an EXVS2 value range of -10.0. The width matches. The name does not. Left as offsets.

## `090sound` mix tables — still unknown

Archive `0x8C428AF2`.

### `sound_mix_states` — member 1, record, 4 rows, row `0x18`

`+0x00` `id` equals the row id (4/4). OB `bgmstemstable.vgsht1` is also 144 bytes (`docs/exvs2-audio-voice-bgm-indexing.md`), which is this file's size, not a column name.

| Key | Current label | EXVS2 same hash | Values | Result |
| --- | --- | --- | --- | --- |
| `+0x04` `+0x08` `+0x0C` | none (offset) | no | 0 on 1 row; `0xFFFFFFD8` (-40 as i32) on 3 rows, same three words | still unknown |
| `+0x10` `+0x14` | none (offset) | no | 0 on all 4 rows | still unknown |

### `sound_cue_mix` — member 3, record, 65 rows, row `0x24`

`+0x00` `id` equals the row id, and all 65 ids are `stage_list` row ids. That does not name the other words.

| Key | Current label | EXVS2 same hash | Values | Result |
| --- | --- | --- | --- | --- |
| `+0x04` | none | no | 22 distinct values, not stage ids | still unknown |
| `+0x08` | none | no | two values, `0x32864FF0` ×56 and `0xF5B741EE` ×9 | still unknown |
| `+0x0C` | none | no | 300 on every row | still unknown |
| `+0x10` | none | no | 50 on every row | still unknown |
| `+0x14` | none | no | `0xFFFFFFF1` (-15) on every row | still unknown |
| `+0x18` | none | no | 0 on every row | still unknown |
| `+0x1C` | none | no | `0xFFFFFFF6` (-10) on every row | still unknown |
| `+0x20` | none | no | 0 on every row | still unknown |

### `sound_table_8` — member 8, field table, 33 rows, row `0x1C`, 7 fields, kind 1 (u32)

Schema `names` is empty. The editor label is the field hash.

| Hash | Offset | Current label | EXVS2 same hash | Values | Result |
| --- | --- | --- | --- | --- | --- |
| `0x1F071164` | `+0x00` | `0x1F071164` | no | 0 on all 33 rows | still unknown |
| `0x295F6990` | `+0x04` | `0x295F6990` | no | 0×2, `0x215A3072` ×1, `0xB85361C8` ×30 | still unknown |
| `0x680021F2` | `+0x08` | `0x680021F2` | no | 0 on all 33 rows | still unknown |
| `0x816384C7` | `+0x0C` | `0x816384C7` | no | 0 on all 33 rows | still unknown |
| `0x860E40DE` | `+0x10` | `0x860E40DE` | no | 14 distinct values | still unknown |
| `0xAD6687F8` | `+0x14` | `0xAD6687F8` | no | 30 distinct values | still unknown |
| `0xF664B451` | `+0x18` | `0xF664B451` | no | 0 on all 33 rows | still unknown |

## Voice resource record — still unknown

No schema id. Member 4 of `0x8C428AF2` is not a field or record table (`voice.rs`: version 2, 183 records, 84 bytes). The four words are `VoiceResourceRecord.tail` at `+0x44`, `+0x48`, `+0x4C`, `+0x50`. `docs/mbon-gvs/pilot-voice-port.md` marks them not traced. IDA was not open. No EXVS2 pool hash matches `0x54D8E029`, `0x466D4FC7`, or `0x867C24EC`.

| Offset | Current label | EXVS2 same hash | Values | Result |
| --- | --- | --- | --- | --- |
| `+0x44` | unnamed (`tail[0]`) | no | `0x54D8E029` on all 183 rows | still unknown |
| `+0x48` | unnamed (`tail[1]`) | no | 7 values; `0x466D4FC7` ×161 | still unknown |
| `+0x4C` | unnamed (`tail[2]`) | no | 0×182; `0x867C24EC` ×1 | still unknown |
| `+0x50` | unnamed (`tail[3]`) | no | 30×179; 20×4 | still unknown |

`voice.rs` is out of this package's edit list. The words stay in `tail`.

## Exit

| Column | Name or still unknown |
| --- | --- |
| `stage_list` `+0x10`, `+0x14` | named (`in_select`, `in_select_alt`), already in `schema.rs` |
| `title_plate_table` `+0x04`, `+0x0C`, `+0x1C`, `+0x28`, `+0x2C` | still unknown |
| `trial_set_0` `+0x04`..`+0x34` | still unknown |
| `trial_set_1` `+0x04`..`+0x2C` | still unknown |
| `trial_set_2` and `trial_set_3` `+0x04`, `+0x08` | still unknown |
| `raw_path_id` `+0x08`, `+0x0C`, `+0x10`, `+0x14` | still unknown |
| `sound_mix_states` `+0x04`..`+0x14` | still unknown |
| `sound_cue_mix` `+0x04`..`+0x20` | still unknown |
| `sound_table_8` the seven hashes above | still unknown |
| voice resource `+0x44`, `+0x48`, `+0x4C`, `+0x50` | still unknown (not a schema column) |

No `schema.rs` label changes. The schema test must fail if a still-unknown schema column gains a name.
