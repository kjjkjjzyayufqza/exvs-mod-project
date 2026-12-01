# AI-driven game test

How an agent runs Over Boost by itself to check its own work. The operating manual is
`.cursor/skills/ai-game-test/SKILL.md`; this note explains why it is built this way.

## Why

Static gates protect bytes and structure, not behaviour. In one afternoon the first agent-driven runs
of a ported unit found two crashes no gate could see, within minutes of pressing the buttons. Before,
every such defect waited for a person to install a build, play and describe what happened, and each
agent that wanted to look at the game had to rediscover the launch order, the input path and the
screen capture on its own.

## What it does

`scripts/gametest.py` is one command per test step:

```
status  mode  up  down  battle  press  burst  shot  sweep  trace  peek  log  crash  ida
deploy-packs  deploy-plugin  config-set  hotkey
```

| Module | Job |
|---|---|
| `gt_paths.py` | Install paths, artifact folders |
| `gt_remote.py` | Process memory, the hook DLL's remote input buffer, key scripts |
| `gt_window.py` | Windows, background and foreground capture, contact sheets |
| `gt_mode.py` | Background / foreground state, focus handling, hotkeys |
| `gt_session.py` | LM and client lifecycle, the walk into a battle |
| `gt_logs.py` | Run log, fault log, crash reports |
| `gt_moves.py` | The standard move list of `sweep` |
| `gt_deploy.py` | `config.ini`, packs, plugin, with backups |
| `gt_ida.py` | IDA broker, database, plugin connection |

## Background first

The person at the machine is usually doing something else, so testing must not take the desktop.

- **Input** goes into a memory buffer the debug hook DLL exports and reads once per frame. It needs no
  focus and cannot collide with real key presses.
- **The user's keyboard** cannot reach the game while it lacks focus: the hook applies the remote
  buffer first, then returns before reading keys unless the game window is focused, and every debug
  hotkey carries the same check. So the only requirement is that the game never holds focus.
- **Focus** is kept by a guard during boot: game windows take focus when they open, the guard pushes
  them to the bottom of the window stack and gives focus back to the window the user was in.
- **Frames** come from Windows.Graphics.Capture, which reads a window's own surface: it works while the
  window is covered, draws no border and raises nothing. `PrintWindow` is black on this swap chain.

Foreground mode exists for what needs a real key press: pause, slow motion, free camera. Switching
either way works on a running game, and going back to background returns focus to the user's window.

Costs that remain in background mode: the game plays its sound and uses GPU and CPU at 60 fps. Close
it when the test is over.

## Closed loop over timing

The menus are not synchronised on the log, because the log is buffered: in a quiet menu a line can
reach the file half a minute after its time stamp. Timed waits work for most screens. The one step
where a mistake is costly, confirm on Training Setting, looks at the screen instead: the tool presses
`down` until the frame shows `START` selected, so it cannot open the enemy machine select. Before
pressing it saves the page as `training_setting.jpg`, which shows the 1P unit and the stage.

## Evidence

An AI run is real in-game evidence for loading, firing, crashing and what appears on screen. It does
not replace a person's judgement of feel, balance or timing. A report names the unit, stage, log file
and moves. When something is missing on screen, `trace` reads task positions from memory, which tells
"never spawned" from "spawned but not drawn".

## Limits

- Training mode on the local install only, Over Boost only.
- Menu timings fit this machine; a slower one may need larger constants in `gt_session.py`.
- No config key selects the 1P unit (`Player1UnitId` was removed 2026-11-29), so each unit needs a ring path.
- No pause or slow motion in background mode.
- Needs the debug hook DLL; a build without the remote input export cannot be driven.

## Extending

- A new input pattern: add a line to `STANDARD_MOVES` in `gt_moves.py`.
- A new crash: add its signature and root cause to `references/crash-triage.md`.
- A new failure of the flow: fix it in the tool and add a row to `references/traps.md`.
