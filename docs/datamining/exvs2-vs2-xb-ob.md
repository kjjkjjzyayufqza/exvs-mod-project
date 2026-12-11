# EXVS2 family data mining: VS2, XB, OB

First pass, 2026-12-11. Scope: the shipped data of three revisions, EXVS2
(VS2), Cross Boost (XB) and Over Boost v27 (OB). Revisions later than OB are
out of scope and were not read. Method, tools and output files:
[README.md](README.md). Raw outputs live under `D:\exvs_research\` (local,
not committed).

Evidence grade used below: **E1** = static data only (a pack is present or
absent, a hash or id is found or not found in the scanned corpus). Nothing on
this page was checked in game. "Not referenced" means not found as a literal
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
| Test stage | `001stage/805vatest5/` (one texture borrowed from stage 201) | yes / yes |
| Developer test missions | `051mission/missionscript/900developloca_test_1..5`, `outmission/900developloca_test_1_out.dat` | yes / yes |
| Test GUI movies | `009gui/flash/test/ex35/common/ex35_cardenterdisp`, `009gui/flash/test/vsng/test/join_battle`, `.../test_hud/story_mission_title` | yes / yes |
| Test unit | `003motion/001hito/999testxx/999testxx_001gundam_001/` (145 clip paths: kamae, boost, step, jump, land, run, hit) | yes / yes (section 2.3) |
| Test effects | `eff_000common_006effout_001_test_001`, `eff_002zgundm_012methus_001_test_001` | — |
| Dummy assets | `voice/dummy/onmemory_dummy_bank`, `ingame_hud/weapon_icon/000_000_001_dummy`, `*_body_dummy.rgdprm` ragdolls (V Gundam, Re-GZ) | — |
| Prototype weapon | `002chara/713gndmsm_005gelgat_001/wep_protobrifle00` | — |
| Navigator art variants | `009gui` paths for second-form navigator art: 30 `<navigator>_002` codenames (e.g. `001gundam_002lalah0_002`), `034extgun_001sthesi_007..009` and `099gundam_001haro00_001`. Navigator codenames share the unit id pattern but are not unit ids; not yet compared with `navi_list` (lead L7) | — |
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

## 5. Leads for the next pass

- **L1** Striker-only complete units (1.2): trace whether the striker call
  path ever reads the main-series row (IDA on the OB image; in-game check).
- **L2** Decode the AI scripts of the all-missing units (1.1): they may
  describe the attack sets the units were meant to have.
- **L3** Decode the `090sound/voicetable` records keyed on absent bosses:
  candidate unused voice lines.
- **L4** Run `motion_usage.py` on the `5xx` / `7xx` packs separately and on
  folder `0/1` banks only, to separate projectile banks from cut moves.
- **L5** Move-guide names: decode the NTXL keys of the command-list rows of
  the data-less units (section 1.1) and of the striker-only units (1.2) to get
  their planned move names; keep the decoded text under
  `D:\exvs_research\`, not in the repository.
- **L6** VS2 `012list` tables that are encrypted `.vgsht2` in the unpack
  (`boss_list`, `echelon_hidden_list`, `skill_list`, `stamp_list`): compare
  them with the XB/OB plain packs.
- **L7** Navigator art variants (section 3): compare with `012list/navi_list`
  of each version to find navigator forms that were drawn but never listed.
