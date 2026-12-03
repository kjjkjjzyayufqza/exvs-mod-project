# Local multi-client lab (`gt_lab.py`)

Online battle, team match, rooms and co-op need two to four clients. The lab runs them on one PC from one install:
no copy of the game, no public server, the user's own client and `config.ini` untouched.

## Layout

```
E:\OBHK0.3_v27\
  vsac27_Release.exe, data\, bngrw.dll     shared by every client (read-only for the lab)
  lab\homehost\                            HomeHost = the EXVS2-POC Server-Over build (rooms), synced on start (below)
  lab\bin\                                 optional: hard links of the exe + DLLs and a new bngrw.dll (EXVS2_LAB_BIN)
  lab\homehost.log                         HomeHost output
  lab\p1 .. lab\p4\                        instance folders, ~3 MB each
      config.ini    the user's config.ini + the lab overrides (rewritten by every lab-setup)
      card.ini      written by the hook DLL on the first boot (a new random card per client)
      27\           the client's own save folder (copied from the install's 27\ once)
      plugins\      the deployed projectile plugin (refreshed on every lab-up)
```

Lab client N runs `vsac27_Release.exe E:\OBHK0.3_v27\lab\pN` with the game folder as working directory. Its
config overrides: `[config] Server = 127.0.0.1:28080` (card server) and `ServerMatch = 127.0.0.1:28080` (matching
server; without it every online play is greyed), `IpAddress = 127.0.0.1` (loopback interface, no
`InterfaceName`), `BindAddress = 127.0.0.N`, `Serial = 3600 + N`, no `CardFileBasePath`; `[home] OnlineMatching = true`,
`ServerLog = true`, no `LastUnit` / `FavoriteUnit`; `[gamedebuginfo] PublishSharedMemory = false`; tests run at
1080p: `[display] Resolution = 1080p`, `[graphics] Resolution = auto`, `WindowSize = 1920x1080` (shoot with
`lab-shot N --tile 1920` for a full-size frame; four 1080p clients in one battle drop to 25-45 fps from the machine
load); every `[controller*]` section `Enabled = false` except on the `--controller N` client. Keys a single test needs
on top (another server, a second host) are appended to `lab\pN\config.ini` by hand and are gone after the next
`lab-setup`. The keyboard only reaches the
focused window, so a test drives each client through its own remote input buffer.

The hook DLL keeps the clients apart (EXVS2-POC `InstanceGuard`, 2026-11-16): a second client on the same instance
folder, Serial or bind address stops at boot with `[Instance] another client already ...` (a message box). Logs are
`EXVS2-debug-<date>-<time>-<pid>.log`, so clients started in the same second no longer share one file. Every client
logs `[Instance] folder ..., serial ..., bind ...` once.

## Shortcuts in the game folder (by hand)

`vsac27_Release.exe - C2.lnk` / `- C3.lnk` / `- C4.lnk` start lab clients p2 / p3 / p4 (2026-11-16; C2 started the old
`pcb2` folder before, original kept as `lab\C2-pcb2-original.lnk`). `HomeHost (lab server).lnk` runs `lab-server run`
(newest build, then the server in a minimized console; 2026-11-25); start it first or the clients stop on 21-01. Clients started from a shortcut are lab clients for the tool
too (`lab-press`, `lab-down` find them by their command line). For a controller on one of them: `lab-setup --controller N`.

## Commands

| Command | Does |
|---|---|
| `lab-setup [--clients 4] [--reset] [--controller N]` | write the instance folders; `--reset` deletes them first (new cards, empty saves) |
| `lab-server start` / `stop` / `run` | HomeHost alone (`lab-up` starts it when needed; `run` = in this console, the shortcut's way); start and run first copy a newer Server-Over build in, then set its STUN responder to every address with no fixed host (each PCB gets the host it reached HomeHost on: the folder stays usable for remote players) |
| `lab-up [--clients 2 \| 4 \| 1,3] [--card]` | HomeHost, then the clients, each pressed from the title to the mode select (HOME) in parallel (about 45 s) |
| `lab-press N KEYS [--grep RE]` | a key script on client N, its new log events |
| `lab-shot N [--out F]` | a screenshot of client N (background capture in background mode) |
| `lab-log N [--last 30] [--grep RE]` | events of client N's run |
| `lab-status` | clients, pids, logs, cards, HomeHost |
| `lab-down [--keep-server]` | stop every lab client (never the user's client) and HomeHost |
| `lab-walk NAME [--clients 1,2]` | a scripted home flow on clients that sit on HOME (`gt_walks.py`, below) |

## Scripted walks (`lab-walk`)

`gt_walks.py` chains key scripts on the lab clients and proves every step with its log line (each client has its own
read cursor; a dead client, `[critical]` (fatal) or `[CrashReport] access` fails the walk at once). It saves
screenshots and a step report to `tmp/ai-game-test/shots/walks/` and measures fps from the `[CpuGovernor]` samples.
Every walk starts and ends with its clients on HOME (any card).

| Walk | Clients | Flow |
|---|---|---|
| `menus` | 1 | OPTION open / back, PLAYER DATA tabs / back, fps on HOME |
| `training` | 1 | HOME -> TRAINING SETTING on Side 7 (C-48), START refused without the player's machine, PLAYER card pick on the training grid, START button, battle, the end row -> TRAINING SETTING with its settings, PLAYER card pick again, D -> はい -> HOME |
| `training-random` | 1 | the CPU 3 card's grid RANDOM bar: open at a column end, D closes it (the list stays), 2500 -> a random machine -> burst -> the battle places it as CPU 3; back to HOME |
| `training-format` | 1 | CPU 2 on TEAM B and CPU 4 in = 1 vs 3, one battle; the player's ENTRY on CPU = CPUs only, one battle; the cards put back; HOME |
| `training-2p-cancel` | 1 | 2Pと遊ぶ -> ルームを作る, given up by the button, then again by D: no ENTRY_MATCHING afterwards (the native search sequence ends). Needs HomeHost |
| `triad` | 1 | CPU BATTLE, Triad, machine / burst, course, stage, pause, メニューに戻る, back to HOME |
| `tutorial` | 1 | CPU BATTLE -> tutorial, pause in SAMPLE PLAY, quit, back to HOME |
| `solo` | 1 | the four above in order |
| `custom` / `lan` | 2 | create a room, the other joins from the list, both pick from the room page, ready (both warm up), the host's START -> CPU start question -> yes (はじめる), a battle to its time limit, both back in the room, both leave (`lan`: `lab-up --no-server`) |
| `custom-fes` | 2 | `custom` with a fes rule set on ROOM SETTING (the third rule, SCORE BATTLE): the battle logs mode title kind 9 |
| `custom-burst` | 2 | `custom` with +BURST X! ON (a flag on the normal rule, not a rule of the list): the room logs `rule 0 (native 0), flags 0x1` |
| `custom-1on1` | 2 | `custom` in the 1on1 format (rule ONE, all costs, 120 s): the room logs `rule 7 (native 4), flags 0x0, 7200 frames`, the battle has the two players and no CPU (battle shot); after the battle both are back in the room as `waiting` (S-27) |
| `custom-1on1-ueb` / `custom-ascore` / `custom-aboost` / `custom-unlimited` / `custom-mugen` | 2 | the same with the room rule 8 / 3 / 4 / 5 / 6 (native 9 / 5 / 6 / 7 / 8), 120 s; `custom-rules` runs the six in order. DUAL SELECT has no walk (it picks two machines) |
| `coop` | 2 | CO-OP TRIAD room by number, both pick on the pair's page, 出撃する, course, one stage to its end |
| `coop-training` | 2 | p1 2Pと遊ぶ -> ルームを作る, p2 2Pと遊ぶ -> ルームに入る by number without a machine, picks on its card, host START, end |
| `room-drop` / `room-host-drop` | 2 | CUSTOM room, p2 joins, then the member's (host's) process is killed: the other logs `event drop` (`event host`, its plate turns HOST) after HomeHost's ~12 s timeout and leaves the room; the killed client stays gone (`lab-up` again) |
| `room-entry-fail` / `room-punch-fail` | 2 | 1on1 CUSTOM room, both ready; p2 is killed at its battle assignment (at p1's `hole punch starts`): p1 logs `battle N given up (...)` or `battle N cancelled by the host: reason ...`, `the search stopped, the room page comes back`, its room page with the reason popup, no battle afterwards; p1 leaves. The punch variant lands only when the walk sees the line in time (a punch takes ~2 s) |
| `room-battle-kill-rejoin` | 2 | 1on1 CUSTOM room (rule ONE, 120 s), the walk notes ready -> battle start in seconds; p2 is killed in the battle: p1 logs `event drop` (HomeHost BattleDropSeconds 20 s), plays to the end, is back on the room page; p2 boots again (`Walk.restart`) and joins the same room from the list; both leave |
| `shuffle` / `team` | 4 | RANDOM MATCH (SINGLE) with four humans / two RANDOM MATCH (TEAM) rooms, one battle, NEXT BATTLE -> menu |
| `search-cancel` | 4 | the stop-search race: p1..p3 wait, p4 joins the wait and p1 stops at once; 30 s without a battle on p2..p4 (no match around p1), then p1 searches again and the four play one battle |
| `punch-cancel` | 4 | the four wait; p1 stops once its hole punch starts (`[Home] multiplayer: hole punch starts`): the others' punch fails and their search goes on, 30 s without a battle, then p1 searches again and the four play one battle. A punch between four ready clients takes ~4 s, so the stop lands only when the walk sees the line in time |
| `team-split` | 4 | two TEAM rooms play one battle; on NEXT BATTLE p1 takes 次の対戦, the other three go to the menu: p1's team forms again in a new room (`the partner left`), 30 s without a battle, p1 stops |
| `warmup-toast` | 3 | CUSTOM room, p2 ready -> warm-up battle; p3 joins and leaves the room: both room toasts over p2's battle (shots `toast_join` / `toast_leave`), p2 back to the room page by START -> yes, all leave (2026-11-24: passed as a scratch walk; as `warmup-toast` the toasts passed, the leave after the page's fade-in is waited for since) |
| `net-test` | 1 | OPTION -> ゲーム設定 -> ネットワークテスト (EXVS2-POC HomeNetPage, 2026-11-30): the test runs (`[NetTest] done: ...`), もう一度テストする, the relay switch ON then OFF (writes the client's `[home] RelayAllBattles`), D -> game settings -> OPTION -> HOME |
| `join-missing` | 1 | room 111111 (nobody made it) entered on CO-OP TRIAD, RANDOM MATCH (TEAM) and the training's 2P page: each checks it first (`[Home] partner room 111111 checked: answer 2`), RM-01 window, no ENTRY_MATCHING |
| `coop-open` / `coop-join` | 2 | CO-OP パートナー急募 on both (the page shows 急募中のプレイヤー：N人) / a numbered room (the join's check answers open): both linked, both leave |
| `coop-punch-fail` / `coop-punch-fail-guest` | 2 | a numbered CO-OP room; the guest (the host) is suspended after the guest's entry: the host gets NW-01 and keeps its room number / the guest gets NW-01 and leaves to CO-OP TRIAD; the suspended client is killed |
| `coop-training-punch-fail` | 2 | co-op training room, p1 suspended after p2's entry: p2's TRAINING SETTING shows NW-01, the training goes on alone |
| `room-unknown-machine` | 1 | CUSTOM room on HomeHost; the walk itself posts a member (node 4100, p1's build tag) that is ready with machine 999999901, which no game data has: p1's room page shows RX-78-2's picture and name (`[Home] art swap: ... RX-78-2's is shown`, `room ui: machine ... RX-78-2's is shown`), no `[critical]` for 10 s; p1 is killed (user 2026-12-01: missing machine data never stops the game) |
| `shuffle-watch` | 1 | RANDOM MATCH (SINGLE) alone: the opponent search is watched, its entry (world 11) goes out, 30 s of warm-up without `[NetError]`; the client is killed |
| `team-join` | 2 | RANDOM MATCH (TEAM) by number: check open, link, team search watched, one team entry (world 12), 50 s without `[NetError]`; both killed |
| `next-battle` | 4 | one RANDOM (SINGLE) battle; p2..p4 to the menu, p1 takes 機体変更 on NEXT BATTLE: a frame right after must not be black (F14), p1 picks, its shuffle warm-up, START -> yes = waiting page with the search running, p1 stops (2026-11-24: passed up to the warm-up's START, finished by hand; START timing fixed since) |

Frame rate matters: the walks were tuned at 55-60 fps; with the display at 1024x768 (2026-11-21) the lab runs at ~24 fps
and fixed waits lose presses. That cap is the environment, not the DLL: a DLL from before the drop runs at the same
24 fps (A/B 2026-11-21), so fps comparisons need the normal display. A battle's 12600 frames take ~9 min at 24 fps. Squad card picks now wait for the screens' own lines (`[MachineSelectRing] training
opened|refreshed`, `[EXBRST_MSG]`) and retry the decides (`training_pick`); after a co-op link both pages are awaited
again and the host starts with START (its cursor rests on the PLAYER card, where D would leave the page). A ported
machine (900000001) takes ~27 s from its grid decide to the burst popup.

Test mode: hold the test key on HOME (`test:1500`) to open the TEST MENU (a tap, or a press in a battle / COURSE SELECT,
does nothing); its cursor needs held keys with long gaps (`down:200,wait:1200`), BUTTON1 = `shoot:200`, SOUND TEST
leaves with `start:200`; EXIT & SAVE restarts the standalone cycle at the title. `audio_meter.ps1 -ProcessId <pid>`
gives a client's audio peak (HOME's BGM at 100 %: mean peak about 0.45).

Room events log one line each (`[Home] room N: event join|leave|drop|kick|host|..., node M`). Walk helpers beyond
press / expect / step: `quiet` (a pattern must not appear for a while) and `kill` (end a client without a goodbye).

Warm-up (EXVS2-POC HomeWarmup, 2026-11-24): every ready CUSTOM / LAN member (the host too since 2026-11-26: START in
its warm-up asks `[Home] warmup: START asks the host whether the room's battle starts with CPUs` while the room may
start with CPUs, else `... asks for the way back to the room page`; cursor on いいえ, `left,shoot` = yes),
every RANDOM / RANK shuffle and a TEAM pair (one 2P co-op training) train while they match, on the GVS title scene's
stage (`GVSMENU用ステージ（ルート）`); lines `[Home] warmup: the training is queued|section runs|training ends (...)|
training is gone N ms after the match`. The `custom`, `shuffle` and `team` walks pass with it; room toasts show over a
room member's warm-up battle (`[Home] room N: the room's toasts show over the warm-up battle`).

Screen facts the walks rely on: the mode select's intro after a play's end takes no key for about 5 s (D is pressed
again until the page line shows); TRAINING SETTING's START key only moves the cursor to the START button; NEXT BATTLE's
D points at メニューに戻る; a team pick has a stage vote, a CUSTOM / LAN pick has none. Room battles end at their time
limit (210 s by default; `lose` only ends CPU course stages).

Key scripts per screen: `game-flow.md`. Example, random match between p1 and p2 (HOME -> ONLINE BATTLE -> RANDOM ->
unit -> burst -> stage -> MATCHING):

```powershell
$k = "wait:1500,right,wait:700,shoot,wait:2000,shoot,wait:8000,shoot,wait:3000,shoot,wait:5000,shoot"
python gametest.py lab-up --clients 2
python gametest.py lab-press 1 $k --grep "multiplayer|MATCHING"
python gametest.py lab-press 2 $k --grep "multiplayer|MATCHING"
python gametest.py lab-log 1 --grep "match found|player placed"
```

Team match needs four clients: two pair up as a team first (TEAM MATCH -> パートナー急募 or a room number), then the
two teams match each other.

## HomeHost: one folder, always the newest build

HomeHost v2 lives in the POC's own `Server-Over` (merged 2026-11-25; the old scratch tree, `server-patch/*.patch` and
`lab\homehost-v2` are gone). After a Server-Over change, build it once: `E:\research\EXVS2-POC\build-server-over.bat`
(publishes to `Server-Over\bin\Publish`, `HOMEHOST_BUILD`; `Server-Over/global.json` selects the .NET 9 SDK, the
Obfusk8 IL step runs in the build).

`lab-server start`, `lab-up` and `lab-server run` compare `lab\homehost\Server-Over.exe` with the build (SHA-256) and
copy a newer build in first; `lab\homehost\Configurations`, `ServerOver.db*`, `Logs` and `desync` stay (the repo's
`server.json` has `StunConfig.Enabled` false; `configure_stun` writes the lab's STUN section on every start). A HomeHost
that already runs an older build is refused (`lab-server stop`, start again).

The game folder's `HomeHost (lab server).lnk` (by hand, for friends on other PCs too) runs
`python gametest.py lab-server run`: sync, then HomeHost in that console window (minimized); closing the window stops
it. Black-box check: `python test_homehost_v2.py --server-dir <publish folder>` in
`xDocs/HomeVersion_research/server-patch/homehost-v2-tests` (53 tests). HomeHost listens on `0.0.0.0:28080`
(Configurations/kestrel.json). `EXVS2_LAB_HOMEHOST` points the lab at another folder (one at a time: same port).

Relay walks (the NAT type 3 path, 2026-12-01): back up `lab\homehost\Configurations\server.json` and the client's
`config.ini`, add `"RelayConfig": {"Mode": "Request", "PublicHost": "127.0.0.9", "BindAddress": "", "FirstPort": 40000,
"PortCount": 64}` (an address no client binds: p1..p4 are 127.0.0.1..4; an empty BindAddress binds PublicHost when it is
local, the start line says `Battle relay Request on 127.0.0.9`) and `[home] RelayAllBattles=true` in one client (p2), run
the walks, then restore both files. `homehost.log` shows `goes through the relay as ...: asked by nodes N` and each
leg's `seen at`. Node ids follow the clients' first registration after a HomeHost start (`lab-up --clients "2,"` then
`"1,"` makes p2 node 1, the session host).

## Limits

- AI run 2026-11-16: four windowed clients at the mode select, 60 fps each; p1 + p2 random match -> online battle at
  58 fps each (match found 23 s after the second ENTRY_MATCHING).
- 2026-11-21 (Home UI V1 release check): every walk above passed; four clients in one battle 55-60 fps at the 50 %
  render scale.
- `fatal` shows a message box on the user's desktop: avoid starting a clashing client on purpose.
- `lab-down --keep-server` while a room battle runs leaves that room in HomeHost's list for up to `BattleDropSeconds`
  (20 s since 2026-11-24, was 900 s): wait that long, or use plain `lab-down` (HomeHost restarts), before room walks.
- VRAM (RTX 4070 12 GB, 2026-11-24): a lab client holds 1.5 GB on the menus and 2.4 GB in a battle; four clients ~7 GB.
  The user games on the same PC (a 4-client walk overflowed the card while another game ran): check
  `nvidia-smi --query-gpu=memory.used --format=csv` and the user's GPU apps first, run four clients only when the GPU
  is free, `lab-down` right after.
- Four 1.8 GB clients can leave the PC with ~2.5 GB free; Claude Code reaps an idle session's background walk at that
  point (2026-11-21, `team-split`). Two clients are safe. A four-client walk passed with the session kept busy
  (foreground waits on the log) and a guard that stops the walk and the lab below 1 GB free (lowest 1.9 GB).
- Two PCs on a LAN: same HomeHost on one PC, `[config] Server` and `ServerMatch = <its LAN IP>:28080`, each client `IpAddress` /
  `BindAddress` = its own LAN address, StunConfig `Host` = the HomeHost PC's LAN address (xDocs 10 in EXVS2-POC).
