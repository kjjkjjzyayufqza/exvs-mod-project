---
name: ai-game-test
description: Launch and drive EXVS2 Over Boost yourself to verify a change in the real game - boot the LM and client, walk the menus into a training battle, press moves, capture frames, read the run log, trace tasks in memory, triage crashes with IDA, deploy packs and plugin builds, clean up. Runs in the background by default, so the user's desktop, focus and keyboard are left alone; it can switch to the foreground at any time. Use whenever a change needs in-game evidence, when the user reports a crash or wrong behaviour in game, when asked to test, run, try, smoke test, reproduce or verify something in game, or before handing a build to the user. AI驱动游戏测试, 实机测试, 开游戏测试, 后台测试.
---

# AI-driven game test

The agent runs the game itself and sees what it does. Do not invent a new way to drive the game:
everything below goes through one CLI, `scripts/gametest.py`. Background and design:
`docs/ai-game-test.md`. Agent contract: `CLAUDE.md` / `AGENTS.md` (InRepoWork, Over Boost only).

## 0. Rules (read these first)

1. **Chain commands with `&&`, never `;`.** A failed step must stop the chain. On 2026-10-30 a failed
   `battle` followed by `;` sent battle keys into the menus: they confirmed the default unit and
   stage and opened the enemy machine select. The tool now refuses battle keys outside a battle
   unless `--menu` is given, but the rule stands.
2. **Stage: GVS tutorial (GVSチュートリアル), not Side 7** (user decision). `battle` does this by default.
3. **Background is the default and the rule.** The user keeps working while tests run. Use the
   foreground only when the task needs it (section 3) and go back at once.
4. **A client you did not start belongs to the user.** Run `status` first. If the game is running
   and this session did not start it, ask before any `up`, `down` or `battle --restart`.
5. **Fix the batch, then test.** When the user reports many defects, fix them all first and do the
   full in-game pass last (user decision 2026-10-30); use single moves only to reproduce a crash.
6. **Clean up** (section 9): stop what you started, restore `config.ini`, leave no test state behind.
7. **Privacy.** `config.ini` holds tokens: never print or quote it. Never read or report the title
   of the user's foreground window. Background frames contain the game window only.
8. **Scope.** Over Boost (`vsac27_Release.exe`, `OBHK0.3_v27`) training mode only. No online play, no
   later revision. `E:\XB\mod` is the user's source tree: this skill only writes the install under
   `E:\OBHK0.3_v27`, always with a backup.

## 1. Setup (once per machine)

```powershell
cd .cursor/skills/ai-game-test/scripts
python -m pip install -r requirements.txt
python gametest.py status
```

Needs: Python 3.11+, the game in `E:\OBHK0.3_v27` (override with `EXVS2_GAME_ROOT`), the debug hook DLL
deployed there (it exports the remote input buffer), and the network adapter named by
`InterfaceName` in `config.ini` connected. Run everything from `scripts/`. Artifacts go to the
gitignored `tmp/ai-game-test/` (`shots/`, `backup/`, `config.ini.original`, `mode.txt`).

## 2. The whole loop in one screen

```powershell
python gametest.py status
python gametest.py deploy-packs E:\XB\mbon_test --dry-run
python gametest.py deploy-packs E:\XB\mbon_test
python gametest.py battle --restart --ring left,left,down --expect-unit 900000006
python gametest.py sweep
python gametest.py crash
python gametest.py deploy-packs <folder of the next build>
python gametest.py reload
python gametest.py sweep --only melee_n
python gametest.py end-training
python gametest.py down --all
python gametest.py config-restore
```

A boot takes about 50 s: the client runs alone (`[home] Standalone`, the default) and `up` presses
through the title and the game data page itself (as a guest; `up --card` enters with the card in `card.ini`, whose
data comes from the configured server: yes waits for the game's `[LOAD_CARD_W-MISSION` line; a new card's second play
asks プレイヤー登録 first, answer it once by hand with decide on いいえ; one card per running client, the hook DLL
stops a second client with the same card). With `[home] Standalone = false` the LM starts first
(about 30 s more) and `battle --restart` keeps it running. The walk into a battle takes about 40 s;
`end-training` ends the battle and waits for the mode select.

**Save tokens: drive menus from `references/game-flow.md`.** It lists every screen from boot to the end
of a play with its key script, the wait it needs and the log line that proves it, plus the known stalls.
Prove steps with log lines; take a `shot` only when a step times out.

**Do not restart the game to see a new pack.** While a battle runs, `reload` rebuilds it in about 10 s
(Start, Start, confirm on `設定反映`) and the new battle reads the packs again. Use `battle --restart`
only for the first battle, after a crash, or when the unit or stage has to change.

The EX burst gauge starts empty. Before testing awakening or a burst attack run `reload --ex-full`
once (EX burst gauge 100 %, kept by later reloads); other rows of that page: `reload --settings`
(`references/screens-and-input.md`, "Reloading a running battle").

## 3. Background and foreground

| | background (default) | foreground |
|---|---|---|
| Game window | behind the user's windows, never focused | raised and focused |
| Frames | Windows.Graphics.Capture, works while covered | desktop capture of the window |
| Game input | remote buffer, no focus needed | remote buffer |
| User's keyboard | cannot reach the game: button input and all debug hotkeys are gated on the game window having focus | goes to the game |
| Debug hotkeys | not available | `hotkey pause / slow / freecam / hideui` |
| Boot | a focus guard pushes LM and client windows back and returns focus to the user's window | normal |

```powershell
python gametest.py mode                # show
python gametest.py mode foreground     # raise the game, remember the user's window
python gametest.py hotkey pause        # press a debug hotkey (foreground only), log line confirms it
python gametest.py hotkey slow         # slow motion, cycles normal / slow 1 / slow 2
python gametest.py mode background     # game behind everything, focus back to the user's window
```

Follow camera (plugin `[follow_camera]`, any mode, no focus, game input untouched): a view held
around one unit, reloaded live when config.ini is saved. Every number comes from the command; the
plugin has no built-in view and logs `[FollowCamera]` with what it applied or rejected.

```powershell
python gametest.py camera front --distance 1400 --height 300 --elevation 12   # NZ-999 size
python gametest.py camera left  --distance 400 --height 60 --elevation 10     # an MS
python gametest.py camera 135 --distance 600 --height 80 --elevation 20 --fov 40
python gametest.py camera off                                                 # game camera again
```

Views: `front` 0, `back` 180, `left` 90, `right` -90 or any azimuth in degrees from the unit's
facing (`--world`: from world +Z); `--slot` picks the depot slot (default 0 = 1P). The free camera
(`hotkey freecam`) wins while it is on. `config-restore` removes the section with the rest.

The switch works at any time; a running game keeps running. Go foreground for: slow motion or pause
to inspect a frame, free camera, or when the user asks to watch. Never minimize the game window in
background mode: Windows.Graphics.Capture delivers no frames for it. The game keeps its sound and
60 fps load in the background (`BackgroundFrameRateLimit`), so close it when the test is done.

## 4. Getting a build into the game

| What | Command | Notes |
|---|---|---|
| Test packs | `deploy-packs <folder> [--dry-run]` | Copies `*.fhm2d` that differ into `data\x64\mod` and `game_data_x64\` into `data\x64\`, backing up what it replaces |
| Hook plugin | `deploy-plugin <dll>` | The running game reloads it, but a new build **goes live after the current battle**: run `reload`, check the log for the new generation, `battle --restart` if it does not appear |
| Config keys | `config-set section.key=value ...` | First call snapshots `config.ini`; undo with `config-restore`. A missing key (the `[home]` keys are often absent = default) or section is added |

Useful keys, all optional: `training.InfiniteHealth=true`, `training.InfiniteBoost=true`.
`Player1UnitId` does **not** choose the 1P unit: use `--ring`. Never set `lmemu.Enabled=true`.
Packs a unit port stages are built by its own tools; a change to `2.c` or a table needs its pack
rebuilt before `deploy-packs` shows anything.

## 5. Walking into a battle

`battle` runs the menus for you:

```powershell
python gametest.py battle --restart --ring <moves> [--burst <moves>] [--stage <moves>] [--settings <moves>] --expect-unit <id>
```

After it returns, **open `tmp/ai-game-test/shots/training_setting.jpg`** and check the two grey rows:
1P unit and stage. `--expect-unit` also compares the unit id the log reports. Screens, cursors and
how to find a unit's ring path: `references/screens-and-input.md`.

Paths in use: Extreme Gundam Mk-II 900000006 = `--ring left,left,down` (RESHAPE series).
Gundam AGE-2 33002001 = `right` ×51 then `down` (AGE series: AGE-3 on top, AGE-2 second).
On 2026-11-14 `left,left,down` reached 900000007 (NZ-999 Neo Zeong (Force)): check the Mk-II path with `shot`
before relying on it.

Paths count from the default grid start. The hook DLL opens the grid on `[home] FavoriteUnit` or on the unit
decided last (`LastUnit` of `home_state.ini` beside config.ini, saved by the game while `RememberLastUnit` is on;
builds before 2026-11-21 kept it in config.ini and the DLL migrates it), so `up` sets both to 0 for the test
session; `config-restore` puts the user's config.ini and home_state.ini back.

## 6. Exercising moves

`sweep` is the smoke test: every input class in turn, one contact sheet per move, stop at the first
crash and report it. Use it after every fix batch.

```powershell
python gametest.py sweep                                    # all moves of scripts/gt_moves.py
python gametest.py sweep --only melee_bd,special_melee_left  # reproduce a report
```

Sheets land in `tmp/ai-game-test/shots/sweep/<move>.jpg`. Read them with the image-capable file
reader. For one move at your own timing:

```powershell
python gametest.py burst --keys "shoot+jump" --frames 9 --gap 160 --tile 640
python gametest.py press "up+melee,wait:400,melee"
python gametest.py trace "shoot+melee" --seconds 5     # positions and yaw of hook tasks over time
```

Key script: `a+b` together, `,` next step, `key:300` hold 300 ms, `wait:500` pause. Names: `up down
left right shoot melee jump switch start coin` (`a b c d` = the four buttons). `shoot` confirms in
menus; `start` opens the weapon panel on machine select and is not confirm.

For fast effects use a small `--gap` or slow motion in the foreground. Effects near the unit show
best with `--tile 640`.

## 7. Reading the result

Every key command ends with the new event lines of the log and `game: running` or `game: GONE`.

| Evidence | Where |
|---|---|
| Did it fire, which class, which bullet row | event lines `[ProjectileHook] <class> fill: row 0x<hash> task=<addr>` |
| Did it look right | the contact sheet |
| Does it move and live | `trace`: position and yaw (atan2 of forward x, z, degrees) per sample; a task that stops changing has ended or stands still; yaw shows where it faces (shots that miss) |
| Field values of a live object | `peek <addr> 4C0:16`; read while it lives, freed tasks hold garbage |
| Battle unit tasks | `status` prints slot, class and task address |
| Did a sound play, how loud | `audio --seconds 5 [--keys "<script>"]`: mean / max peak of the game's own Windows audio session (after every in-game volume), 0.0000 = silent; compare a before and an after run of the same screen |
| More log | `log --last 40`, `log --grep "<regex>"`, `log --skip <lines>` |

The run log is `E:\OBHK0.3_v27\EXVS2-debug-<start time>.log`; the tool finds the newest by name. It is
buffered: in a quiet menu a line can reach the file half a minute after its time stamp, so never
wait for a menu log line. During load and in battle it flushes quickly.

**A missing object has two different causes.** On 2026-10-30 a user in-game test saw no assists on the
sub shot, while the log and `trace` showed three assist tasks alive and moving at about 250 units/s.
`trace` separates "never spawned" (a spawn or script problem) from "spawned but not drawn" (a
model, material or depiction problem). Run it before choosing where to look.

## 8. Crash triage

```powershell
python gametest.py crash               # this run's failures, then the fault log, as IDA addresses
python gametest.py ida                 # broker, OB database, plugin connection
```

`ida` matches the exact OB database path, so other open IDA databases are left alone. A new GUI
opens minimized without activation. The helper waits up to 45 seconds for the OB plugin and
does not focus a window or send reconnect hotkeys; an unpacked-base confirmation is reported
for the user to resolve.

Then in ida-pro-mcp: `instance_list` for the `instance_id` (required on every call), `decompile` the
faulting address, walk the callers. `crash` converts the logged RVAs to IDA addresses (base
`0x140000000`). Known signatures are in `references/crash-triage.md`: check there first, and add the
root cause of every new crash.

After a fix: rebuild, deploy, `reload` (`battle --restart` only after a crash), `sweep --only <the
move>`, then the full `sweep`.
One variable per build (`docs/msc-research/msc-evidence-grade-and-ingame-audit-protocol.md`).

## 9. Finishing

```powershell
python gametest.py down --all      # only what this session started
python gametest.py config-restore
python gametest.py mode background
```

`up` snapshots `config.ini` and `home_state.ini` before it boots: the hook DLL writes them during a run (LastUnit to
home_state.ini on every decided machine, settings page saves to config.ini), so `config-restore` is needed after every
run, not only after `config-set`.

Report what was run: unit, stage, log file name, moves, what was seen, what was not tested. An AI run
is real in-game evidence for "it loads, fires, does not crash, this is on screen". Feel, balance
and timing remain the user's call: say "AI in-game run" or "user in-game test", whichever happened.
For MSC claims follow `.cursor/skills/msc-ingame-audit/SKILL.md` (H / P / F before the build).

## 9b. Several clients on one PC (online, team, room tests)

`references/lab.md`: up to four lab clients `lab\p1..p4` of the same install (no game copy) plus the local HomeHost
server, each driven by its own pid: `lab-setup`, `lab-up --clients 4`, `lab-press N KEYS`, `lab-shot N`,
`lab-log N`, `lab-status`, `lab-down`. Lab clients never touch the user's client or `config.ini`, and the
single-client commands (`up`, `press`, `log`, `down`, ...) never pick a lab client. `lab-walk <name>` runs a scripted
home flow (menus, training, training-format, triad, tutorial, solo, custom, lan, coop, coop-training, shuffle, team) with a log line
proving every step: use it for regressions instead of hand-made key scripts.

## 10. When something goes wrong

`references/traps.md` lists every failure met while building this flow, with its fix. Most common:

- Black screen, then red `21-01 LIVEMONITOR DISCONNECT`: only with `[home] Standalone = false`, the LM
  is not up. `up` starts it. Do not start the client exe directly, do not enable `lmemu`.
- `up` times out at the title: `[config] Enable30MinMode` must stay false (the hook DLL stops on it);
  take a `shot`, then `press start --menu`.
- Purple background after `COURSE SELECT`: the deployed hook DLL predates the 2026-11-14 course fix
  (`references/game-flow.md` section 6); a current build starts CPU courses offline.
- `TimeoutError` from `battle`: take a `shot`, then `python gametest.py press <keys> --menu` if the
  screen needs a nudge, or `battle --restart`. Do not press on.
- `no battle in this run`: the previous step failed. Do not add `--menu` to get past it.
