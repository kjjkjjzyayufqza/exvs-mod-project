# EXVS2 family data mining: VS2, XB, OB

First pass and native (IDA) pass, 2026-12-11. Scope: the shipped data and
executables of three revisions, EXVS2
(VS2), Cross Boost (XB) and Over Boost v27 (OB). Revisions later than OB are
out of scope and were not read. Method, tools and output files:
[README.md](README.md). Raw outputs live under `D:\exvs_research\` (local,
not committed).

Evidence grades: **E1** = static data only (a pack is present or absent, a
hash or id is found or not found in the scanned corpus); **E2** = read in the
executable (section 5 onward). Nothing on this page was checked in game. "Not referenced" means not found as a literal
in the scanned corpus (every unit MSC, every param pack, every plain-data
pack, the AI script folder and the executable); code that builds a hash at
run time would not be seen.

## 1. Unit registry across versions

Sources: each version's `character_id_table` (pack `0x036B9E67`) and
`character_list` roster (pack `0xDFD38C70`), checked against that version's
`dplcache_release` pack set. Codenames come from VS2 authoring paths (section
4) or from pack names in `src/assets/fhm2d-name-map.generated.json` when the
pack name encodes the same id.

| Rows | VS2 | XB | OB |
|---|---:|---:|---:|
| Id-table rows | 809 | 896 | 961 |
| Roster rows (all main series) | 195 | 222 | 250 |
| Main series not in roster | 40 | 35 | 31 |
| Assist / striker `5xx` | 364 | 388 | 406 |
| Boss `6xx` | 26 | 28 | 29 |
| Mob `7xx` | 165 | 191 | 211 |
| Special `999xxx` | 19 | 32 | 34 |

Every roster id has an id-table row in all three versions.

### 1.1 Registered units with no data at all (OB)

32 main/boss ids keep a full id-table row (six resource hashes) in all three
versions, but none of the six packs exists in any version. 25 of them still
ship a dedicated AI script (`050ai/aiscript/ai_CHR_<codename>.aimsexcd`), so
they reached at least the AI-authoring stage. Two also have model and motion
files in the VS2 authoring paths.

| Id | Codename | Reading | AI script (KB, OB) | VS2 model / motion paths |
|---|---|---|---:|---|
| 1014001 | `001gundam_014goufrn_001` | Gouf variant | 122 | 0 / 19 |
| 2009001 | `002zgundm_009gnmk22_001` | Gundam Mk-II variant | 126 | 0 / 1 |
| 2011001 | `002zgundm_011rkdias_001` | Rick Dias | 120 | **136 / 54** |
| 2017001 | `002zgundm_017nemo00_001` | Nemo | 98 | 0 / 6 |
| 8003001 | `008gndm08_003gngrnd_001` | Gundam Ground Type | 180 | **268 / 121** |
| 14023001 | `014gndm00_023gnx000_001` | GN-X | 121 | 0 / 29 |
| 14024001 | `014gndm00_024arvarn_001` | Alvaaron | 132 | — |
| 15012001 | `015gndmuc_012phenex_001` | Phenex in a UC-series slot (the shipped Phenex is 56003001) | — | — |
| 33009001 | `033gndage_009gexes1_001` | G-Exes | — | — |
| 45001001 | `045mising_001slvwrt_001` | — | 113 | — |
| 47001001 | `047colony_001gmsnwd_001` | — | 97 | 0 / 39 |
| 48001001 | `048gfront_001mudrok_001` | — | 115 | 0 / 14 |
| 48002001 | `048gfront_002zakugs_001` | — | 145 | — |
| 50001001 | `050origin_001origun_001` | Gundam (The Origin) | 101 | — |
| 50002001 | `050origin_002oriczk_001` | Char's Zaku (The Origin) | 101 | — |
| 53001001 | `053gbftry_001bldbng_001` | Build Burning Gundam | — | — |
| 101002001 | `101gundam_002bygzam_001` | Big Zam (main-series slot) | 88 | — |
| 601002001 | `601gundam_002bygzam_001` | Big Zam | 104 | — |
| 601003001 | `601gundam_003adzam0_001` | Adzam | 79 | — |
| 601004001 | `601gundam_004gallop_001` | Gallop | — | — |
| 601005001 | `601gundam_005elmeth_001` | Elmeth | 81 | — |
| 601006001 | `601gundam_006gaw000_001` | Gaw | 76 | — |
| 602001001 | `602zgundm_001psygnd_001` | Psycho Gundam | 91 | — |
| 602002001 | `602zgundm_002psygn2_001` | Psycho Gundam Mk-II | 91 | — |
| 603001001 | `603zzgndm_001psygn2_001` | Psycho Gundam Mk-II (ZZ slot) | 108 | — |
| 608001001 | `608gndm08_001apsrs2_001` | Apsalus II | 99 | — |
| 608002001 | `608gndm08_002apsrs3_001` | Apsalus III | — | — |
| 610001001 | `610turnag_001wodom0_001` | Wadom | 86 | — |
| 614001001 | `614gndm00_001gnamtd_001` | GN Arms Type-D | 106 | — |
| 614002001 | `614gndm00_002alvtre_001` | Alvatore | 150 | — |
| 617001001 | `617gyakch_001aaziru_001` | α Azieru | — | — |
| 647001001 | `647colony_001rincrs_001` | — | — | — |

"Reading" is the codename read as a unit name; it is not confirmed by text
data. Every row is still referenced by OB's `for_outgame` param, by a
`090sound` pack and by the executable. For eight of the bosses (Big Zam,
Elmeth, Psycho Gundam, both Psycho Gundam Mk-II slots, Apsalus II, Wadom,
GN Arms Type-D) one or two `090sound/voicetable` packs also contain the id,
as they do for five of the main-series rows (`gnmk22`, `rkdias`, `gngrnd`,
`arvarn`, `zakugs`): pilot voice tables may still hold records keyed on these
absent units. The record meaning is not decoded yet (lead L3).

Eight of the main-series rows also own rows in the OB move guide
(`800etcetera/commandlist`, pack `0x232B8111`, read with `exvs2_json inspect
--type param-table`; fields in `docs/command_mapping.md`), and seven of them a
title-plate row: their move lists were set up although no unit data exists.

| Id | Codename | Move-guide rows (by `command_type`) | Forms |
|---|---|---|---|
| 1014001 | `goufrn` | 6: main, sub, special melee, burst, charge shot, charge melee | 1 |
| 2009001 | `gnmk22` | 7: as above + special shot | 1 |
| 2011001 | `rkdias` | 6 | 1 |
| 2017001 | `nemo00` | 6 | 1 |
| 8003001 | `gngrnd` | **12**: the six-row set twice | **1 and 2** |
| 14023001 | `gnx000` | 6 | 1 |
| 14024001 | `arvarn` | 7: six-row set + melee | 1 |
| 45001001 | `slvwrt` | 7: six-row set + melee | 1 |

Gundam Ground Type's guide has a second form: the planned unit had a form
change. The move names are keys into the encrypted NTXL text of pack
`0x2FBC5CED` and are not decoded here (lead L5).

The four bosses with neither data nor AI script (Gallop, Apsalus III,
α Azieru, `647colony_001rincrs_001`) are four of the five GVS boss slots
without assets ([gvs.md](gvs.md)); the fifth, Graze Ein, became an OB boss.

The mob and assist ranges add 34 all-missing `7xx` rows (22 with AI
scripts, e.g. the AGE `733gndage_*` mobs and the SEED Sky Grasper trio
`720gnseed_007..009`) and 67 all-missing `5xx` rows (none with AI scripts);
they are listed in `D:\exvs_research\_shared\unit_registry.json`.

#### Where these rows come from: Gundam Versus (E1, second run)

GVS (PS4) uses the same Character ID table (pack `036B9E67` in both games),
and its rows carry the same model, effect and sound pack hashes. Comparing
OB's 162 data-less rows (every range) with the GVS table and the GVS
archives:

| Range | Data-less in OB | Packs complete in GVS | GVS packs partial | GVS packs absent too | Not in the GVS table |
|---|---:|---:|---:|---:|---:|
| Main series | 17 | 12 | 4 | 0 | 1 |
| Boss `6xx` | 15 | 11 | 0 | 4 | 0 |
| Assist `5xx` | 67 | 38 | 13 | 14 | 2 |
| Mob `7xx` | 34 | 15 | 7 | 10 | 2 |
| `9xx` | 29 | 0 | 11 | 0 | 18 |

(A few `5xx` / `7xx` rows differ in one hash, usually effect or sound.)

- The 12 complete main-series rows (Gouf variant, Gundam Mk-II variant, Rick
  Dias, Nemo, Gundam Ground Type, GN-X, Alvaaron, `slvwrt`, `gmsnwd`,
  `mudrok`, `zakugs`, the main-series Big Zam slot) are all in GVS's
  selectable roster (`012list/character_list`). For example, Big Zam's model
  pack `20DE35DF` is 27 MB in GVS and absent from OB.
- The 11 complete bosses are Big Zam, Adzam, Elmeth, Gaw, Psycho Gundam,
  both Psycho Gundam Mk-II slots, Apsalus II, Wadom, GN Arms Type-D and
  Alvatore. The four bosses with no data in GVS either are the reserved
  slots above (Gallop, Apsalus III, α Azieru, `647colony_001rincrs`).
- The four partial main rows (Phenex UC slot, G-Exes, the Origin pair) have
  only their sound pack in GVS. Build Burning (53001001) is not in GVS.

So most of section 1.1 is not cut EXVS2 content. These are GVS units and
bosses whose id-table rows, AI scripts, move guides and voice-table records
remain in EXVS2 (as do the matching native classes of 5.8; whether GVS's
eboot has the same classes was not checked), while their GVS model, effect
and sound packs were never brought into EXVS2. Truly unused
reservations are the rows absent from GVS too: the four bosses above, the
`9xx` placeholders and Build Burning. Output:
`D:\exvs_research\_shared\ob_dataless_vs_gvs.json` (per row: hash
equality, GVS pack presence, GVS roster).

### 1.2 Fully built units that are only strikers

14 main-series ids have every pack present (own model, a playable-size MSC of
85-100 KB compressed like RX-78-2's 97 KB, about 200-320 motion clips) but
are not in any roster; 12 of them also have a `commandlist` entry and a
title-plate row (the Gaia and Pixie variants have neither). Each pairs with a `5xx` row
(the selectable striker) that shares only its effect and sound packs and has
its own model, param, MSC and motion packs.

| Main id | Codename | Reading | Striker id |
|---|---|---|---|
| 1016001 | `001gundam_016gntank_001` | Guntank | 501016001 |
| 1017001 | `001gundam_017dom000_001` | Dom | 501017001 |
| 2012001 | `002zgundm_012methus_001` | Methuss | 502012001 |
| 2015001 | `002zgundm_015hizack_001` | Hi-Zack | 502015001 |
| 4004001 | `004gunf91_004vignag_001` | Vigna Ghina | 504004001 |
| 10006001 | `010turnag_006ssumo2_001` | Sumo variant | 510006001 |
| 13006001 | `013gndmsm_006gmcnn2_001` | GM Cannon II | 513006001 |
| 13007001 | `013gndmsm_007gmcstm_001` | GM Custom | 513007001 |
| 14019001 | `014gndm00_019theins_001` | Throne Eins | 514019001 |
| 15010001 | `015gndmuc_010jesta0_001` | Jesta | 515010001 |
| 15011001 | `015gndmuc_011rezel0_001` | ReZEL | 515011001 |
| 21010001 | `021destny_010gai2wa_001` | Gaia variant | 521010001 |
| 43003001 | `043orphan_003gsonre_001` | Gusion Rebake | 543003001 |
| 45004001 | `045mising_004pixyfd_001` | Pixie variant | 545004001 |

Open question (lead L1): whether a striker call ever loads the main-series
row, or whether these complete movesets are unreachable.

### 1.3 Units registered in VS2 before their data shipped

VS2 already had id rows (and for most of them a VS2 AI script) for units whose
packs only appear in XB or OB:

| Id | Codename | Packs first present | Roster |
|---|---|---|---|
| 14020001 | `014gndm00_020thzwei_001` | OB | OB |
| 14021001 | `014gndm00_021uflgcs_001` | XB | OB |
| 23009001 | `023crosgn_009vigna2_001` | XB | OB |
| 28011001 | `028gunwtv_011harmtv_001` | OB | OB |
| 28012001 | `028gunwtv_012dheltv_001` | XB | OB |
| 28014001 | `028gunwtv_014talges_001` | XB | OB |
| 45003001 | `045mising_003gelghm_001` | XB | OB |
| 45005001 | `045mising_005efrtsn_001` | XB | OB |
| 49006001 | `049orphn2_006flaurs_001` | XB | OB |
| 51005001 | `051buildf_005stabld_001` | XB | OB |
| 1017001, 13007001, 14019001, 45004001 | (section 1.2) | XB / OB | striker only |
| 601001001, 603002001, 613001001 | Zakrello, Quin Mantha, Dendrobium bosses | XB | boss list |

### 1.4 The `999` range: test and placeholder slots

| Id | Present in | Data | Notes |
|---|---|---|---|
| 999001001 | VS2 XB OB | none | `999testxx_001gundam_001`, the test Gundam (section 3). Its id also sits in the param packs of four mobs (`745mising_005grdvin`, `721destny_012blzkwr`, `723crosgn_004desphs`, `768freedm_001imojus`): those param tables were built from the test unit's. |
| 999002001-999010001 | VS2 XB OB | 999006001-999010001 point at RX-78-2's effect pack (999008001 also at its sound pack) | test rows built on RX-78-2 |
| 999022001, 999027001 | VS2 XB OB; XB OB | none | AI scripts `ai_CHR_999TESTXX_022PLAN01_001` (file date 2021-08-17) and `_027PLAN05_001` (2021-11-18); both ids are in the striker table |
| 999043001 | OB (AI only) | none | AI script `ai_CHR_999TESTXX_043PLAN20_001` (2023-11-22), no id row |
| 999029001-999036001 | XB only | effect + sound of Forbidden, Providence, Freedom, Raider, Strike Freedom, Infinite Justice, Destiny, Gunner Zaku Warrior | eight SEED-unit variant rows; OB removed all eight |
| 999047001 | OB | none | in the striker table |
| 999500001, 999600001, 999701001-999704001 | VS2 XB OB | none | range markers or reserved slots |
| 599001001-599004001 | VS2 XB OB | none | `599testxx_001strk01_001` .. `004strk04`: test striker slots |

The `PLANnn` names read as placeholder slots for planned units: the series
digits (`022` Astray, `027` 00 Awakening, `043` Iron-Blooded Orphans) match
real series codes.

## 2. Unused motions ("hidden moves")

Tool: `tools/datamine/motion_usage.py`. A motion is played by the hash of its
FHM2D tree entry; MSC stores it big endian, param tables little endian.
Method check: all 296 RX-78-2 motion hashes are found in its own MSC.

| Status | VS2 | XB | OB |
|---|---:|---:|---:|
| Referenced by the unit's own MSC | 98,240 | 123,961 | 138,990 |
| Only by a param table (assist / projectile banks) | 4,457 | 5,652 | 7,225 |
| Only by the executable | 273 | 396 | 497 |
| Only by another unit's MSC | 150 | 218 | 314 |
| Only by another data pack | 2 | 1 | 4 |
| **Not referenced anywhere** | **90** | **138** | **130** |
| Unhashed entry (cannot be played by hash) | 1 | 1 | 1 |

Across versions, of the motion names that are unreferenced in some version:
74 are unreferenced in all three, 44 exist from XB on and stay unreferenced,
13 were unreferenced in VS2/XB and become param-referenced in OB, and one
(Zudah `aimingmain`) was used in VS2 and dropped from XB on.

### 2.1 OB motions with no reference (130)

"First" = the first version in which the clip is unreferenced (a unit added
in XB shows XB).

| Unit | Id | Count | First | Clips (prefix trimmed) |
|---|---|---:|---|---|
| Gundam X Divider `007gundmx_003gunxdv_001` | 7003001 | 12 | VS2 | a complete `35gdx00` set: `kakentry/kakbgn/kakloop/kakend`, `entry/bgn/recoil`, `exentry/exbgn/exrecoil/exend` (a Gundam DX joint attack), plus `winbgngbitb02` |
| `033gndage_006farsia_001` | 33006001 | 10 | VS2 | `zedas00` set: `tkk21a`, `ex10a..ex14a`, `ex30a/31a`, `ex40a/41a` |
| Phenex `056gndmnt_003phenex_001` | 56003001 | 18 | XB | `armed00` left/right `kakbgn/loop/end`, `rotl*`, `rotr*`, `subguardbgn/end` (armed-armor part motions), `jegana2kak13a` |
| Hambrabi `002zgundm_006hambrb_001` | 2006001 | 9 | VS2 | assist bank: `kumonosuas11c/21c`, `quickchangeas`, `umihebispas10a/31a`, `winbgn02b/c` |
| Gundam Ez8 `008gndm08_001gndez8_001` | 8001001 | 6 | VS2 | `assist00hissatsu11a` begin/loop/end, ground and air |
| Spiegel `018ggundm_004spiegl_001` | 18004001 | 5 | VS2 | `37kakb11a/31a`, `kakun10a/11a`, `kakuy11a` |
| `010turnag_005crnkpl_001` (Turn A series) | 10005001 | 4 | VS2 | `sosie00tokusya3baientry`, `sosie00spattackentry`, `miashei00spattackentry`, `losepose01` |
| Nightingale `026gnbelt_002nitngl_001` | 26002001 | 4 | XB | `psycho00entry/funnel/runbgn/runend` |
| Narrative `056gndmnt_001narrtv_001` | 56001001 | 4 | VS2 | `armed00_wepdef`, `assist_phenex00_exatk11a/wepdef/winbgn03` |
| Full Armor Gundam `046tnbolt_001fagndm_001` | 46001001 | 4 | VS2/XB | `bptank00_wepdef`; a `746tnbolt_001gmthnd` striker shot (`strikershotbgn/loop/end`) |
| Throne Drei `014gndm00_008thdrei_001` | 14008001 | 3 | VS2 | `winpose01`, `winloop02`, `winpose01gtzw` |
| Tieren Taozi `014gndm00_014titaoz_001` | 14014001 | 3 | VS2 | `commander00bgn`, `normal00tksshot21a`, `net00_wepdef` |
| Berga Giros `004gunf91_002brggrs_001` | 4002001 | 3 | VS2 | `denanz00entry11a/hitexit11a/tsuki11a` |
| Impulse `021destny_005impuls_001` | 21005001 | 3 | XB | `dagger00_45chgs11a`, `dagger00_45dpose`, `dagger00_wepdef` |
| Zudah `025gigloo_001zudah0_001` | 25001001 | 3 | XB | `aimingmain` (used in VS2), `45assistentry11b`, `45assistshot11b` |
| `058vlprgs_001overon_001` | 58001001 | 3 | XB | `messala00_tkkpose11a/tkk12a/wepdef` |
| `057buildd_002zeromr_001` / `_002` | 57002001/2 | 3+3 | XB | `bun01henni31b`, `bun02henni30b/31b` |
| High Mobility Zaku II variant `001gundam_010hmzk2m_001` | 1010001 | 3 | VS2/XB | `zaku00entry/kamae/recoil` |
| `059nextgn_002nextgx_001` / `_002` | 59002001/2 | 2+2 | XB | `assist_xdoll00_xdriflemode11a`, `xdwinbgn04entry` |
| Calamity `020gnseed_014calamt_001` | 20014001 | 2 | XB | `assistforbidden00tkkfy21b`, raider `winbgn02entry` |
| Shining Gundam `018ggundm_006shinig_001` | 18006001 | 2 | VS2 | `k_gundam00_deneiloop`, `k_gundam00_wepdef` |
| Arios `014gndm00_009ariosg_001` | 14009001 | 2 | VS2 | `archer00winbgn01/02` |
| Gun EZ `005vgundm_002gunez0_001` | 5002001 | 2 | XB/OB | `assist4`, `guardloop` |
| 15 more units | | 1 each | | e.g. Master Gundam `15fuunsaiki00winbgn03`, God Gundam `20huunsaiki00runloop`, Qubeley `rjaja00boostloop`, Gundam DX `stcannonloop` folder, Dom `dom00tksbentry`, Dahack `assist_trinity_zzztest01`, AGE-3 `wep_net01_wepdef` |

Full list with hashes: `D:\exvs_research\ob\motion_usage.json` (entries with
`"status": "none"`).

### 2.2 Data that turned on later

- Gerbera Tetra (`013gndmsm_003grbrtt_001`): 13 clips
  `special10a..31d assist` are unreferenced in VS2 and XB and referenced by
  an OB param table. The assist was in the VS2 pack two versions before it
  was used.
- Zudah `aimingmain`: referenced in VS2, unreferenced from XB on.

### 2.3 Test motions that are still in use

- 1,507 clips named `..._999testxx_001gundam_001_...` (the test Gundam's
  `kamae`, `boostbgn/loop/end`, `landlong`, `attackhitbk`, ...) ship inside
  84 OB unit motion packs and **are** played by those units' scripts: the
  test unit's base motions became the shared baseline.
- Re-GZ (`017gyakch_003regz00_001`) plays four alternate sets
  `boostendtest`, `boostlooptest`, `jumpbstfalltest`, `landlongtest`
  (`a`..`d`).
- God Gundam keeps and plays `oldkakn01/02/04` ("old" special melee clips).
- RX-78-2's motion pack holds `pvtest_stand` in folder 2 without a hash
  (the same clip exists as `011camera/battle/motion_resource/pvtest_stand`):
  a promotion-video test pose that no script can address.
- Dahack's `assist_trinity_zzztest01` is the only unreferenced test clip.

## 3. Development leftovers from VS2 authoring paths

10,871 of VS2's 12,020 packs keep the build machine's source path of every
member (268,761 paths; XB and OB packs carry none). The paths name content
that the shipped game never presents:

| Item | Path(s) | Still in XB / OB |
|---|---|---|
| Test stage folder | `001stage/805vatest5/`: the only path is one texture inside stage 201's pack (`0x4D1F5138`), authored in the test-stage folder; no test-stage pack ships | yes (inside stage 201) |
| Developer test missions | `051mission/missionscript/900developloca_test_1..5`, `outmission/900developloca_test_1_out.dat` | yes / yes |
| Test GUI movies | `009gui/flash/test/ex35/common/ex35_cardenterdisp`, `009gui/flash/test/vsng/test/join_battle`, `.../test_hud/story_mission_title` | yes / yes |
| Test unit | `003motion/001hito/999testxx/999testxx_001gundam_001/` (145 clip paths: kamae, boost, step, jump, land, run, hit) | yes / yes (section 2.3) |
| Test effects | `eff_000common_006effout_001_test_001`, `eff_002zgundm_012methus_001_test_001` | — |
| Dummy assets | `voice/dummy/onmemory_dummy_bank`, `ingame_hud/weapon_icon/000_000_001_dummy`, `*_body_dummy.rgdprm` ragdolls (V Gundam, Re-GZ) | — |
| Prototype weapon | `002chara/713gndmsm_005gelgat_001/wep_protobrifle00` | — |
| Navigator art variants | `009gui` paths for second-form navigator art: 30 `<navigator>_002` codenames (e.g. `001gundam_002lalah0_002`), `034extgun_001sthesi_007..009` and `099gundam_001haro00_001`. Navigator codenames share the unit id pattern but are not unit ids; every one has a `navi_list` row (L7), so these are listed alternate forms, not cut art | yes |
| Models without an id | GM `1018001`, Zaku II `1019001`, Zaku I `1020001`, Geara Doga `17005001` (model + motion paths and AI scripts, no id row); `717gyakch_002jgdgqs_002` model | — |

`D:\exvs_research\vs2\authoring_paths.tsv` holds every path (`pack<TAB>path`).

## 4. Where the remaining ids are used

`tools/datamine/id_references.py` lists, per id, every plain-data pack, AI
file and the executable that contain it.

- Bosses that actually appear: Zakrello, Perfect Zeong, Quin Mantha,
  Dendrobium, Shamblo, Divinidad, `633gndage_001vagsid`, `642grecon_001grach0`,
  Graze Ein, `651buildf_001psycgm`, the three `654gexvs2_*` originals and
  `662blddrr_001eldaub` are referenced by `012list/boss_list` and by Triad
  mission scripts (`000triad_battle_*`) or `051mission/outmission`.
- The all-missing bosses of section 1.1 are referenced only by
  `for_outgame`, `090sound` packs and the executable: no mission, no boss
  list, no roster.

## 5. Native pass: OB v27 executable (IDA)

Second pass, 2026-12-11 ([PLAN.md](PLAN.md) phase A). Grade **E2** unless
noted: read in the OB v27 executable through the headless IDA MCP, combined
with the E1 data above. Outputs: `D:\exvs_research\ob\ida\`.

### 5.1 Move-guide text (A1)

- The localized text packs are NTXL tables. `Ntxl_DecryptInPlace` adds
  -85/+86/-85/+86 to the first four bytes, inverts bytes 4..15 and removes a
  16-bit LCG keystream from the rest; `tools/datamine/ntxl_text.py` decodes
  them. The command-text pack `0x2FBC5CED` holds 9 languages with 989 records
  each plus one empty placeholder table.
- The command-list names (`800etcetera/commandlist`) are the param-table
  string obfuscation already in `src-tauri/src/format/obf_string.rs`; decoded,
  they are the NTXL keys (`CHR_<codename>_NN`).
- 902 command-list rows, 851 of them with text in every language. The 8
  data-less units of 1.1 have complete move guides (6-12 rows each, every
  language); Gundam Ground Type's guide has two forms with six moves each.
  `014gndm00_024arvarn_001` has seven rows whose keys have no text at all.
  12 of the 14 striker-only units of 1.2 have full guides too.
- 77 text keys have no command row: 26 `TEST_COMMAND_01..26` (several test
  move sets, among them one with a ZERO System activation and one with
  backpack switching and atmospheric entry) and 51 older-style keys without
  the `CHR_` prefix for 15 shipped units (for example a Zeta Gundam set with a
  Waverider charge, a Hyaku Shiki set with a Methuss-linked Mega Bazooka
  Launcher, Crossbone Full Cloth, Banshee, Gouf Custom), i.e. move names of
  earlier moveset drafts.
- 51 rows have keys with no text: AGE-1 (20), Buster (8), Nightingale (8),
  Alvaaron (7), Phantom (7), Char's Gelgoog (1).

Decoded names: `ob\ida\movelist_hidden.json`, `ob\ida\orphan_move_names.tsv`,
`ob\ida\ntxl_commandtext.json` (local; game text stays out of the repository).

### 5.2 Per-id dispatch in the executable (A2)

- Every hidden id of 1.1 and the test strikers occur exactly three times in
  the executable: in `sub_14091BC40` (id -> per-unit creation function; 916
  ids covered, and each of the 662 resolved cases returns its own function), in `sub_1408E76C0` (id -> AI
  script path) and in the sorted id/flag table `dword_1412E3EC0` (929 pairs,
  queried with `flags & 6`). All three cover the whole id table, so presence
  there is registration, not special handling. The `999` ids appear nowhere
  in the executable.
- The executable names 527 AI script paths; 480 files ship. Paths with no
  file include the four test strikers, `ai_CHR_599TESTXX_101SHMBLO_001`
  (a Shamblo test striker, id 599101001), Gallop, Apsalus III, α Azieru,
  `647colony_001rincrs_001`, a SEED mob group (`720gnseed_011fobidn`,
  `720gnseed_012freedm`, `721destny_008strkfr`, `_009injust`, `_010destny`,
  `_011gnzkwr`, `_012blzkwr`), `753gbftry_001theend` and
  `768freedm_001imojus`. Files with no path: GM, Zaku I, Zaku II, Geara Doga,
  `066suisei_004aerreb`, two Missing Link mobs and the three `PLAN` AIs.
  `066SUISEI_005AERERY_001` has a path but no id-table row.

### 5.3 Striker load path (A3)

No code converts a striker id back to a main-series id: the constant
500000000 does not occur in the executable, and no table holds the
main-series ids of the striker-only units except the command list, title
plates, out-game params and sound packs. Strikers run on their own `5xx`
rows; the complete main-series rows of 1.2 are registered but nothing passes
their ids.

### 5.4 AI scripts (A4)

`.aimsexcd` files are MSC bytecode (same magic as `.bscex`) and decompile
with `tools/mscdec.py`. Byte-shingle similarity to every shipped AI shows the
AIs of most data-less bosses are close to the generic mob AI template
(0.5-0.7), while Alvatore (0.18), the Origin pair (0.28) and Gundam Ground
Type (0.33) are purpose-written. Output: `ob\ida\ai_template_similarity.json`.

### 5.5 Voice tables (A5)

Using the `.vot` layout in `src-tauri/src/format/voice_order_table.rs`
(condition kind 4 = unit id equals key), 43 dialogue rows in 16 pilot voice
tables are conditioned on a data-less or striker-only unit as speaker or
partner: Gundam Mk-II variant 8, Alvaaron 5, Throne Eins 5, GN Arms Type-D 3,
Rick Dias 3, Big Zam 2, Psycho Gundam 2, both Psycho Gundam Mk-II slots 2
each, Wadom 2, Vigna Ghina 2, Gundam Ground Type 2, Elmeth, Apsalus II,
Sumo variant, Pixie variant and `zakugs` 1 each. None of these units can be a
partner in OB, so these exchanges cannot play (E2). Two pilot tables
(`vo_0023_p04`, `vo_0051_p01`) hold lines for most of the absent bosses.
Output: `ob\ida\voice_hidden.json`.

### 5.6 Executable-only motions (A6)

414 of the 431 executable-only motion hashes sit in unit-specific native
functions (assist and weapon code, e.g. Xi Gundam's Messer assist, Gabthley's
EX motion, Ace guy TB's Fisher assist), 17 in `.rdata` tables: they are played
natively, not unused. Of the 130 unreferenced motions, 57 have an in-use
sibling of the same stem (a retake or renumbered variant: Farsia's
`zedas00ex..a` clips are superseded by native-played `..ax` clips, Hambrabi's
`kumonosuas11c` by `kumonosuas11a`), 73 have none. The complete orphan sets
are Gundam X Divider's 11-clip `35gdx00` set, Phenex's 12 armed-armor part
clips, Ez8's 6-clip `assist00hissatsu`, Full Armor Gundam's 4 striker /
backpack clips and three-clip sets for Impulse, Narrative and Kapool.
Outputs: `ob\ida\exe_motion_refs.json`, `ob\ida\motion_orphan_sets.json`.

Split by pack folder and unit range (lead L4, E1): all 130 unreferenced
motions and all 496 executable-only ones sit in folder `0/1` of main-unit
motion packs, the bank that projectiles and assists read. The unit's own
body folder `0/0` has no unreferenced motion, and the `5xx`, `6xx` and `7xx`
packs have none either. So OB's cut motions are assist and projectile
animations (the Divider DX set, Phenex armor parts, the Ez8 special assist),
not body moves. Output: `ob\motion_usage_split.json`.

### 5.7 Test and debug features (A7)

- The five developer test missions are registered in
  `051mission/outgame/sceneidtable` (scene ids `0x40647374`, `0xD96D22CE`,
  `0xAE6A1258`, `0x300E87FB`, `0x4709B76D`). The executable holds exactly
  these five ids in one static array written by `sub_1400080D0` at start-up
  and read by no code: the missions are unreachable through the executable.
  Training (`0x589BA93A`) and standard battle (`0x57C27108`) are used by
  several functions.
- `flash/test/ex35` is registered in `009gui/hudidtable` only. The
  `flash/test/vsng/test` movies (`join_battle`, `story_mission_title`) are
  referenced by five UI functions and several tables: they are live UI kept
  in a `test` folder.
- `TestModeParam.debugParam` (read from `27/testmode_lm.json` /
  `testmode_pcb.json` by `sub_1406BE2B0`) carries `locateTestEnable`,
  `locateTestDebugValue`, a 47-slot `debugParams` array, matching group ids,
  `keyDelay`, `ipMode`, `classMatchSearchId` and `liveInitialBufferSize`; all
  are 0 except `keyDelay` 4 in the shipped files. Their readers: 5.10.

### 5.8 Native classes without data (A8)

3,773 RTTI classes carry a unit codename. 139 codenames whose id row has no
data still own classes, and 14 codenames have classes but no id row.

- Weapon classes for data-less bosses: Big Zam `FootClaw`, `StickerLaser`,
  `StickerLaserSwing`; Elmeth `BitMawarikomi`, `BitStayShift`; Psycho Gundam
  Mk-II (ZZ slot) `HandFly`, `ReflectorBit`, `StickerConnectLaser`; Adzam
  `ThrowLeader`; Alvatore `FangShot`, `FangLaser`; Rick Dias
  `MochiLauncher`; `726gnbelt_001psdoga` `FunnelFly`; `566suisei_703gundnd`
  `ReleaseMA`. Every data-less unit also keeps its `CUnitTaskCharacterCHR_*`
  class, and most of their `5xx` striker rows (Big Zam, Elmeth, Gallop, Gaw,
  Psycho Gundam, Apsalus II/III, GN Arms, Alvatore, α Azieru, ...) do too.
- No id row: `066SUISEI_004AERREB_001` (gun-bit swarm, guard and return
  managers), `066SUISEI_005AERERY_001` (`DataStorm`, gund-node assists,
  `InterPlanetaryLaser`), `551BUILDF_006SENGOK_001` (a striker class), the
  common `000COMMON` / `034EXTGUN_000COMMON` bases, and the development
  placeholders `999TESTXX_<series>PLANnn` / `PROG02`, whose class names show
  the moves of the units they stood for (PLAN07 Calamity / Raider assists and
  beam reflection; PLAN08 and PLAN26 funnel curtains and Genesis laser;
  PLAN10 hammer shot and nuclear missile; PLAN14 Force Impulse assist and
  tomahawk; PLAN17 God slash, X shock wave and a Fuunsaiki rush; PLAN19
  psycho field and containers; PLAN22 Messer assists; PLAN27 Qubeley funnel
  control). The shipped units carry their own classes, so the PLAN classes are
  dead code. `999TESTXX_004SINANJ` and `999TESTXX_006COST01..010COST05` are
  test units with funnel and saber-throw classes.

Output: `ob\ida\class_without_data.json`, `ob\ida\unit_classes.json`.

### 5.9 Weapon classes no data selects (A9)

Of 1,372 unit-specific projectile class ids in
`docs/projectile-class-research/projectile-classes.json`, 155 occur in no
param, MSC or plain-data pack in any byte order: 36 belong to roster units
(e.g. Zaku II J `ThrowRockLarge`, Qubeley `FunnelLaser`, Gundam X G-bit and
Leopard assists, Sazabi `FunnelSwarm`, Strike `BeemBoomerang`, Providence
funnel curtain and swarm classes, Blitz `GurRush`, Crossbone X3 `ThrowMaruta`,
Quanta Full Saber `WideCutter`, Try Burning `Reppakuken`, Pharact gun-bit
classes), 39 to data-less units, 60 to codenames without id rows and 21 to
other rows. 47 of the 155 ids appear as immediates in the executable
(factory code; no caller traced). Output: `ob\ida\unused_cmdaction.json`.

### 5.10 Test-mode debug switches (L8)

`TestModeParam` lives behind the pointer at `0x142117E18`; its `debugParam`
block starts at `+0x4F0` and the 47-slot `debugParams` array at `+0x510`.

- Read by game code: `keyDelay` (five netplay functions), `ipMode` (three),
  `classMatchSearchId`, `wanMatchingGroupId`, `liveInitialBufferSize`.
  `locateTestEnable`, `locateTestDebugValue` and `lanMatchingGroupId` are
  loaded and saved with the JSON file but no code reads them: the location-
  test switch is dead in OB.
- Every `debugParams` slot is read through one getter, `0x1406BBEF0(this, i)`,
  which also requires a board-identity check (board id string and serial
  number). The switches therefore act only on development boards, whatever
  the JSON holds. 120 call sites read 44 distinct slots; slots 14, 22 and 31
  have no reader.
- What the slots change (from the code around each read): online matching
  log (hole punching, STUN, entry; slot 18, 26 functions), replay recording
  overlay and replay dump to `./27/<category>/*.bin` (16, 20), network and
  server state readouts (15, 17, 30, 41), lifted HTTP rate limit (5), skipped
  version and service-state checks (7, 8, 13, 27), clock and period overrides
  for event rollovers (10, 11, 12, 32, 40), shortened timers (21, 33, 35, 44),
  a forced value 5 in place of a class lookup in five battle-record builders
  (28), a deliberate crash when an error counter passes 6 (29), debug key
  combinations (34, 36), a unit-select display variant (37) and loading /
  result-flow readouts (24, 25).
- Outputs: `ob\ida\debugparam_summary.json` (slot table),
  `debugparam_index_callers.json`, `debugparam_uses.json` (local).

### 5.11 Voice clips nobody hears (L9)

The 43 dialogue rows of 5.5 have 45 lines. Cue ids are CRC32 of the upper-
case tone name; resolved against the tone names of every pilot
`.nus3audio` (`091waveform/voice/pilot`), 44 lines name a clip that ships and
one does not: the partner line of a Rick Dias exchange in `vo_0003_p03`
exists in no bank. 12 shipped clips are used only by these unreachable rows
and by nothing else in any voice table, so they can never play: five lines of
`vo_0002_p02` for the Gundam Mk-II variant (defeat, lock-on, boss lines), two
of `vo_0003_p03` for Rick Dias, one each in `vo_0010_p04` (Apsalus II),
`vo_0013_p03` (Big Zam, a battle-start line), `vo_0014_p43` (Mk-II variant),
`vo_0023_p05` (Gundam Ground Type) and `vo_0043_p41` (`zakugs`). The other 31
lines reuse clips that also play elsewhere. Output:
`ob\ida\voice_hidden_cues.json`.

### 5.12 Hidden moves of bosses and mobs

Sources: the decompiled scripts of all 224 boss and mob MSC packs in the
mod source tree (`040msc`, each verified byte-identical to its OB
`dplcache` pack) and all OB AI scripts (decompiled with `tools/mscdec.py`;
the user's own mod AIs excluded). E1 for the data, E2 for the input
mapping (engine contract in `docs/msc-research/chrsysparam-action-table-native-contract.md`).

- **Script level: none.** The 224 scripts register 5,905 actions with
  `func_241(hash, callback)`. Only 61 are named by no other script code: 54
  are the AI-request action `0x613494C8` (entered when an AI names it), and
  the 7 unit-specific ones are hit and destruction reactions (Zakrello and
  Dendrobium `destructionbgn`, Dendrobium `damage03`, Quin Mantha
  `upperhit` left/right) that the engine enters on damage. Every attack an
  NPC script defines can be selected by its input layer; with the motion
  result of 5.6 (no unreferenced clip in any `5xx` / `6xx` / `7xx` pack),
  OB ships no move that NPC code cannot reach.
- **AI level: two moves.** AIs press a virtual pad (`sys_1(0x224, 0, …,
  bits)`, timed holds with sub-ops `0x1`, `0x9`, `0xA`). Correlating the pad
  combos of all 478 AI scripts with each unit's commands gives A = `0x100`,
  B = `0x40`, C = `0x80` (A+B `0x140`, A+C `0x180`, B+C `0xC0`, A+B+C
  `0x1C0`; directions `0x4`-`0x20`). For the 169 NPCs that have both an AI
  and a script (105 with input-layer commands, 64 with a `chrsysparam`
  action table, all 14 bosses with data among them), every input-selectable
  command is pressed or requested by hash, except:
  - mob Jesta (715011001): its A+B+C attack (action `0x327D7C4D`) plays
    `ex11a` of the playable Jesta's motion set and makes 25 projectile
    calls. Its AI never presses A+B+C nor names the action: a full special
    attack that no OB battle shows.
  - `746tnbolt_002gmcntd` (746002001): its B melee (action `0x3F4FDB01`,
    GM's `kakbd10a` clip). The AI never presses B.
- Not mapped: action-table rows on button index 1 (shared action hashes such
  as `0xA2236F44`, `0x178D1109`, present on several bosses); the AI input
  that selects them is not identified.

Outputs: `ob\npc_moves_summary.json` (summary), `npc_hidden_moves.json`,
`ai_pad_census.json`, `ai_pad_census_npc.json`,
`boss_actiontable_vs_ai.json` (local).

## 6. Version deltas (B1-B3)

- RTTI unit classes: VS2 2,515, XB 3,106, OB 3,773. VS2 -> XB removed 23,
  among them Guntank `ThrowCoreFighter` (matching its move guide), Rick Dias
  `BinderThrow` / `BinderThrowShot`, Methuss `NotifyRepair` and target
  modifiers, Hi-Zack `AssistSp`, ReZEL `DummyBalloon`, Gerbera Tetra
  `HissatsuGelgoogm`, Alvaaron `FangLaser`, Providence `FunnelBeamCurtain`,
  Zabanya `Missile`, `zakugs` `ThrowSmoke`. XB -> OB removed one (00 Gundam
  `GNBeamSaber`).
- Test and placeholder codenames by version: VS2 `004SINANJ`, `006COST01`,
  `007COST02`, `009COST04`, `010COST05`; XB adds `025PLAN04`, `026PROG02`,
  `029PLAN07`..`036PLAN14`; OB adds `008COST03`, `040PLAN17`, `042PLAN19`,
  `045PLAN22`, `049PLAN26`, `050PLAN27`. The PLAN AIs date 2021-08-17
  (PLAN01), 2021-11-18 (PLAN05) and 2023-11-22 (PLAN20).
- XB `999031001`, `999032001`, `999034001`, `999035001`, `999036001` (SEED
  variant rows of 1.4) are listed in XB's striker table while their model,
  param, MSC and motion packs do not exist; no XB code names them. OB dropped
  all eight rows.

## 7. Leads

- **L4** (done, 5.6.)
- **L6** (done.) The VS2 `012list/*.vgsht2` files are plain param tables
  (magic `A9 B8 AB CD`), not encrypted. Rows VS2 / XB / OB:
  - `boss_list` 8 / 13 / 14, none removed. XB adds Zakrello, Quin Mantha,
    Dendrobium, `642grecon_001grach0` and `651buildf_001psycgm`; OB adds
    `662blddrr_001eldaub`. In OB, Graze Ein, the three `654gexvs2` originals
    and `662blddrr` have empty pilot-name strings and a set flag
    (`0x7C009F91`).
  - `echelon_list` 58 in every version (five tuning values changed VS2 -> XB);
    the second table of the same pack (`echelon_hidden_list`) 19 / 20 / 20,
    each row pointing at a rank of `echelon_list`.
  - `skill_list` 33, identical in all versions.
  - `stamp_list` 268 / 354 / 398, none removed. One navigator stamp (199) is
    disabled (`0xFE2E83D0` = 0) in every version; the three 2020 seasonal
    battle participation stamps are disabled from XB on; four OB stamps
    (364-367) still carry a "tentative" label for friend-CPU customization
    items.
  - No row references a data-less unit. Output:
    `_shared\list_table_deltas.json`, decoded tables under `<ver>\lists\`.
- **L7** (done.) `navi_list` (`0x6FCC0FBA`) rows name a navigator's GUI
  art packs (`009gui/flash/navi/battle` and `.../player`) by pack hash
  (columns `0xBC9FAF15`, `0x6E3EAF61`). All 76 navigator codenames with art in the VS2 authoring
  paths, the `_002` second-form art included, have a row: no navigator art
  was drawn and left unlisted. Rows only grow (VS2 84, XB 109, OB 125; none
  removed). Output: `_shared\navi_list_rows.json` (local, contains names).
- **L8** (done, 5.10.)
- **L9** (done, 5.11.)
- **L10** In-game (E3): load a data-less boss's native weapon classes on a
  template unit to see whether the class code still runs.
