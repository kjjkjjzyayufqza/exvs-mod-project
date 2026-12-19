# Traps

Each of these cost real time on 2026-10-30. The tool handles them; they are listed so a failure can
be recognised and so a change to the tool does not bring them back.

| Symptom | Cause | What the tool does / what to do |
|---|---|---|
| Red `21-01 LIVEMONITOR DISCONNECT` | Only with `[home] Standalone = false`: the client then needs a real LM process; its discovery packets stay unanswered otherwise | `ensure_lm` starts `Run_oboost_LM_mode_v4.exe`, waits for its window plus 15 s. With `Standalone` true or absent the client runs alone and `up` starts no LM |
| `up` times out at the title | `[config] Enable30MinMode = true` stops the hook DLL (it conflicts with `[home] FreePlay` / `MenuAfterPlay`), or the title appeared later than 14 s after `registered locally` | keep `Enable30MinMode = false`; take a `shot`, `press start --menu` |
| Client hangs on "しばらくお待ち下さい" after enabling `[lmemu]` | The LM emulator is not implemented for this build | Never enable it |
| Client started as `vsac27_Release.exe` has no LM reply | The launchers set up the process | Always start through `Run_oboost_CLIENT_mode_v4.exe` |
| Killing the game leaves a launcher | `Run_oboost_*` stays as parent | `stop_client` kills both |
| Input tool says the export has no LEA | Debug builds export a `jmp` thunk and the getter starts with the Just My Code prologue | `export_global_rva` follows the thunk and searches further |
| `PrintWindow` returns black | Flip-model swap chain | Background: Windows.Graphics.Capture. Foreground: desktop capture |
| A screenshot raises the game over the user's work | Topmost trick needed for desktop capture | Only foreground mode does this |
| `SetForegroundWindow` fails | Windows refuses a background process | `take_foreground` attaches to the foreground thread; the boot guard retries next tick |
| Game takes focus at boot | Its windows activate when they open | `FocusGuard` during `up` / `battle --restart` in background mode |
| `start` does not confirm the unit | `start` is the weapon panel | Confirm is `shoot` |
| `melee` does nothing on Training Setting | No back on that page | Restart the client |
| Enemy machine select opens | Confirm pressed on the CPU machine row | `reach_start_row` confirms only when the START border is yellow on screen |
| Wrong unit in battle | Ring move dropped during the opening animation | `--expect-unit` stops; check `training_setting.jpg` |
| No config key picks the 1P unit | `[training] Player1UnitId` never wrote the 1P row and was removed 2026-11-29 | Use `--ring` |
| Waiting for a menu log line times out while the line exists | The run log is buffered; a quiet menu flushes late | Menus run on timing plus the START check; only boot and load wait on log lines |
| Log looks stale, marks never arrive | The mtime of a file open for writing lags on Windows, so the previous run's log looked newest | `newest_log` sorts by the time stamp in the name |
| New plugin has no effect | `generation N goes live after the current battle` | `reload` ends the current battle; if the log shows no new generation, `battle --restart` |
| Time lost restarting the client for a new pack | A battle re-reads packs when it is rebuilt | `deploy-packs`, then `reload` |
| Battle keys confirm menu items | A failed step was followed by `;` | Use `&&`; battle commands refuse to run outside a battle |
| A special shot opens the 1P machine grid (2026-12-18) | The user's battle was paused: the pause Training Setting sits on the 1P row and `shoot` decides it; the battle guard (`gt_logs.in_battle`) is true on the pause page too | In a client the user left, take a `shot` before battle keys; back out of the grid with `switch` |
| Nothing visible on screen although the log shows the spawn | Either not drawn, or fast and far | `trace` first: it tells "never spawned" from "spawned but not drawn" |
| `peek` shows pointers where ids belong | Task already ended, memory reused | Read while it lives |
| IDA tools list no instance | No broker on port 13337: only editors start one | `gametest.py ida` starts it and presses Ctrl+Alt+M |
| IDA opens with "Please confirm ... unpacked version" | A previous IDA was killed | Choose `Proceed with unpacked base` in the dialog: it holds the newest work |
| `shot` / `burst --out name.jpg` files show up in `scripts/` | A bare `--out` name is relative to the current folder | Give `--out` a path under `tmp/ai-game-test/shots/`, or delete the files afterwards (never leave them in the skill folder) |
| Hand edits to `config.ini` (a mod's tuning section) are gone, the file back to an older date | The old `config-restore` (removed 2026-11-25) copied a whole session snapshot back, also over edits made after it | Nothing restores config.ini any more; the user's file before the tool's first change is in `tmp/ai-game-test/backup/user-config/` |
| A deployed pack shows no change in game | A same-id `0x<ID>.vgsht2` in `mod` wins over the plain `.fhm2d`, or a `data\x64\mod-dev` folder (read before `mod`) holds an older copy | `deploy-packs` moves the same-id `.vgsht2` in `mod` into the backup and stops while a `mod-dev` folder exists (user rule 2026-11-27: development uses only `mod`; the old folder is `mod-dev-bak`); after copying a pack by hand, check for the `.vgsht2` |

## Low frame rate drops presses (2026-12-11)

Symptom: `reload` left the pause Training Setting open on 設定反映; `up` stopped on the title, then on the notice
window; on the HOME deck one of two `right` presses was read and ONLINE BATTLE opened. Cause: the display went
idle-off and the client ran at 7.8 fps (`[CpuGovernor] 7.8 fps over 5.1s`, even on the title); 100 ms holds fell
between 128 ms frames. A cold boot also showed the title 23 s after `registered locally` instead of 3 s. Fix:
`RemoteInput.play` / `settle` scale holds, waits and settles by 60 / the last logged fps (never below 1x); `up`
waits for the title line `TITLE_CORNER1`, then presses START until `[Home] notice: window opened` and the decide
until `[Home] notice: confirmed` (3 tries each). Capture gaps (`burst --gap`) are not scaled.

Later the same night (03:53) the client stopped presenting altogether: no `[CpuGovernor]` line, `shot` failed with
"no frame from the game window", the process used two cores and did not respond. A RIP sample of the main thread
(suspend + GetThreadContext, 200 samples) put 198 in `win32u!NtGdiDdDDIWaitForVerticalBlankEvent`: it waits for a
vertical blank of a monitor that is fully off. No game fault and no script loop: stop the client (`down`) and test
again once the display is on; do not wake it yourself.

Fix found at 04:15: the engine's frame loop waits for the monitor's vblank (its vblank thread calls
IDXGIOutput::WaitForVBlank; the hook DLL replaces that thread). `[debug] TimerVBlank = true` (Debug DLL from
2026-12-11) counts vblanks from a 60 Hz timer instead; the present was still throttled (7.8 fps) until
`[graphics] VSync = off`. With both, boot took 63 s instead of 280 s and the governor logged 60.0 fps with the
monitor off. Keep both on for unattended runs; they only change pacing, not game logic.

