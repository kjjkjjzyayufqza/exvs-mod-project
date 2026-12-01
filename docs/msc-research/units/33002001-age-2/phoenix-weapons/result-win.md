# AGE-2 Phoenix (form 4): win performance

**Status:** E1 static. Round 11 of the redesign built 2026-11-28 evening (section 7): everything deployed
with the game closed, the Msc pack `0x53B845B2` included at the user's request (19:55). Not run in game.
**Unit:** 33002001 Gundam AGE-2 Normal (and the white variant 33002002, which shares the Msc pack `0x53B845B2`
and the Motion pack `0xF315CA20`)
**Request (user 2026-11-28):** check whether Phoenix lacks its win / lose performances; lose stays the normal
mode's. Later the same day: redesign the win (section 6), then "开始实现到游戏中，不需要开启游戏实测".

Background: [result-performance-corpus-survey](../../../result-performance-corpus-survey.md) (chain, selector,
§4.1 for this change). Parent page: [README](README.md).

## 1. What a Phoenix win did before

| Step | Before this change |
|---|---|
| Selector writer `func_1190` (per frame through `func_882`) | `func_1178()` is true for forms 0, 2 **and 4**, so form 4 wrote `0` |
| Slot 0x34 tick for `0` | `func_875`, the mode 1 rifle win |
| First tick frame | `func_1182()` = mode 1 setup: retires the Phoenix residents (`phoenix_leave_form`), swaps `body_px` back to `body_normal`, installs the mode 1 tables |
| Seen | the unit turns back into normal AGE-2 and plays `winbgn01_sht_air_fr` with the rifle |

Lose (`func_878`) also starts with `func_1182()` and plays mode 1's `losepose01_sht_air_fr`. Per the user it stays
that way. Result C (`func_879`) plays row 0x50 of whatever tables are installed.

## 2. The Phoenix win (first build, the saber version)

Superseded by section 7: the selector and binding below stay, the tick, the 0x4E rows and the clip are
replaced. Source: `E:\XB\mod\040msc\033gndage_002gnage2_001\2.c` (the user packs the Msc).

| Part | Change |
|---|---|
| Selector | `func_1190`: `global143 == 4` -> `func_184(4)` before the `func_1178` test. No AGE-2 script registers 4 (vanilla 0 / 1 / else, the white install skin 3) |
| Binding | `func_1211`: `func_186() == 4` -> `sys_1(0x10001, 0x2, 0x34, phoenix_result_win)` |
| Motion row | `func_1212`, form 4 branch: row 0x4E of tables 3 and 4 = `0x8FE1A4BA` (was the mode 1 folders `0x2596A2A6` / `0xBD67E2B4`, which only `func_875` / `func_876` could reach, after leaving form 4) |
| Tick | `phoenix_result_win` (after `phoenix_enter_form`) |

`phoenix_result_win`, first frame:

1. Form 4 already up (`global143 == 4` and `phoenix_control_flags & 1`): end a running attack
   (`phoenix_action_cleanup`), end the shield if it lives, dock every funnel at once (`phoenix_request_dock`).
   Otherwise build form 4 with `phoenix_enter_form()`: `body_px`, Phoenix tables, hover vernier, 14 residents.
2. `global170 = 0`, `func_891(1)` = the melee assembly (`func_896`: both saber hilts in the hands, blade
   `0xE5E9618E`, head shell).
3. Camera `sys_53(0x4, 0x53084E10)` (AGE-2's melee win clip in `02winlose`), `func_74(0x4E)`, `func_351(0, 0)`,
   `sys_51(0x20000, 0, 2, 0, 2)`.

Later frames copy vanilla `func_876`: `func_358()`, `sys_4A(0x5, 0x4, 0xFF, global20, 0xF)`, blade effect
`func_901(2)` at frame 98, `func_902()` at 106; SE `0xB122AD71` at 1 and 76, `0x56A95D29` at 40 and 102.
Left out of `func_876`: `sys_4B(0x3, 0x28D087A0)` (Phoenix carries no rifle) and the frame 40 `sys_47(0x10, ...)`
turns of the `wep_katanomal` shoulder parts (Phoenix mounts none). No pilot voice, as in vanilla.

Why the tick builds the form itself: the slot 0x34 binding runs only on the script start path
(`func_1 -> func_880 -> func_1209 -> func_1211`). The selector is native storage. An awakening win can only be
bound if that path runs again at the result, so the result most likely restarts the script with globals back to
mode 1 (survey F3, E1 inference). Vanilla `func_877` rebuilds mode 2 the same way (`func_1183`). If the script is
not restarted, branch 1 above keeps the Phoenix body and docks the funnels.

## 3. Motion

The mode 1 win folders key their tracks to `body_normal` `0x6ABAC5E0` (and the saber / shoulder parts), so they
do not animate `body_px` `0x58505831`. A single-file clip (model key 0) plays on the current body, like every
other `phoenix_*` clip.

| Clip | Id | Source |
|---|---|---|
| `phoenix_age2_winbgn02_stk_air_fr` | `0x8FE1A4BA` (CRC-32 of the name) | body track of AGE-2 folder `0xBD67E2B4`, `0/0/71/001hito_033gndage_002gnage2_001_winbgn02_stk_air_fr.nuanmb`, bytes unchanged |

Added to `E:\XB\mod\003motion\001hito_033gndage_002gnage2_001` with `exvs2_json add-motion --in-place`
(structure backup `E:\XB\mod\_backup_20261128_age2_phoenix_win\`), `check_fhm2d_structure.py --motion` PASS
(725 files), packed with `xbmod_sync.py pack` to `tmp/age2-phoenix-win-20261128/packages/0xF315CA20.fhm2d`
(read back, PASS). The saber parts get no track of their own (as in every Phoenix melee clip).

## 4. Source sync found on the way (2026-11-28)

`E:\XB\mod\040msc\033gndage_002gnage2_001\2.c` / `0.c` were the 11-22 12:20 sources. The game ran a later
build from an evening session on 11-22: `tmp/exvs2-json/age2-phoenix-burst-static-sync-20261122/source/2.c` and
`tmp/exvs2-json/age2-phoenix-swap-weapon-slots-20261122/source/0.c`. Each compiles byte for byte to the live
`2.dscex` / `0.bscex`. Those changes were the HUD slot swap, voices, the burst finisher and the 72-frame rounds.
Both were copied into E:\XB\mod before this edit (old files in `E:\XB\mod\_backup_20261128_age2_msc_source_sync\`).
A rebuild from the old source would have reverted that evening's work.

## 5. Checks

Static, 2026-11-28: `msclang.py` compiles (299312 bytes); `check_msc_ai_blocks.py`,
`check_msc_opaque_func_ptrs.py`, `check_msc_action_shape.py` OK; decompiled read-back shows the writer, the
binding to the new tick and both 0x4E rows.

In game (pre-registered):

```text
H  a battle that ends with AGE-2 winning in Phoenix form plays the Phoenix win
P  body_px stays, funnels on the arms, both sabers lit, AGE-2's melee win motion and camera, saber SE
F  the unit turns back into normal AGE-2 / T-pose or frozen body / no sabers / crash at the result
```

Also check: a win in mode 1 (rifle win, unchanged), in mode 2 (DODS win, unchanged), a lose in Phoenix form
(mode 1 lose, by design), and the same on the white variant 33002002.

## 6. Redesign in progress: funnels spread (user 2026-11-28)

The author asked for a different win: the funnels spread out, body motion and camera from AGE-FX's default win
(`func_1231`: `winbgn01_sht_gnd_fr`, camera `0x54EDDD08` in `02winlose`, 14 C-funnel bullet rows at the first
frame, SE `0x81A0F350` at f60 / f85), and a new Phoenix-only win line. Sections 2-3 above are the built saber
version, kept until the new one is chosen and built.

Previews (local, `local-note/mod-preview/age2-phoenix/`): round 1 (`phoenix-win.*`, invented wing / halo / orbit
layouts) was rejected; the author asked to see the real camera, skeleton and funnel models. Round 2 is a WebGL
stage page (`phoenix-win-stage.html`, `preview.py stage`) with two options built on AGE-FX's own C-funnel clip
(`wep_posefun00` model, 6 large + 8 small funnels):

| Option | Funnels |
|---|---|
| D | all 14 leave the arms at f0, join AGE-FX's paths at f12 (paired by least flight), snake low in front, crown above the head at f90, fast swirl f90-114, fly back from f112, docked by f156 |
| E | as D until f90, then the crown holds |

Facts found while building the page (E1 static unless marked):

- The camera's unit origin is not the feet. `sub_140645860` adds the unit's local vector at +0x430 and the
  characterparam vector `0x38FDFC10` / `0x4FFACC86` / `0xD6F39D3C` (0 on AGE-2) to the unit position. Over all
  1169 clips of `02winlose` the last shot's look-at height has a median of 1.0 (mostly -2 to 5), so the origin sits
  near the body centre; the page uses 10 (the humanoid `CENTER_RT` bind height). The writer of +0x430 is not
  traced. The camera table editor puts the unit's feet at the origin, so its previews sit about 10 low.
- AGE-FX's win clip floats the body: `BASE` is authored at (0, 5.67 .. 10.7, 18 .. 19.8) under `CENTER_RT`
  (0, 10, 0), so the hips are 15.7 .. 20.7 high and about 19 forward.
- The posefun clip's root is assumed at the unit's feet (its crown at f90 then sits on the head; with it some
  funnels go 6 under the floor around f64, as authored). The clip jumps to a parking spot at f115.
- Phoenix parts by jnttbl: `0x8` `TE_L`, `0xC` `TE_R`, `0x1A` `ATH_TE_L90`, `0x1B` `ATH_TE_R90`, `0xE` `ATAMA`.
  The head mesh only stands upright on `ATH_HEAD`; on `ATAMA`'s axes it would lie on its side, so the page uses
  `ATH_HEAD` (the in-game attach is the open question noted in the unit README).

Round 2 was rejected too. Author rules (2026-11-28): the funnels are never recalled and the pose lasts forever; the
camera first frames the whole body, then the back (wing) funnels launch, scatter at random around the body and
all aim forward; design the camera with it; the motion may change a little. Round 3 (`phoenix-win-r3-stage.html`)
has three authored cameras written with the fields of a `02winlose` row, so the chosen one goes into the table as
is: F (front, ripple launch, pull back and rise, slow drift), G (orbit to behind the shoulder for the launch, on
round to a low front hero shot), H (all launch on one frame, snap back, dolly zoom). Points come from a seeded
shell around the body centre with the front kept clear and a floor of 8.

Round 4 (author, with a reference photo and a sketch): open in a floating pose with the arms spread wide and the
palms open, then blend into other motion; the funnels launch from the back, each flies its own random lap around
the unit, then they line up behind it in a rounded-square ring that frames the whole body, noses forward, held
forever; oppressive and cool. `phoenix-win-r4-stage.html`: the AGE-FX clip frozen on its first frame for 80
frames under an arm / leg pose layer, blended into the clip over f80-130; open hands (`wep_hand_par00l/r`); laps
r 16-26 leaning up to 55 degrees, 100-135 frames; ring 44 x 42 behind the body by f257; a low front camera held
forever. Building it needs a homemade motion (the opening pose and the blend baked into a Phoenix clip) besides
the camera row, the funnel formation in the plugin and the MSC tick.

Round 5 (author on round 4): faster, wider laps (radius 26-40, 60-80 frames a lap); the way back now flies on past
the place to a point behind it, turns round there and slides straight forward into the place, nose first (aim,
then plug in). The author keys the body motion by hand in Blender (body only, no funnels):
`phoenix-win-r5-body.blend`, read back with `blend_bridge.py import`.

Round 6 (author on round 5): the funnels come into the ring from further back, and in order: they turn round
behind their places and wait aimed, then plug in one by one, clockwise as seen from the front, from the top right
round to the last one at the top left (every 6 frames, f169 to f254). Round 7 makes that fill faster: all wait
aimed until the last is back, then they plug in every 3 frames (f205 to f244). Round 8 removes the wait: the
laps are timed to end together (f126), so all 14 turn round behind the ring at once and the clockwise fill starts
right away (f168 to f207). Round 9: the ring is not laid out behind beforehand. The funnels keep circling after
their first lap; from the top right, clockwise, each place in turn is taken by the circling funnel nearest it,
which peels off, turns behind the place and plugs in without stopping, while the rest keep circling (f135 to
f180). The body plays the author's hand-keyed motion (arms and head reworked on every frame, read back from
`phoenix-win-r5-body.blend`). Round 10 adds a last camera shot: after a 55-frame front hold the camera cuts to the
top right (the viewer's right, high) looking down-left at the unit and its ring for 9000 frames, drifting very
slowly (table-row fields in `phoenix-win-r10-stage.json`). Round 11: the front hold becomes a 99-frame slow
pull-back (distance 54 -> 68), and the last shot lasts 60 s (3600 frames), travelling linearly from the top right
to the bottom left round the front (yaw -40 -> 40, pitch -30 -> 8, distance 84 -> 74); `phoenix-win-r11-stage.json`.

The author accepted round 11 and asked for the build (2026-11-28 evening, no game run): section 7.

## 7. Round 11 in game (built 2026-11-28 evening)

The game plays what the stage page draws: the body clip is the author's hand-keyed motion, the camera is
the page's five shots written as `02winlose` rows, and the funnels fly a path baked from the page.

### 7.1 Timeline (frames of the win tick, 60 fps)

| Frame | Body | Funnels (plugin) | Camera clip `0xD81D250B` |
|---|---|---|---|
| 0 | form 4 built or kept (attack ended, funnels docked); open hands; clip `0xEA204D79` starts; Phoenix win line | docked | shot 1 (40 f): low front, whole body |
| 30-56 | arms-wide opening, then the author's motion | one launches every 2 frames, L01, R01, L02 .. R07 | shot 2 (90 f) from f40: out and up to the right |
| 42-180 | | each laps the body on its own circle; from the top right, clockwise, the nearest circling funnel peels off, turns behind its place and slides in | shot 3 (55 f) from f130: back to the front, low |
| 180 | | the rounded-square ring behind the unit is complete, noses forward, held for good | shot 4 (99 f) from f185: slow pull-back |
| 284-3883 | the clip ends on frame 329 and holds its last pose (as AGE-2's vanilla win clips do) | held | shot 5 (3600 f): top right to bottom left round the front; then the camera stays |

### 7.2 Parts

| Part | What | Where |
|---|---|---|
| Selector, binding | unchanged from section 2 (`func_1190` writes 4, `func_1211` binds `phoenix_result_win`) | `2.c` |
| Tick | `phoenix_result_win`: first frame builds or keeps form 4, `func_891(0)` (shot assembly: no rifle, chest, head), swaps the fists `0x6266F9EB` / `0x9869C488` for the open hands `0x626569E8` (joint `0x8`, TE_L) / `0x986A548B` (`0xC`, TE_R) as vanilla `func_1020` does, `sys_53(0x4, 0xd81d250b)` (no third argument: no clock cut-off, the last shot runs 60 s), `func_74(0x4e)`, `sys_58(0x9, 0x80404553)`; every frame `phoenix_win_clock` = frame + 1. The saber effects and the melee win SE are gone | `2.c` |
| Hook ABI | `phoenix_win_clock`, compiled global 800 (appended after 799); reset in `phoenix_enter_form` | `2.c`, plugin `kWinClockGlobal` |
| Motion | `phoenix_age2_winbgn03_sht_gnd_fr` = `0xEA204D79` (CRC-32 of the name), single file, 330 frames, rows 0x4E of tables 3 and 4 in form 4 (`func_1212`) | Motion pack `0xF315CA20` |
| Camera | clip `0xD81D250B` = CRC-32 of `phoenix_age2_win`, rows `crc32(name + "_1")` .. `"_5"` (`0x85D486CF`, `0x1CDDD775`, `0x6BDAE7E3`, `0xF5BE7240`, `0x82B942D6`), data num 4069-4073, kind 3 on the first shot, origin 2, orientation 3, `DIR_FIX` 1 like every `02winlose` row | common pack `0xCB665375` `camera/parameters/02winlose.vgsht2` |
| Voice | situation `0x80404553` = CRC-32 of `PHOENIX_WIN`, the win row `0xD81AC5A0`'s chance / priority / hearing copied; cues `vo_33_p02_phoenix_win_01`..`_04` (`0x3A09B9A1`, `0xA300E81B`, `0xD407D88D`, `0x4A634D2E`) = copies of `win_me_01`, `atk_ex_97`, `g_sta_01`, `win_01` until the author replaces them | vot pack `0x6D093B52`, bank pack `0x9C574409`, loose `VO_0033_P02_0_01_ST_01.nus3audio` |
| Funnels | the plugin flies the baked path while global 800 is not 0 (EXVS2-POC `age2_Phoenix/PhoenixWinShow.h`, process.md 8.49) | `exvs2_projectiles.dll` |

The line plays on the first frame because that is where the result ticks that have their own line play it
(the round 11 page had it at f180, when the ring closes). Whether it replaces the pilot's generic win line or
both play is not known (no game run).

On 2026-11-29 at 15:20, the first two Phoenix win cues were replaced with 「よく飛んでくれたな、フェニックス。」
and 「これが、俺の戦い方だ。」. The installed VOT situation `0x80404553` now selects between those two cues
with its existing 100% player chance and 50% other-unit chance. NUS3BANK and NUS3AUDIO were synchronized and
validated. The Scene Director preview mutes unmapped pilot requests and its optional Pilot line plays the
generic win; normal battle result playback of the new cues has yet to be tested.

### 7.3 How each part was made (repeatable)

- Motion: `blend_bridge.py game phoenix-win-r9-body.anim.json --skeleton <body_px .nusktb> -o ...nuanmb`
  (repo motion writer through the unit-port converter, stock layout, keyed every 2nd frame past 256 frames,
  no `ATH_*`), then `exvs2_json add-motion --in-place`. Read back: even frames match the preview clip within
  1e-5 on every bone; odd frames are the engine's interpolation between keys (at most 1.65 at a hand during
  the fastest arm move); the 14 mounts match exactly during the launches.
- Camera: `camera_rows.py phoenix-win-r11-stage.json --option Y --name phoenix_age2_win --tables <camera/parameters>`;
  the written table read back with the stage page's own clip reader gives the authored camera on every frame
  (error 0); the 4068 old rows are byte-identical. The table now also carries the 23 rows (9 `01waza`, 14
  `02winlose`) that `E:\XB\mod` held since 2026-10-25 and the game copy lacked (no `2.c` names them).
- Funnels: `member_paths.py phoenix-win-r11-stage.json --option Y` (per mount: launch frame, settle frame,
  the mesh matrix of every frame between; refuses a member that docks again or still moves at the end), then
  EXVS2-POC `tools/age2_phoenix_win_show/bake_win_show.py` (model axes from the funnel skeleton's root bind).
  Check: the funnel mesh drawn from the plugin's frames lands on the page's mesh on every baked frame (gap 0).
- Voice: `cargo run --example add_age2_phoenix_win_voice` on the `E:\XB\mod` files. The game's
  `nus3audio` was newer (the author replaced the four change lines on 2026-11-22 14:54), so it was copied
  into `E:\XB\mod` first; the bank, never rebuilt after that, now carries those lines' new lengths too.

### 7.4 Delivery (2026-11-28 19:43, game and LMGUI closed)

`xbmod_sync.py pack` -> `gametest.py deploy-packs` (backup `tmp/ai-game-test/backup/20261128-194317`, the four
`.vgsht2` moved there) for `0xF315CA20`, `0xCB665375`, `0x9C574409`, `0x6D093B52`; the loose `nus3audio`
renamed over the game's copy (old one in the same backup); `xbmod_sync.py compare` = equal for all four.
Plugin Debug build deployed by the build script. `E:\XB\mod` backups: `_backup_20261128_age2_phoenix_win_r11\`.
MSC: compiled to a scratch `2.dscex` (299168 bytes, removed again) for the gates only; `check_msc_ai_blocks`,
`check_msc_opaque_func_ptrs`, `check_msc_action_shape` OK; the decompiled read-back shows the tick on global 800
and both 0x4E rows on `0xEA204D79`. The 11-22 Msc pack had no selector 4 at all (the first, saber build was never
packed), which is why the scene director's Results tab listed no Phoenix win: it dry-runs the script the game loaded.
Its global 800 is an unused slot of the 2048-word global block (0), so the plugin started nothing with it.

19:55, the user asked to pack everything: `2.c` compiled into `E:\XB\mod` `2.dscex` (299168 bytes, gates OK; `0.c`
compiles to the deployed `0.bscex`), Msc pack `0x53B845B2` deployed (backup `tmp/ai-game-test/backup/20261128-195536`),
Debug `bngrw.dll` (the 17:08 scene-director voice fix) and the plugin (back melee tracking 90, POC process.md 8.50)
copied with hashes checked (backup `tmp/ai-game-test/backup/20261128-195532-age2-win-dll-plugin`); LMGUI.exe rebuilt
byte-identical to the deployed one, left as is. `xbmod_sync.py compare` = equal for all five packs.

### 7.5 In game (pre-registered)

```text
H  a win in Phoenix form plays round 11 as on phoenix-win-r11-stage.html
P  open hands, arms-wide float then the author's motion; funnels launch f30-56, lap, plug in clockwise from the
   top right, ring complete by f180 and held; camera: front, right, front low, pull-back, 60 s top right ->
   bottom left; the Phoenix win line
F  normal AGE-2 rifle win (Msc not packed) / T-pose or frozen body / funnels stay docked or jump at launch
   (log line "win show: resident .. mount gap" shows the gap) / camera stuck or cut / crash at the result
```

Also check: the white variant 33002002, a win right after an attack with funnels out, a win in the air.

## 8. Extra assist in selector 4 (2026-11-29)

**Status:** The author saw an extra assist in game. At 14:40:43 the scene director started
the win and the game log recorded 14 Phoenix funnel launches on frames 30–56. The character
count rose from 2 to 3 while the projectile count stayed at 14. The log does not identify the
extra character. Evidence: `E:/OBHK0.3_v27/EXVS2-debug-20261129-142046-67532.log:3018`.

The R11 tick still contained `sys_51(0x20000, 0, 0x2, 0, 0x2)` from the saber version.
This is the same independent striker request as `func_876`, the second vanilla win choice.
Its slot is `strikertable` slot 1 (zero-based index 0), separate from the Phoenix residents.

The source fix removes that call from `phoenix_result_win`. The scratch compile and three
MSC checkers pass. Before/after decompilation confirms the change is one call deletion.
On 2026-11-29 at 14:48, the MSC, motion, camera, VOT and bank packs were rebuilt from
`E:/XB/mod`. MSC pack `0x53B845B2` was installed, and all five deployed packs and the loose
NUS3AUDIO match their authoring sources. The fix awaits game verification. Reproduce from
a fresh battle, so a previous preview's assist cannot be mistaken for a new spawn.

```text
H  the copied sys_51 request spawns the extra assist on Phoenix win
P  selector 4 runs the Phoenix scene with 14 funnels and no added character; selector 1 still summons its assist
F  selector 4 adds the same assist or loses the Phoenix scene; or selector 1 loses its assist
```
