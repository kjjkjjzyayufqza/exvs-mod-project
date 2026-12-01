# Stark Jegan player unit: merge plan (2026-11-28)

Goal: merge a contributor's Stark Jegan branch (the NPC Stark Jegan turned into a
playable unit, with a Jegan assist) into the main OB mod tree as one playable unit,
pack it into the game mod folder and verify it in game. The machine-select
MOD INFORMATION card credits the contributor as "作者 神采飞扬".

Scope: Over Boost v27 data only. The branch is delivered as unpacked pack folders;
it carries no `character_id_table`, `strikertable`, cost table or sound table rows,
so registration is rebuilt here.

## 1. Identity (verified before any edit)

| Item | Value | Evidence |
|---|---|---|
| Playable unit id | `15013001` (series 15 UC, unit 013, form 001) | branch characterparam `unitNumericId`; branch model pack `characterid` item = 15013001 |
| Unit name / pilot | スタークジェガン / ロンド・ベル兵 | branch character_list row |
| Source of the branch | NPC Stark Jegan `715001001`, resource `715gndmuc_001stkjgn_001` | the six branch pack hashes equal the NPC's character_id_table row (CRC family of `715GNDMUC_001STKJGN_001`) |
| Assist source | Jegan striker `517701001` (`517gyakch_701jegan0_001`), re-skinned | assist characterparam `unitNumericId`; pack diff below |
| Series | UC (`seriesId` 928728014), as the contributor assigned it | branch row `indexInSeries` 8 = max + 1 of the contributor's list |

## 2. What the branch changed (diff against the vanilla packs in dplcache)

| Pack (NPC hash) | Change |
|---|---|
| Model `0xAAD64FA4` | 53 -> 66 items: second model (`nusktb`/`numatb`/`numshb`/`numdlb`), 3 textures, 4 HUD weapon icons, `characterid` = 15013001, shell and vernier items edited |
| Effect `0x518DDA63` | 7 -> 45 items: Hyaku Shiki bazooka / missile / nozzle effects, ReBorns vernier, 13 new `efxbn` |
| MSC `0x24BDE8B5` | all three scripts rewritten for player inputs (new `0.c` input map, player actions in `2.c`, `sys_51` striker spawns for slot 0 and 1) |
| Param `0x7546D2AD` | 8 of 9 tables rewritten (32 bullet rows, arms, grab, hitgroups, interactions, depiction); cost 1500, HP 500 |
| Sound `0x6A92F23D` | Hyaku Shiki SE bank added beside the unit's own bank |
| Motion `0x84106727` | 207 -> 293 motions |
| Assist Model / MSC / Param | Jegan striker re-skinned (4 textures, body mesh), two effect ids changed in `sys_4A`, depiction table and bullet rows edited; the assist effect pack is byte-identical to vanilla `0x90FCFEF7` |

## 3. Decisions

| # | Decision | Reason |
|---|---|---|
| D1 | The playable unit gets its own resource name `015gndmuc_013stkjgn_001` and the six pack hashes of that name (Model `0x1FA622A4`, Effect `0xE4FDB763`, Sound `0xDFE29F3D`, Param `0xC036BFAD`, Msc `0x91CD85B5`, Motion `0x31600A27`); pack contents are the branch's, byte for byte | The branch overwrote the NPC's own packs. Keeping that would also change NPC `715001001` / `715001005` used by missions, and the vanilla NPC script in the MSC corpus |
| D2 | Internal labels stay as the branch made them (`CHR_715GNDMUC_001STKJGN_001`, SE bank names) | Renaming them means rebuilding the SE bank and both param label sets; the engine loads packs by the hashes in `character_id_table`. Checked in game (section 6) |
| D3 | The assist becomes a new striker id `515711001` (striker-only id `5SS7NN001` in series 15; `515710001` is already a vanilla striker), resource `515gndmuc_711jegand_001`: own Model / MSC / Param packs (CRC family of that name), Effect shared with vanilla `0x90FCFEF7` (identical content), Sound and Motion shared with `517701001` | `517701001` is the assist of `17003001` and `17007001`; re-pointing it would re-skin their assists |
| D4 | `strikertable` row `15013001 -> (515711001, 515711001)` | The branch script spawns slot 0 and slot 1 together (`sys_51(0x20000, 0, 0x2, slot, type)`) |
| D5 | `foroutgamearmsparam_striker` is not extended | Battle spawns go through `strikertable`; the project's existing custom striker `900005004` has no row there either |
| D6 | character_list row = the branch row with: `characterUniqueId` 847 (max + 1 of the main list), `indexInSeries` / `seriesAltOrderIndex` 9 (UC already has Jesta at 8), `msCardIconIndex` = a new card appended to pack `0x49235031`, `msIghR` rebuilt from the unit's own art (the branch tile is the RX-78-2 picture) | The branch list is an older 251-row list; its unique id, series slot and card index collide with the main list |
| D7 | Image packs: the branch's `ms_ms_l`, `ms_ms_s`, `ms_vs_l`, `ms_crs`, `ms_tracker`, `vs_p_l`, `vs_p_r` and the burst cut-in (`ex_p`, the RX-78-2 pack with the pilot layer replaced) are packed under the hashes the branch row names | Unchanged art from the branch |
| D8 | `msVsR` (`0x6ED56916`), `lmbCutIn` (`0xFF52E474`) and `scP` (`0x362644F6`) stay shared with the vanilla packs the branch row names | They already exist in the game data; the branch `ms_vs_r` folder is byte-identical to vanilla `0x6ED56916` |
| D9 | Cost table row 1500 / HP 500 = the unit's characterparam | Rule: cost / HP live in two files and must agree |
| D10 | `charaseparamtable` rows: `15013001` = the playable column values with the NPC's SE cue (`0x0E437672` = 2786894707); `515711001` = the row of `517701001` with the new id | The playable / NPC rows differ only in three mode columns |
| D11 | No command-list rows, no pilot voice (`pilotPresentationHash` 0) | The branch has neither; not part of this merge |
| D12 | MOD INFORMATION card: "作者 神采飛揚" (ja, zh-Hant), "作者 神采飞扬" (zh-Hans) in the hook DLL's built-in table | Same mechanism and wording style as the contributor's existing Zabanya entry |

## 4. Work items

1. Back up every `E:\XB\mod` table that changes (`_backup_<stamp>_stark_jegan_merge`).
2. Install the six unit packs and three assist packs into `E:\XB\mod`
   (`002chara`, `003motion`, `006effect`, `040msc`, `041cpm`, `090sound`), structures
   renamed, hash = D1 / D3, item trees unchanged.
3. Install the image packs (D7) under `009gui\image\...`, `009gui\ms_tracker_15013001`,
   `009gui\flash\pilot\lmb_boost_15013001`.
4. Tables in `E:\XB\mod`: `character_id_table` rows `15013001` and `515711001` (ascending),
   `strikertable` row (D4), `charaseparamtable` rows (D10), character_list row (D6).
5. Card and in-battle tile with `build_unit_ui.py` (card appended in the OB frame,
   `msIghR` cropped from the unit's select art); cost / HP with `unit_select_info.py`.
6. Pack every changed source from `E:\XB\mod` with the repo packer and deploy the packs
   to the game mod folder as plain `.fhm2d` (`gametest.py deploy-packs`), then
   `xbmod_sync.py compare` = equal for each.
7. MOD INFORMATION entry (D12) in the hook DLL, Debug build, deploy.

## 5. Gates

- Every installed pack: tree tokens equal the branch pack (only the hash and folder name change).
- `character_id_table`, `strikertable`: ids strictly ascending, one row per id, size closes.
- character_list `.bin` and `.json` rows equal after writing; every other row unchanged.
- Pack round trip: each packed `.fhm2d` extracts back to its source tree.

## 6. In-game verification

| Check | Pass condition |
|---|---|
| Machine select | Stark Jegan on the UC page after Jesta, own card, art, cost tier 1500, HP 500, weapon texts, MOD INFORMATION card |
| Battle load | Training battle with 15013001 loads, no crash |
| Inputs | Main, sub, special shot, melee, special melee each act |
| Assist | The special melee "ジェガンD型 呼出" spawns the re-skinned Jegan(s) |
| Sound / effects | Shots play SE and draw their effects (D2 check) |
| No regression | NPC `715001001` packs and striker `517701001` untouched (hashes unchanged in the mod folder) |

## 7. Result (2026-11-28)

Done. Tool: `local-note/stark-jegan/merge_stark_jegan.py` (local only), then
`build_unit_ui.py` (`local-note/unit-ui/15013001/ui_config.json`) and
`unit_select_info.py` (`select_info.json` beside it).

- `E:\XB\mod`: 6 unit packs, 3 assist packs, 8 image packs installed; rows written in
  `character_id_table` (`.bin` and its JSON companion), `strikertable`,
  `charaseparamtable`, character_list (`characterUniqueId` 847, UC index 9), cost table,
  card pack (`msCardIconIndex` 668) and the new in-battle tile `0xFC65C009`. Backups:
  `_backup_20261128_030156_stark_jegan_merge`, `_backup_20261128_030255_stark_jegan_merge`,
  `_backup_20261128_030320_build_unit_ui`, `_backup_20261128_030355_unit_select_info`.
- 24 packs built from `E:\XB\mod` with the repo packer (read back) and deployed to the game
  mod folder as plain `.fhm2d`; `xbmod_sync.py compare` = equal for all 24. The NPC
  `715001001` packs and the `517701001` striker packs are not overridden.
- Hook DLL: MOD INFORMATION entry for 15013001 (EXVS2-POC `game/MachineSelectGuide.cpp`),
  Debug x64 build deployed; the log reports MOD INFORMATION for 9 machines.

AI in-game run (Debug DLL, training, GVS tutorial):

| Check | Result |
|---|---|
| Machine select | On the UC page below Jesta (fresh boot: `right` x53, `down`); own art, card, pilot ロンド・ベル兵, five weapon texts, HP 500, card cost 1500, MOD INFORMATION "作者 神采飛揚" |
| Battle load | `in battle as unit 15013001`, no crash in the run |
| Inputs | `sweep`: all 26 input classes ok (main, charge, 6 melee, 5 sub, 5 special shot, 5 special melee, dash, step, burst) |
| Assist | Special melee summons two re-skinned Jegans beside the unit; they fire beam rifles; both assist counters spent |
| Sound / effects | Bazooka muzzle flash and hit explosion drawn; game audio mean peak 0.26 idle -> 0.37 while shooting |

Not checked by the AI run: balance and feel, every assist variant (`global200` picks
types 3/4 or 5/6), online play.

## 8. Contributor update (2026-11-28 night)

Delivered as `msc.rar` (the unit's `0.bscex` / `1.cscex` / `2.dscex`) and
`001hito_003zzgndm_012zznrml_001_84106727.rar` (the Motion folder, no structure JSON).
Branch copies before the update: `E:\XB\starkjegan\_backup_20261128_233633_before_friend_update`.

| Item | Finding |
|---|---|
| MSC | only `2.dscex` changed: a win tick `func_977` (slot 0x34) and a lose tick `func_978` (slot 0x35), motion table 3 / 4 rows 0x4E = `0x715B0042`, 0x4F = `0x62F42CD7`; cameras `0x5C282A81` / `0x61371C07` are vanilla `02winlose` clips; `func_889` and model `0xE223DF8C` already existed |
| Motion | 3 new files, no existing motion changed. `jwin0` -> `0x715B0042` (the only new win row); `001hito_021destny_009inj2la_001_48lose01bgn_sht_air_fr` -> `0x62F42CD7` (its own hash in vanilla pack `0xB296FD79`, `winlose_survey/motion_names.json`) |
| Not registered | `..._45stjgmissile11a_sht_gnd_fr_trim.nuanmb`: no script row names a new hash for it and motion hashes are not derived from names, so it has no id; it stays in the branch folder and is not in the pack |

Steps: both clips added to the branch Motion structure with `exvs2_json add-motion --in-place`
(appended to folder 0/0 like the branch's own extra clips and the AGE-2 Phoenix clips);
`local-note/stark-jegan/update_stark_jegan.py <work> Msc Motion` staged the two branch packs under
the D1 hashes and replaced the `E:\XB\mod` sources (backup `_backup_20261128_233755_stark_jegan_update`,
unlisted files dropped from the staged copy); `xbmod_sync.py pack` -> `gametest.py deploy-packs`
(backup `tmp/ai-game-test/backup/20261128-233829`).

Gates: every motion hash the new `2.c` names is in the pack (items or the 0/0/1, 0/0/2 folders);
`check_fhm2d_structure.py` PASS for both sources and both packed files (Motion `--motion`, 295 files);
`xbmod_sync.py compare` = equal for `0x91CD85B5` and `0x31600A27`. In game: not run (the user tests
the win and lose poses).
