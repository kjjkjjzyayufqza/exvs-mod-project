# Screens and input

Everything here was observed in game on 2026-10-30 (`OBHK0.3_v27`, Debug hook build).

## Screen flow

The whole flow from boot to the end of a play, with key scripts and log proofs, is in
`game-flow.md`. `up` presses through the title and the game data page (`[home] FreePlay`,
`OpeningScreenSkip=SkipAll`) and picks the training panel on the mode select (`ForceTrainingMenu` and
`SkipMultiplayerSelect` stay false: game-flow.md, "Legacy routing switches").

```
title -> start -> game data page -> start -> mode select (training panel) -> machine select -> burst select -> stage grid
      -> Training Setting -> load -> entry motion -> battle
```

| Screen | How it looks | Keys | Wait before next press |
|---|---|---|---|
| Machine select | big unit art, ring of tiles along the bottom, `50:00` timer | `left` / `right` series, `up` / `down` unit, `shoot` confirm, `start` weapon panel | 3 s after the log mark, 1.2 s after each ring move |
| Burst select | "EXバーストの種類を選択してください", four panels | `left` / `right` / `up` / `down`, `shoot` confirm | 2.5 s after the unit confirm |
| Stage grid | "使用するステージを選択してください。", 49 columns x 4 rows | arrows, `shoot` confirm | 3.5 s after the burst confirm |
| Training Setting | title `TRAINING SETTING`, four squad cards, shared rows and `START` under them, STAGE plate | see "Training Setting" below | 7 s after the stage confirm, longer on slow stage previews |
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

Since 2026-11-15 the home version shows the squad cards page (EXVS2-POC HomeTrainingSetting): four cards
PLAYER, PARTNER, ENEMY (敵機1), ENEMY (敵機2), each with ENTRY, CPU LEVEL and its machine render; the shared
rows under them in two columns (CPU auto guard, EX burst gauge, damage display | command guide, detail
settings, `START`) and the STAGE plate on the right. The menu's own rows are hidden.

The cursor opens on the **PARTNER card**. Keys:

- cards: `left` / `right` pick PARTNER, ENEMY 1, ENEMY 2; `down` goes to the rows; `shoot` enters the card.
- in a card: `up` / `down` ENTRY / CPU LEVEL / MACHINE (rows that do not apply are skipped), `left` /
  `right` step the value, `shoot` on MACHINE opens the CPU machine select, `switch` (D) leaves the card.
- rows: `up` / `down` in reading order (left column, middle column, then STAGE); `left` / `right` step a
  value; `shoot` opens the detail settings, starts on START, opens the stage select on STAGE.
- `start` moves to START, a second `start` starts. `switch` on the cards or the rows goes back to a new
  machine select (the play ends, the mode select picks training again). `switch` on the CPU machine select,
  burst popup or stage select goes back one screen with the old value.

`battle` presses `start` once and looks at the frame until the START border is yellow (band 37.5-69 % of
the width, 86.2-90.5 % of the height, yellow share 0.17 against under 0.01 when not selected), then
confirms. Presses sent while the page is still building are dropped, so it presses again after each look.

`--settings` runs before that walk, starting on the PARTNER card. Example, enemy 1's CPU level to the
right once: `--settings "right,shoot,right"`.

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
| Test: lose the stage | `lose` | hook DLL test command (remote input buffer byte 18): a CPU course / Triad stage ends as a counted loss at once; use it instead of waiting for the CPUs |

Prefer a hook test command over waiting whenever a test needs a game outcome (user 2026-11-14: end waits with hooks,
do not spend time waiting); add one to the hook DLL (`RemoteInputBuffer::homeTest`) when a new wait comes up.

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
