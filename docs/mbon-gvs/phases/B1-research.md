# B1 research — MODEL / ANIME / AMMO folder round-trip

Date: 2026-10-18. Package: B1. No product code in this note.

Inspected bytes:

- Chara `7C45E54C`, `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001`, source sha256 `b3b761cf8b3e4ceedb7d6466e98b302eef056ecb5db26a2c16d4c514a48f1a8c`, 560 members (`gvs_package.json`).
- Effect `871E708B` and sound `BC0158D5` were not extracted in that workspace. They were read from `E:\shadps4\PKG\GundamV\archives\87\871E708B.bin` and `archives\BC\BC0158D5.bin` through the existing `gvs_tool extract` into a temp directory (25 members and 1 member). Those temps are not a new sample dump.
- Old numeric extract: `E:\del\gundamv_All\gvs_chunk_extract_folder\7C45E54C\0`. The extractor's `0` folder is the archive root.
- Name table: `src-tauri/crates/gvs/data/gvs_names.tsv`.
- Character list row `1001001`: `tmp/gvs-ws/ws/012list/character_list/0000.bin` (field table `A9 B8 AB CD`, 132 rows, row size 336). Row id `1001001` is row 0.

## Questions

### 1. Motion path prefixes

`folder_slice_test.js` treats motion as the chunk path `gvs_chunk_extract_folder\<model>\0\2`, then also copies `\0\6` and `\0\7` when those directories are non-empty.

- `groupAnimeFileToOutFolder` (`folder_slice_test.js`) reads `\0\2` and copies each file into `OUT\<unit>\ANIME`.
- `createAnimeJson` reads `\0\6` and `\0\7` and `fs.cpSync`s each directory into `ANIME` when `length > 0`.
- `groupModelFileToOutFolder` does not copy motion. It pushes `\0\2`, a MINA header hit (`HBSS` … `MINA`), and every `.nuanmb` onto `ignoreFileList` so those files stay out of `MODEL`.

On `7C45E54C` the chunk root `0` maps to the workspace package root. Sibling folder `2` is workspace `02`. Sibling `6` is `06`. Sibling `7` is `07`. `naming::name_folder` numbers folder children `00`, `01`, `02`, … so this is the same tree, not a second archive.

| Chunk path | Workspace | Files | nuanmb | Rule |
| --- | --- | --- | --- | --- |
| `\0\2` | `02` and `02/<child>` | 405 | 405 | `groupAnimeFileToOutFolder` |
| `\0\6` | `06` | 0 | 0 | `createAnimeJson` checks it; nothing to copy |
| `\0\7` | `07` | 1 | 1 (`07/0509.nuanmb`, chunk `509.nuanmb`) | `createAnimeJson` `cpSync` of `\0\7` |

`02/06` is a child of the motion folder. It is not `\0\6`. Every one of the 406 `nuanmb` files sits under `02` (405) or `07` (1). No `nuanmb` is outside those two rules. Parents and counts:

| Count | Parent | Rule |
| --- | --- | --- |
| 196 | `02` | `\0\2` |
| 2 | `02/00` `02/01` `02/02` `02/04` `02/07` `02/08` `02/10` `02/11` `02/12` `02/14` `02/16` `02/19` `02/20` `02/21` `02/23` `02/28` `02/29` `02/31` `02/32` `02/34` `02/37` `02/38` `02/42` `02/43` `02/45` `02/47` `02/49` `02/50` `02/51` `02/52` `02/54` `02/58` `02/59` `02/61` `02/62` `02/63` `02/64` `02/65` `02/66` `02/67` `02/69` `02/70` `02/71` `02/72` `02/73` `02/75` `02/76` `02/77` `02/79` `02/81` `02/83` | `\0\2` |
| 3 | `02/03` `02/05` `02/06` `02/09` `02/13` `02/15` `02/17` `02/18` `02/22` `02/24` `02/25` `02/26` `02/27` `02/30` `02/33` `02/35` `02/36` `02/39` `02/40` `02/41` `02/46` `02/48` `02/53` `02/55` `02/56` `02/57` `02/60` `02/68` `02/74` `02/78` `02/80` `02/82` `02/84` `02/85` | `\0\2` |
| 5 | `02/44` | `\0\2` |
| 1 | `07` | `\0\7` |

The export rule is wider than the three prefixes and matches the audit: every `.nuanmb` goes to `ANIME`, including one that is not under `02`. This package has no such leftover.

### 2. The nine ammo files

Ordered list used by `OUT\1001001\7C45E54C_AMMO_HITBOX_INFO.json` and by the workspace file index (names are `{index:04}.bin` from `naming::name_folder` because a field table has no `content_name`):

| Item | Index | Workspace path | Size | Magic | Kind |
| --- | --- | --- | --- | --- | --- |
| 0 | 549 | `0549.bin` | 1376 | `A9 B8 AB CD` | field table (`table::FIELD_TABLE_MAGIC`) |
| 1 | 550 | `0550.bin` | 3824 | `A9 B8 AB CD` | field table |
| 2 | 551 | `0551.bin` | 9412 | `A9 B8 AB CD` | field table |
| 3 | 552 | `0552.bin` | 3740 | `A9 B8 AB CD` | field table, and the only file of the nine that contains `unitCostValue` `0x7D1A0ACF` |
| 4 | 553 | `0553.bin` | 1098 | `A9 B8 AB CD` | field table |
| 5 | 554 | `0554.bin` | 2787 | `A9 B8 AB CD` | field table |
| 6 | 555 | `0555.bin` | 2832 | `A9 B8 AB CD` | field table |
| 7 | 558 | `0558.bin` | 68 | `AF AC AC B4` | not a field table |
| 8 | 559 | `0559.bin` | 592 | `A9 B8 AB CD` | field table |

Item index 3 is `552.bin` / `0552.bin`. That is `characterparam`. `gvsUnitTargets.js` `CHARACTERPARAM_ITEM_INDEX` is 3 and `isCharacterParamBuffer` looks for `0x7D1A0ACF`. Eight of the nine are field tables. `558` is the other magic.

Two more field tables are not in that list: `0556.bin` (2976 bytes) and `0557.bin` (1312 bytes), both `A9 B8 AB CD`. They are not ammo. They are not model extensions. They go to `OTHER` (the rule below). `0543.bin` and `0545.bin` are `RGDL` (`52 47 44 4C`), not field tables, so they stay in `MODEL`.

### 3. Card image folders

They are not members of `7C45E54C`. A path search of that package for `ms_ms` / `ms_vs` hits nothing (0 of 560).

`character_list` `0000.bin` row `1001001` stores archive hashes, not file bytes. Field offset is the descriptor in that file. Routes are `gvs_names.tsv`.

| Field hash | Name | Row offset | Value | Name-table route |
| --- | --- | --- | --- | --- |
| `0x11A659D4` | `ms_vs_r` | `0x10` | `B846C3FE` | `009gui/ms_vs_r_001_001_001` |
| `0x1CFE4C4F` | `ms_vs_l` | `0x20` | `01335BC0` | `009gui/ms_vs_l_001_001_001` |
| `0x5EDC5633` | `ms_vs_s_r` | `0x80` | `440FEB20` | `009gui/ms_vs_s_r_001_001_001` |
| `0xB903F9EC` | `ms_vs_s_l` | `0xE0` | `FD7A731E` | `009gui/ms_vs_s_l_001_001_001` |
| `0xC8CDB696` | `ms_ms_l` | `0xF4` | `366109C2` | `009gui/ms_ms_l_001_001_001` |
| `0xE4E3753B` | `ms_ms_s` | `0x13C` | `EC1348D8` | `009gui/ms_ms_s_001_001_001` |

`schema.rs` `CHARACTER_LIST` already names `0x5EDC5633` as `ms_vs_s_r` and `0xB903F9EC` as `ms_vs_s_l` ("009gui image archive"). The old script `characteList_extract_res.js` `create_json_file` reads offsets `0x80`, `0xE0`, and `0xF4` and labels the first two `ms_vs_r` and `ms_vs_l`. Those offsets are `ms_vs_s_r` and `ms_vs_s_l`. `OUT\1001001\ms_ms_l`, `ms_vs_l`, and `ms_vs_r` are folders next to the chara split, fed from those other archives. None of the hashes is `7C45E54C`.

Do not copy card images into the chara export. Create `ms_ms_l` / `ms_vs_l` / `ms_vs_r` only when a member path of the package being exported actually uses that name. This chara package has no such member.

### 4. View beside the package

`package::repack_package` and `package::package_draft` read `gvs_package.json` and the member paths under the package directory. The FHM2D tree is the manifest root (`GvsNode::to_tree`). Names are cosmetic (`naming` module comment). Replacing the package directory with `MODEL` / `ANIME` / … would drop that tree and break repack.

Decision: export folder beside the package. The package directory stays the tree `repack_package` reads. The split manifest stores the same header, type order, and tree plus the export path and sha256 of each member. `split-pack` checks every export file against that hash. If any byte differs, or an extra file is present, it returns an error. It does not partial-replace. On a match it builds `exvs_ps4_common::archive_write::ArchiveDraft` and calls `ArchiveDraft::write_path`, the same writer `package_draft` uses. It does not call `repack_package`, because that refreshes the package baseline and this command is not given the package directory.

An unmodified export therefore matches `package::build_package_bytes` on the untouched package, which the existing model-bundle fixture already requires to equal the archive that was extracted.

### 5. Delete step that must not be ported

`folder_slice_test.js` `mainEntry` deletes the split before `runScript`:

```javascript
if (fs.existsSync(outFinderFolderPath + "\\MODEL")) {
  fs.rmSync(outFinderFolderPath + "\\MODEL", { recursive: true });
}
if (fs.existsSync(outFinderFolderPath + "\\ANIME")) {
  fs.rmSync(outFinderFolderPath + "\\ANIME", { recursive: true });
}
if (fs.existsSync(outFinderFolderPath + "\\AMMO_HITBOX_INFO")) {
  fs.rmSync(outFinderFolderPath + "\\AMMO_HITBOX_INFO", {
    recursive: true,
  });
}
```

The same function also `rmSync`s `ALEO` and `NUS3BANK`. `GVS_UNIT_INFO_PLAN.md` names this `mainEntry`. Do not port `mainEntry`. Export creates directories and overwrites the files it owns. It does not delete `MODEL`, `ANIME`, or `AMMO_HITBOX_INFO`. No open or extract path is added, so the session open path cannot gain this delete.

## Path-to-folder rules

Package role comes from `names::book()` on `GvsManifest::source_name`:

| Route | Archive | Folder | Members |
| --- | --- | --- | --- |
| `006effect` | `871E708B` | `ALEO` | all 25 |
| `090sound` | `BC0158D5` | `NUS3BANK` | the one `nus3bank` |
| anything else, including `002chara` and a synthetic stem | chara rules below | | |

`871E708B` contains `nutexb`, `numshb`, `numdlb`, `nusktb`, `efxbn`, and two empty bins. Those model extensions stay in `ALEO` because the route is `006effect`, not because of the extension. A synthetic archive whose file stem is not a name-table hash uses the chara rules.

Chara rules, first match wins. Every member lands in one folder. Nothing is dropped.

| Order | Test | Folder |
| --- | --- | --- |
| 1 | extension `nuanmb` | `ANIME` |
| 2 | extension `bscex`, `cscex`, `dscex`, `mscsb` | `MSC` |
| 3 | extension `bin` and (archive index or decimal file stem) in `549, 550, 551, 552, 553, 554, 555, 558, 559` | `AMMO_HITBOX_INFO` |
| 4 | a path segment or file stem is `ms_ms_l`, `ms_vs_l`, or `ms_vs_r` (not `ms_vs_s_*`) | that folder |
| 5 | extension `numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb`, `nuhlpb`, `nudnbb` | `MODEL` |
| 6 | extension `bin` and magic `A9 B8 AB CD` | `OTHER` |
| 7 | any other member (non-field bin, `jnttbl`, `hkt`, `shl`, `RGDL`) | `MODEL` |

`7C45E54C` counts: `MODEL` 140, `ANIME` 406, `AMMO_HITBOX_INFO` 9, `MSC` 3 (`0.bscex`, `1.cscex`, `2.dscex`), `OTHER` 2, card folders 0. Total 560.

`OTHER` on this package, which is the rule that unblocks the plan's "unassigned" stop:

| Index | Path | Why |
| --- | --- | --- |
| 556 | `0556.bin` | field table, not one of the nine ammo indexes |
| 557 | `0557.bin` | field table, not one of the nine ammo indexes |

Effect `871E708B` (all `ALEO`):

| Index | Path |
| --- | --- |
| 0 | `00/eff_001gundam_001gundam_001_bazooka_001.nutexb` |
| 1 | `00/eff_001gundam_001gundam_001_jabelin_001.nutexb` |
| 2 | `00/eff_001gundam_001gundam_001_muzzle_001.nutexb` |
| 3 | `00/eff_001gundam_001gundam_001_muzzle_002.nutexb` |
| 4 | `00/eff_001gundam_001gundam_001_normal_001.nutexb` |
| 5 | `00/eff_001gundam_001gundam_001_strip_001.nutexb` |
| 6 | `00/eff_001gundam_001gundam_001_strip_002.nutexb` |
| 7 | `00/00/nusubf_eff_001gundam_001gundam_001_bazooka_001__maya__.nusktb` |
| 8 | `00/01/nusubf_eff_001gundam_001gundam_001_jabelin_001__maya__.nusktb` |
| 9 | `00/00/nusubf_eff_001gundam_001gundam_001_bazooka_001__maya__.numshb` |
| 10 | `00/01/nusubf_eff_001gundam_001gundam_001_jabelin_001__maya__.numshb` |
| 11 | `00/00/_eff_001gundam_001gundam_001_bazooka_001.numdlb` |
| 12 | `00/01/_eff_001gundam_001gundam_001_jabelin_001.numdlb` |
| 13 | `00/00/0013.bin` |
| 14 | `00/01/0014.bin` |
| 15 | `00/0015.efxbn` |
| 16 | `00/0016.efxbn` |
| 17 | `00/0017.efxbn` |
| 18 | `00/0018.efxbn` |
| 19 | `00/0019.efxbn` |
| 20 | `00/0020.efxbn` |
| 21 | `00/0021.efxbn` |
| 22 | `00/0022.efxbn` |
| 23 | `00/0023.efxbn` |
| 24 | `00/0024.efxbn` |

Sound `BC0158D5`: index 0, `00/2017_04_26 16_15_21.nus3bank`, folder `NUS3BANK`.

The chara path table for all 560 members is `B1-membership.md` in this directory. It uses the rules above. No row is unassigned without a folder: the two field tables are `OTHER`.

## Exit

- Decision: build. The split is a view beside the package. Identity pack only. A changed export file is an error. Card archives are not copied. `0556.bin` and `0557.bin` use the `OTHER` rule instead of blocking.
- Reuse: `package::load_manifest`, `package::extract_package` in the test, `names::book` for the route, `table::FIELD_TABLE_MAGIC` for the field-table test, `ArchiveDraft::write_path` to write. Do not reimplement the archive writer. Do not call `repack_package` from pack. Do not port `mainEntry`.
- Files to change: `src-tauri/crates/gvs/src/lib.rs` (module line only), new `src-tauri/crates/gvs/src/split_layout.rs`, `src-tauri/crates/gvs/src/bin/gvs_tool.rs` (subcommands `split-export` and `split-pack` only), new `src-tauri/crates/gvs/tests/split_layout_test.rs`, this note, `B1-membership.md`, `B1-implementation.md` after the test passes.
- Files that stay untouched: `package.rs`, `model_bundle.rs`, `schema.rs`, `commands.rs`, `api.ts`, the frontend, `GvsUnitModelEditor.tsx`. No Tauri command in this package. The four `model-bundle-*` write arms stay as they are.
- Invariants:
  - Export does not modify the package directory and does not delete `MODEL`, `ANIME`, or `AMMO_HITBOX_INFO`.
  - `repack_package` / `build_package_bytes` on an untouched package still equals the archive that was extracted.
  - Identity pack of an unmodified export equals that same archive.
  - A differing export byte does not write a replacement archive.
  - Every member is in exactly one folder.
  - No Over Boost or MBON crate import.
- First failing test: `export_then_identity_pack_matches_archive_and_does_not_delete_package` in `tests/split_layout_test.rs`. It builds an `ArchiveDraft` (type `0x0E` mesh, type `0x00` field table, type `0x11` nuanmb, three MSC-magic bins so naming emits `0.bscex`), extracts with `package::extract_package`, exports, packs, and compares bytes to the synthetic archive. It also checks folder counts and that export leaves the package directory, including pre-created `MODEL`, `ANIME`, and `AMMO_HITBOX_INFO`, in place.
- Command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --offline --test split_layout_test
```

Do not run `cargo test -p app`. Do not build `app.exe`. Do not pass `--release`.
