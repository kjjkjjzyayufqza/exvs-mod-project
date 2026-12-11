# EXVS Force (PS Vita) data mining

Debug and test inventory, 2026-12-11. Index: [README.md](README.md).

Source: the per-archive extraction manifests of the four installed PSARCs
(5,822 distinct member paths). Output:
`D:\exvs_research\force\debug_test_inventory.json` (74 debug / test / dummy
paths, which archive carries each, and the boss and system unit packs).
Evidence grade E1.

## Debug files that shipped

| File | Content |
|---|---|
| `11fon/DebugFont.ntpc` | the debug font |
| `bootdata/datapack_debug.bin`, `bootdata/debug/datapack_debug.bin`, `bootdata/debug/datapack_release.bin` | debug and release data-pack lists |
| `06eff/bulletDepictionDebugIdName.txtio` | 788 bullet-depiction hash → name pairs, starting with `BDE_TEST01`, `BDE_TEST02`, `BDE_TEST_BEAMRIFLE`, `BDE_TEST_LASER`, `BDE_TEST_LASER2`, `BDE_TEST_BAZOOKA` |
| `bmsln/bulletDepictionDebugIdName.txtio` | a second, 374-entry table of the same kind (124 names occur only here) |
| `06eff/_efp/efp_debug_idname.txtio` | 75 effect-preset hash → name pairs (`EFP_RX78_AURA_001`, ...) |
| `41cpm/intaractionTable_common.binDebug.txtio` | 13 hit-reaction names, among them `ATK_DEBUG_NOREACTION`, `ATK_DEBUG_NOCKBACK`, `ATK_DEBUG_GOKUSHOU`, `ATK_DEBUG_JAKU`, `ATK_DEBUG_KYOU` |
| `41cpm/DebugShellIdResourcePath.txt` | 844 shell id → model path lines over 84 `02chr` unit folders and one `05minion` folder |
| `41cpm/cameraParameter_00systemDebug.csv`, `_01wazaDebug.csv`, `_02winloseDebug.csv` | debug camera tables |
| `13table/tbb/Common/Adv/Test.tbb`, `AdvDummy.tbb`, `13table/mbb/en/TestData/TestDataText.mbb` | test and dummy adventure tables and text |

The debug tables are hash → name dictionaries: they name records that the
release tables store only as hashes.

`DebugShellIdResourcePath.txt` lacks twelve unit packs that the game ships
(`03zzgn_06zgu2_1`, `07gunx_02gnvs_1`, `10tagn_02tunx_1`, `13gnsm_02gp02_1`,
`14gun0_02oogn_1`, `18ggun_03mstg_1`, `21sdes_01stfr_1`, `28gwtv_13tal2_1`,
`34extg_05sesi_1`, `42grec_02mack_1`, `43orfe_01barb_1`, `43orfe_02bar1_1`;
all but the first ship only in the update archives 1.03 / 1.04), so it was
written before those units were added. Every unit folder it names has a
pack (F4).

## Debug dictionaries against release data (F1, E1)

Every hash of the four dictionaries occurs in release data (all 4-byte
windows of 3,432 files, both byte orders; a control set of random values
hits 1.95 % of the time, so single hits are weak evidence but the test
entries below sit in table slots):

- Bullet depictions (788 + 374 entries; big endian) are in `42wpm/*.blt` and
  in the release `bulletDepictionParam.bdp`. The eight `BDE_TEST_*`
  depictions occupy consecutive slots at offsets 20-48 of that table, and four
  of them are also used by release bullet files: test projectiles are still
  registered.
- The 75 effect presets (little endian) are in 75 release `.efp` files.
- The 13 hit reactions, the `ATK_DEBUG_*` ones included, are in the release
  `41cpm/intaractionTable_common.bin` (nine consecutive slots at offsets
  136-168). `ATK_DEBUG_1` is also referenced by 19 bullet files.
- The names do not hash with plain CRC-32; the Force name hash is still
  unknown, so release-only hashes (records with no debug name) cannot be
  named yet.

Outputs: `D:\exvs_research\force\debug_dictionary_resolution.json`,
`debug_shell_vs_packs.json`.

## Test stages and motions

- `01stg/<theme>/99test/` stage parameters and `85pack/stg/pack_01stg_<theme>_99test.fhm`
  packs for every stage theme (`01space` .. `12desert`, `20fbcs`), plus
  `pack_01stg_90test_01test` .. `06test` and `90test_99training`.
- `03mot/001hito/common/03mot_001hito_common_wintest_sht_gnd_fr.omo` and
  `..._losetest_...`: test win and lose poses.
- `texture/testgrid.gxt`, `texture/sample_bg.gxt`, `texture/00common/eff_common_test.gxt`.
- `02chr/89sysm/01comn_1/body/..._body_dummy` and `wep/..._wep_automatadummy`:
  the system unit's placeholder body and automata weapon.

## Boss packs

`85pack/chr/` holds six boss packs and one system pack:
`80boss_05psy2_2` (Psycho Gundam Mk-II, form 2 only), `80boss_06quin_1`
(Quin Mantha), `80boss_14bygz_1` (Big Zam), `80boss_15sham_1` (Shamblo),
`80boss_39nzng_1` (Neue Ziel), `81boss_01psyc_1` (Psycho Gundam) and
`89sysm_01comn_1`.

## Native pass (2026-12-11, E2)

The Vita eboot names `bootdata/debug/datapack_release.bin` (two loaders) and
`TestData/TestDataText.mbb` (no reference). It does not name the debug
dictionaries, the debug font or any `99test` / `90test` stage, and no table
in the unpacked data names those stages either: they are loaded by hash or
id, and the Force name-hash scheme is not known yet. Output:
`D:\exvs_research\force\ida\debug_strings.json`.

## Psycho Gundam Mk-II form 1 (E3, E1)

Form `_1` of `80boss_05psy2` ships only its campaign battle art
(`12gtix/ui/jp/Campaign/Battle/Face/80boss_05psy2_1` and `.../Unit/...`).
The release data-pack lists (`bootdata/debug/datapack_release.bin` of 1.00,
1.03 and 1.04) and the debug list still name its script, param, hit-group,
shell and effect-list files, but none of them ship, there is no
`pack_chr_80boss_05psy2_1.fhm`, and the debug shell list names only form
`_2`. Reading (not proven): form 1 was a planned boss form that was cut
after its campaign art existed. Output:
`D:\exvs_research\force\psycho_mk2_form1.json`.

## Leads

- **F1** (done: every debug name has a release record.) Remaining: find the
  Force name hash to name the release records that have no debug entry.
- **F2** Load the `99test` / `90test` stage packs in an emulator stage slot
  and record what each contains.
- **F3** (done, see "Psycho Gundam Mk-II form 1" above.)
- **F4** (done: every debug-list folder has a pack; twelve packs postdate
  the list.)
