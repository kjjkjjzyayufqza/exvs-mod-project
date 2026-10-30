# Screens and input

Everything here was observed in game on 2026-10-30 (`OBHK0.3_v27`, Debug hook build).

## Screen flow

The test config boots straight to machine select (`[config]` `ForceTrainingMenu`,
`SkipMultiplayerSelect`, `Enable30MinMode`, `OpeningScreenSkip=SkipAll`).

```
black screen -> "しばらくお待ち下さい" -> machine select -> burst select -> stage grid
             -> Training Setting -> load -> entry motion -> battle
```

| Screen | How it looks | Keys | Wait before next press |
|---|---|---|---|
| Machine select | big unit art, ring of tiles along the bottom, `50:00` timer | `left` / `right` series, `up` / `down` unit, `shoot` confirm, `start` weapon panel | 3 s after the log mark, 1.2 s after each ring move |
| Burst select | "EXバーストの種類を選択してください", four panels | `left` / `right` / `up` / `down`, `shoot` confirm | 2.5 s after the unit confirm |
| Stage grid | "使用するステージを選択してください。", 49 columns x 4 rows | arrows, `shoot` confirm | 3.5 s after the burst confirm |
| Training Setting | title `TRAINING SETTING`, ten rows, `START` at the bottom | `up` / `down` rows, `left` / `right` values, `shoot` confirm | 7 s after the stage confirm, longer on slow stage previews |
| Battle | HUD; the unit lands | | 9 s after `player placed` |

There is no way back from the Training Setting reached through the menus: `melee` and `switch` do
nothing there. Restart the client.

## Reloading a running battle

`start` in battle opens a second Training Setting with `再スタート` on top and four buttons at the
bottom. The cursor opens on the 1P unit row; a second `start` jumps it to `設定反映` (apply settings),
and confirm rebuilds the battle: `gametest.py reload` plays exactly that and waits for the new
`player placed` line. The other buttons: `反映せずにゲームに戻る` (back without applying),
`トレーニングを終了する` (end training), `ゲームモード選択に戻る` (back to mode select).

Rows of that page below the 1P unit row: stage, CPU machine, CPU select, CPU level, CPU auto guard,
EX burst gauge, damage display, command guide, detail settings. `reload --settings "<keys>"` plays
row edits between the two Starts (about 250 ms between presses). The EX burst gauge starts at 0 %,
so neither awakening nor a burst attack can be tested; `reload --ex-full` (down 6, right 2:
0 % -> 50 % -> 100 %) sets it to 100 %, and the page keeps the value across later reloads
(checked 2026-10-31). With the gauge full: `shoot+melee+jump` awakens, the same input again is the
burst attack (`burst --keys "shoot+melee+jump,wait:2500,shoot+melee+jump"`).

Measured 2026-10-30: about 10 s to a playable battle, and a pack copied by `deploy-packs` while the
battle was running was in use after the reload. Seen with effect packs, a model pack (new material
variant) and a hook plugin build, whose pending generation went live at the reload. Motion, param
and script packs have not been tried this way.

## Machine select ring

The cursor opens on Gundam (RX-78-2), series 0. `left` wraps to the last series. To find a unit:

```powershell
python gametest.py up
python gametest.py press "left" --menu
python gametest.py shot --tile 800
```

Read the name band and repeat. Series order from the end: RESHAPE (`left,left`), the G Generation
series with Wing Gundam Zero Rebellion (`left`). Write the found path into SKILL.md section 5.

## Stage grid

Opens with the cursor on Side 7 (column 3, row 3, counting from 0). GVS tutorial is two rows up and one
column right: `up,up,right` (`gt_session.STAGE_GVS_TUTORIAL`, the default of `--stage`). The preview
band shows the name of the tile under the cursor.

## Training Setting

Rows top to bottom: 1P unit and stage (both grey, not editable), CPU machine, CPU select, CPU level,
CPU auto guard, EX burst gauge, damage display, command guide, detail settings, `START`.

The cursor opens on **CPU machine**. Confirm there opens the enemy machine select, which is the
classic wrong turn. `battle` therefore presses `down` one at a time and looks at the frame until the
`START` border is yellow (band 30-70 % of the width, 86.5-92.5 % of the height, yellow share 0.085
against 0 when not selected), and only then confirms. Presses sent while the page is still building
are dropped, which is why a fixed count of presses does not work.

`--settings` runs before that walk, starting on the CPU machine row. Example, CPU level to the
right once: `--settings "down,down,right"`.

## Buttons and moves

| Button | Key | Note |
|---|---|---|
| A shoot | `shoot` | also menu confirm |
| B melee | `melee` | |
| C jump / boost | `jump` | |
| D switch target | `switch` | |
| Sub | `shoot+melee` | A+B |
| Special shot | `shoot+jump` | A+C |
| Special melee | `melee+jump` | B+C |
| Burst | `shoot+melee+jump` | A+B+C |

Levers are relative to the lock target: `up` towards it, `down` away. `up+melee` is front melee,
`left+melee+jump` left special melee. A boost dash is two taps of `jump`, the second held:
`jump,wait:70,jump:450`; BD melee adds `up+melee` to that. The full list is `scripts/gt_moves.py`.

Confirmed in game with Extreme Gundam Mk-II on 2026-10-30: all 26 moves of `scripts/gt_moves.py`
take the input and run without a crash (`sweep`, after the carrier fix). Earlier
crashes on `special_melee_front` and the assist moves were that unit's bugs, not input problems.

## Debug hotkeys (foreground only)

| `hotkey` | Key | Effect | Log line |
|---|---|---|---|
| `pause` | T | toggles a manual pause | `[GamePause]` |
| `slow` | Y | cycles normal, slow 1, slow 2 | `[SlowMotion]` |
| `freecam` | F | free camera | `[CameraDebug]` |
| `hideui` | M | hides the battle HUD | `[BattleGuiHider]` |

Each needs its `Enable...` switch in `[debug]` of `config.ini`; the keys can be rebound there.
