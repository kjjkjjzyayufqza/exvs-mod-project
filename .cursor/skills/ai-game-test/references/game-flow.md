# Game flow: every screen from boot to the end of a play

Observed with `gametest.py` on 2026-11-13 / 14 (`OBHK0.3_v27`, Debug hook build with the home runtime:
`[home] Standalone`, `FreePlay`, `MenuAfterPlay`, `SoloCpuPartner` all true, `[config] Enable30MinMode = false`;
since 2026-11-14 `ForceTrainingMenu = false` and `SkipMultiplayerSelect = false`, see "Legacy routing switches" below).
Use it to drive the game **without screenshots**:
every step below names the key script, the wait it needs and the log line that proves it worked.
Take one `shot` only when a step times out.

## Cheapest commands

| Goal | Command | Proof (no shot needed) | Time |
|---|---|---|---|
| Fresh client at machine select (zeroes `[home] FavoriteUnit` / `LastUnit` so `--ring` paths count from the default start) | `gametest.py up` | `machine select after N s` | about 50 s |
| Fresh client entering with the card (`card.ini`; its data comes from the configured server) | `gametest.py up --card` | `[Home] card entry: the card is registered in the standalone group`, then `machine select after N s` | about 65 s |
| Into a training battle | `gametest.py battle [--ring ...]` | `in battle as unit <id>` | about 40 s |
| Rebuild the battle (new packs) | `gametest.py reload` | `battle reloaded as unit <id>` | about 10 s |
| End training, back to the mode select | `gametest.py end-training` (the end row back to Training Setting, its D to the machine select, that one's D to HOME, each はい) | `training ended: [Home] deck: HOME, card N` | about 20 s |
| Both at once | `gametest.py up && gametest.py battle && gametest.py end-training` | the three lines above | about 2 min |

Chain with `&&` (SKILL.md rule 1). Everything after `end-training` is a menu: pass `--menu` to `press`.

## 1. Boot (client alone, no LM)

```
launcher -> black -> loading -> log "[Home] standalone cycle 1: hosting local group session 1 alone"
         -> log "[Home] standalone cycle 1: registered locally, facilitator kind 0"   (about 20 s)
         -> title (attract loop), log "[GAME-LOG]TITLE_CORNER1" about 3 s later (23 s on a cold boot)
```

`up` waits for the title line `TITLE_CORNER1` (not a fixed time after `registered locally`: a cold boot on
2026-12-11 showed the title 23 s after it and the START was lost), waits 11 s, presses `start` until
`[Home] notice: window opened` and `wait:2500,shoot` until `[Home] notice: confirmed` (3 tries of 5 s each: a
press read in a stalled frame is lost, 2026-12-11) and waits for the line that says
where the confirmed start went: `[Home] notice: the game data page opens` (then `wait:4500,start`, or with `--card`
`wait:4500,card,wait:9000,shoot`) or `[Home] notice: the entry goes on without the game data page` (no more presses:
the native entry left the page out and the mode select follows by itself; once in 28 boots on 2026-11-15, when a
START sent blind landed on the mode select and opened the OPTION grid; `--card` stops with an error then). With
`[home] Notice = false` it plays `wait:14000,start,wait:5000,start` blind. Then it waits for
`[MachineSelectRing] versus opened`. To force the page-less path in a test, keep the byte at
`*(exe base + 0x2117DF0) + 1176` at 0 (the game rewrites it every frame) from START until about 3 s after the confirm. No LM process is started while `[home] Standalone` is true or absent;
`[home] Standalone = false` brings back the arcade boot that needs `Run_oboost_LM_mode_v4.exe`.

| Screen | Looks like | Keys | Next |
|---|---|---|---|
| Title | EXVS2 OVER BOOST logo, `CARD TOUCH or START PRESS`, `FREE PLAY` bottom left | `start` | notice window (or game data page with `[home] Notice = false`) |
| Notice window | INFORMATION window over the title with the `[home] NoticeText` line and a yellow `OK` | `shoot` (START does nothing here), about 1 s after it opens; log `[Home] notice: window opened` / `confirmed` | game data page (rarely the mode select, see above) |
| Game data page | `ゲームデータ確認`, "Bandai Namco Passportのカードをタッチしてください", button `先に進む` | `start` (guest) or `card` (the card in `card.ini`) | first play; with `card`: `サーバーにアクセスです` then the player data page |
| Player data page (card) | `プレイヤー情報` (name, rank, class, battle record, weekly missions), `このゲームデータを使用しますか？` `はい` / `いいえ`, 15 s timer | `shoot` (cursor on はい) about 8 s after `card`; the timer's end returns to the title | first play with the card's data (course progress, scores) |

`up --card` enters with the card instead of as a guest: `card` on the game data page, `shoot` on the player data
page 9 s later (from the title by hand: `press "start,wait:2500,shoot,wait:5000,card,wait:9000,shoot" --menu`). Hook builds before 2026-11-14 crash on a card
touch in standalone mode (access violation at `0x140729123`) or answer `このカードは使用中です。`.

## 2. First play of a boot

The game data page leads to the mode select (2 x 2 panels: online solo top left, options top right, Triad bottom
left, training bottom right; the cursor opens on online solo). `up` waits for `[Home] options panel: added to the
mode select` (logged at every mode select build) and plays `wait:3000,down,wait:600,right,wait:600,shoot` (training):

- `[home] SkipTeamSelect` on (absent = on): machine select at once, `TEAM SELECT` is never shown (what `up`
  expects).
- Off: `TEAM SELECT` first: `店内チーム` (left, selected) / `ソロプレイ` (right). Keys
  `right,wait:600,shoot`, then machine select.

### Legacy routing switches (fatal since 2026-11-17)

- `[config] ForceTrainingMenu` and `[config] SkipMultiplayerSelect` patched the arcade mode select, which the home
  main menu replaces: either one true stops the boot with a fatal (`game/home/Home.cpp`). Keep both false.
- `[training] AutoStartBattle = true` (EXVS2-POC `game/home/HomeAutoTraining`): once per boot the client walks
  itself from the title into a training battle (title, notice for 2 s, guest, HOME TRAINING, TRAINING SETTING takes
  the `[training] Auto*` keys - player machine / burst, stage, CPU 3 machine / burst / level, auto guard, EX gauge,
  damage display, command guide - and without `AutoUnitId` the machine the grid opens on and its first burst, then
  START; about 55 s, logs `[Home] auto training: ...`). `gametest.py auto-battle` writes these keys and turns
  AutoStartBattle off again once the client has read it; `up` and `battle` drive the same screens with keys, so the
  key must be false for them.

Training Setting (on Side 7; its STAGE box opens the stage grid) -> PLAYER card -> its MACHINE row -> the training
menu's machine grid -> burst -> back on the card -> D -> START START -> battle is the `battle` walk
(`screens-and-input.md`). Since 2026-11-24 (EXVS2-POC C-48, the C-42 machine select first is undone) HOME training
opens Training Setting first with no machine on the PLAYER card (START is refused until it has one: `[Home] training
setting: START refused, the player has not picked a machine`); D on the page asks ゲームモード選択に戻りますか？ and はい
goes to HOME. The pause's end row still goes back to Training Setting with its settings (`[Home] training return:
...`).

## 3. In battle: pause Training Setting

`start` opens it on the 1P unit row; a second `start` jumps to `設定反映`. Buttons stack vertically
under the rows:

| Button | Keys from `設定反映` | Result |
|---|---|---|
| `設定反映` | `shoot` | rebuilds the battle (`reload`) |
| `反映せずにゲームに戻る` | `down,shoot` | back to the battle |
| `トレーニング設定に戻る` (native `トレーニングを終了する`) | `down,down,shoot` | window "…トレーニング設定に戻ります。…" on `いいえ`; it takes input after about 1 s: `wait:1300,left,wait:600,shoot` picks `はい`: Training Setting again with the battle's settings |

A `left` sent sooner than 1 s after the window opens is dropped and `shoot` then answers `いいえ`.
`end-training` plays the whole sequence, then the two D's back to HOME. The YES / NO labels follow the language
(是 / 否 in Chinese).

### Game settings page (hook DLL `[home] SettingsPage`)

The target row of the pause menu steps CPU 1 (only when a CPU drives the player) / CPU 2 / CPU 3 / CPU 4 and shows the
team (`CPU 3  TEAM B`).

From the pause Training Setting (cursor on 1P): `down` x9 + `shoot` = 詳細設定 page; `down` x3 + `shoot` =
ゲーム設定 page. Rows from the top: 告知表示, 再挑戦, タイトル復帰, CPU僚機, 前回の機体 (ON-OFF), 全体音量,
BGM音量, 効果音量, ボイス音量 (0..100 %, `left` / `right` step 10 and stop at the ends), then with `[graphics] Enabled`
垂直同期 (標準 / OFF / ON / 1/2) and 描画解像度 (50..200 %); an empty row, 保存, 戻る. The cursor skips the empty row:
`down` x11 from the top reaches 保存 (x9 without the two graphics rows), `up` from 保存 lands on the last setting.
Saving writes only the changed keys into config.ini (back it up first and restore it after the test). The volumes
and 垂直同期 apply at once (log `[Home] volume: channel N at M %`, `[GraphicsLive] VSync ...`; the GraphicsLive line compares with
the startup label, so a change back to the startup value has no line). A changed ON-OFF row or 描画解像度 opens
「再起動後に反映されます。今すぐ再起動しますか？」 (cursor いいえ, 15 s):
answer inside one `press` script (`shoot,wait:1800,left,wait:500,shoot`), a later tool call misses the countdown.
はい restarts the client by itself (log `[Home] restart: started process N`); run `mode background` right after,
the new window is not started by this tool.

## 4. After a play: GAMEMODE SELECT

With `[home] MenuAfterPlay` the log prints `[Home] play N ended: back to the mode select` and the
mode select opens (not the title).

### Home deck (since 2026-11-15; the panel and grid tables further down are the removed legacy layout)

The mode select opens straight on the deck (log `[Home] deck: HOME, card N`; `up --mode-select` stops here, plain `up`
walks on into TRAINING). A new mode select starts on the page and card the player left (after `up` HOME card 0).
Cards run left to right; `switch` (D) goes back one page; every page change logs `[Home] deck: <PAGE>, card N`.

Home UI V1 (2026-11-21): the scripted walks of `gametest.py lab-walk` (`references/lab.md`, `scripts/gt_walks.py`) hold
the verified key scripts of every page; the table is the map.

| Page | Cards | Notes |
|---|---|---|
| HOME | CPU BATTLE, ONLINE BATTLE, TRAINING, PLAYER DATA, OPTION | TRAINING opens the machine select, then TRAINING SETTING after the EX burst (`[Home] single: training: the machine select first, then TRAINING SETTING`); PLAYER DATA and OPTION log nothing on close |
| CPU BATTLE | トライアド, CO-OP TRIAD, チュートリアル | Triad: machine, burst, COURSE SELECT, course; pause rows 再開 / やり直す / 機体変更 / ゲーム設定 / メニューに戻る |
| CO-OP TRIAD | パートナー急募, ルームを作る, ルームに入る | the pair's waiting page: 機体を選ぶ, 出撃する (host), ルームを出る |
| ONLINE BATTLE | 3 x 2: RANDOM, RANK (off), CUSTOM / RANDOM (TEAM), RANK (TEAM) (off), LAN | RANDOM: machine, burst, stage, then the waiting page |
| RANDOM MATCH team | ルームを作る, ルームに入る | the waiting page first; its pick = machine, burst, stage |
| CUSTOM / LAN MATCH | ルームを作る, ルームを探す, ルームに入る | ROOM SETTING: START moves to the button, START creates; room page buttons from the top: 機体を選ぶ / 出撃する, はじめる (host), ..., ルームメニュー, ルームを出る (D jumps there) |

Art pages on the training menu HUD (the menu's rows are hidden but take the input):

- NEXT BATTLE after a lost course stage (`lose` in battle) or an online battle: three cards; `left` / `right` move;
  `switch` / `start` only point at メニューに戻る (decide takes it); course: `shoot` on 再挑戦する logs `course retry: the
  stage starts again`; online: 続けて対戦する logs `multiplayer: the next opponent`.
- Room number pages (ルームに入る): `up` counts the box up, `right` moves to the next box, `shoot` enters. TRAINING
  SETTING's 2P number page: `up` counts, `shoot` moves on, a last `shoot` enters.
- Waiting pages: D puts the cursor on the last button (ルームを出る / 検索をやめる); leaving a room asks first (cursor
  on いいえ: `left,shoot`).
- PLAYER DATA: tabs only (モード別 / 機体別 / 最近の対戦; クラスマッチ disabled); no reset (removed in V1).

The bottom-left cabinet strip (FREE PLAY, card / network icons) is hidden by the pack `0xE1FA3F8C` in `data\x64\mod`.

### Legacy layout (before 2026-11-15, removed)

Layout, cursor on the top-left panel:

| Panel | Position | Keys from the default cursor | Offline result (standalone) |
|---|---|---|---|
| `ソロ出撃(店内)` (in-store shuffle) | top left | `shoot`, then course: `shoot` normal / `right,shoot` 2戦 | machine select -> burst -> stage grid (`RANDOM` preselected) -> `COURSE SELECT` -> battle vs CPU (verified 2026-11-14: `wait:3000,shoot,wait:1500,shoot,wait:6000,shoot,wait:3000,shoot,wait:4500,shoot,wait:12000`, then `shoot` on the course) |
| `トライアドバトル` (CPU course) | bottom left | `down,shoot` | (`TEAM SELECT` when not skipped: `right,shoot` = `ソロプレイ`) -> machine select -> burst -> `COURSE SELECT` -> battle with a CPU partner (verified 2026-11-14) |
| `トレーニング` | bottom right | not driven from here yet (use `battle` after a fresh `up`) | training, same as section 2 |
| `オプション` (hook DLL `[home] OptionsPanel`, gear icon) | top right | `right,wait:800,shoot` | the OPTION grid below (same as `start`); log `[Home] options panel: added to the mode select (slot 2)` when the menu is built |

With `config-set home.OnlineMatching=true` the top-left panel is `マルチプレイ`: `shoot` (panel), `shoot`
(ノーマルコース) opens MATCHING TYPE SELECT as a 3 x 2 grid (log `[Home] multiplayer: the matching type step is the
multiplayer menu` at boot), cursor on ランダムマッチ:

| Row | Left | Middle | Right |
|---|---|---|---|
| top | ランダムマッチ | ランキングマッチ (grey for a guest) | ランキング |
| bottom | ルームを作る | ルームに入る | ルームを探す |

Arrows move without wrap, `shoot` decides. Home pages (training menu HUD with a title, the grid hidden under them):
`start` is their back key everywhere (every attack button decides in arcade menus). ランキング (`right,right,shoot`) opens
the RANKING page: header line, ten rows, 次のページ / 前のページ / 戻る (log `[Home] ranking: N rows`). ルームを作る
(`down,shoot`) opens ROOM MATCH with the number field, 対戦相手を待つ (continues: machine select, burst, stage, COURSE
SELECT, then the MATCHING page; log `[Home] multiplayer: matching type 2, room create N`) / 番号を変える / 戻る.
ルームに入る (`down,right,shoot`) opens the number entry: only 入室する is selectable, `left` / `right` pick the digit,
`up` / `down` change it. ルームを探す (`down,right,right,shoot`) opens the room list (log `[Home] rooms: N open rooms`): rooms first,
then 更新する / おまかせで入る / 戻る; a room row joins that room by number. To list a room without a second client, hold
one on the local server with a synthetic PCB: ENTRY_MATCHING (world 11, attribute 1 = number, create_room_flag 1) to
`/match`, then CHECK_MATCHING every 3 s (the server drops an open-room entry after 12 s without polling).
Two-client tests (second client `vsac27_Release.exe E:\OBHK0.3_v27\pcb2`, own config with `BindAddress = 127.0.0.2`):
drive the main client by its pid too (gametest picks the first game process it finds). An online battle cannot be
shortened in memory (lockstep: a one-sided change desyncs); kill the second client once the battle runs: the main
client's battle ends at once and its NEXT BATTLE page opens (log `the battle is over, next battle page`). To put one
unit into an online battle, set the second client's `[home] FavoriteUnit` to its character_list `characterUniqueId`
(`up` zeroes the main client's): the machine grid opens on it and the random-match key script's `shoot` decides it.
Boot both clients in parallel (start the second once the main client's new log exists; `up` kills every client
first) and advance each on its exact log line, never on a fixed sleep. The MATCHING page (room field, 参加人数 from `GET /home/rooms` every 3 s (`-` on a server without it), 経過時間, 検索をやめる; `start` or
the button stops the search, log `CANCEL_MATCHING withdraws the server entry`) replaces the CPU course. Deciding any
matching row puts the cabinet into the configured server's matching: against the public server only with a second
client of your own. For tests run the
repo's Server-Over locally (copy the published folder to the scratchpad, bind `127.0.0.1:28080` in its
`Configurations/kestrel.json`, `config-set config.Server=127.0.0.1:28080`); it answers the ranking with placeholder rows.
For real matching traffic enable its `StunConfig` (server.json) with `Host` = the address of the network adapter the game
binds its UDP sockets to (not loopback: `netstat -anop UDP` shows the game's ports 46003 / 47000 on it); the log then shows
`[Home] server: matching request ENTRY_MATCHING` / `CHECK_MATCHING` and `[Home] multiplayer: ENTRY_MATCHING world W, room N`.
On the grid, `start,wait:150,start` (the native double press) returns to the mode select.

Battle pages: in a CPU course / Triad battle `start` opens the PAUSE page (再開 / やり直す / 機体変更 / ゲーム設定 /
メニューに戻る; `start` resumes). A lost stage that ends the play opens NEXT BATTLE (再挑戦する / 機体変更 /
メニューに戻る; log `[Home] course retry: ...`); do not wait for a loss: `lose` (a hook DLL test command in the remote input buffer) ends the running stage as a
counted loss within a second (log `[Home] course: AI test command ends the stage as a loss`); press it once the fight
runs (after the versus screen). NEXT BATTLE shows on black (the stage's fade is lifted while the page is up).

Back key everywhere (since 2026-11-15): `switch` (the D button, keyboard L) goes back one screen: home pages close,
the MULTIPLAYER / SINGLE PLAY / OPTION grids return to the panel list, the machine grid takes the native return to the
mode select (log `[Home] back key: machine select -> mode select`), the burst popup goes back to the grid (`burst popup
-> machine grid`), the stage select back to the burst popup (`stage select -> burst popup`, about 1 s), and that
popup's back opens a new machine select through the mode select (`burst popup without its grid -> a new machine
select`), the panel list asks 「タイトルに戻りますか？」. On COURSE SELECT `switch` plays its HUD out, fades to black and
ends the play before its first battle (`[Home] back key: course select -> a new machine select`, then `the course ends
before its first stage`, `records: ... left before its first battle; not counted`); the mode select decides the same
mode again and its machine select opens about 6 s after the key (verified for Triad and arcade 2026-11-15; no effect in
a co-op Triad). A new mode select starts on the panel the player picked last this session
(after `up` the cursor is on the top-left panel; after a machine select or grid back it is on the panel that led there).

SINGLE PLAY grid (mode select `down,wait:500,shoot`; log `[Home] mode select: SINGLE PLAY grid`, grid up about 2.5 s later):
3 x 2 like the multiplayer grid, cursor on トライアドバトル:

| Row | Left | Middle | Right |
|---|---|---|---|
| top | トライアドバトル | 協力トライアド (grey + notice outside the online battle mode) | チュートリアル |
| bottom | アーケード (normal course) | 2戦コース | プレイヤーデータ |

A play cell flashes and the grid plays out (log `[Home] mode select: Triad` / `tutorial` / `arcade, normal course`);
協力トライアド and プレイヤーデータ open pages in the grid's place. 協力トライアド (`right,shoot`) opens パートナーを募集する / ルームを作る (number shown, はじめる) /
ルームに入る (digits: `up` x d then `right` per digit, then `shoot` on 入室する) / 戻る; the play keeps the native online partner
search (log `[Home] co-op: the course searches a partner online`, `ENTRY_MATCHING world 21, room N`). Two clients pair on
the machine select (bottom right 急募パートナーを発見, PARTNER INFORMATION top left); on COURSE SELECT one client picks the
course and the other shows しばらくお待ちください. No pause page and no NEXT BATTLE page in co-op plays. Boot both clients
with a vanilla favourite (`[home] FavoriteUnit` 1 = Gundam, 19 = Zeta; `up` zeroes the main client's, so start it by hand).
チュートリアル = `right,wait:300,right,wait:300,shoot` on the grid (log `[Home] single: the tutorial starts`). In the
tutorial `start` pauses any lesson step, SAMPLE PLAY included (the hook reads START from the JVS switch report there
and runs the input device live under the page): 再開 / ゲーム設定 / チュートリアルをやめる; quit = `start,wait:1500,down,wait:300,down,wait:300,shoot`
(log `[Home] pause: the tutorial ends`, mode select within 2 s).

PLAYER DATA (grid `right,right,down,shoot`): the local records of `home_records.ini` beside the client's config.ini;
記録をリセット asks first, cursor on いいえ; `switch` returns to the grid. The hook DLL writes `home_records.ini` during
tests: delete it afterwards when it did not exist before.

OPTION grid: `start` on the mode select (or the オプション panel, `right,wait:500,shoot` from the top-left cursor; log
`[Home] mode select: OPTION grid`, up about 2.5 s later), cursor on ゲーム設定:

| Row | Left | Middle | Right |
|---|---|---|---|
| top | ゲーム設定 | サウンド設定 | 画面設定 |
| bottom | お気に入り機体 | 初期設定に戻す | タイトルに戻る |

The settings cells open their settings page directly (titles GAME SETTINGS / SOUND SETTINGS / DISPLAY; 保存 / 戻る
there; 戻る, `start` or `switch` closes the page back to the grid). お気に入り機体 opens a one-row page (left / right
steps through なし, 前回の機体 and every recorded machine by name, saved at once). 初期設定に戻す and タイトルに戻る ask
first over the grid (cursor on いいえ; the window takes about 1.5 s to close after the answer, wait before the next
key). タイトルに戻る from the top-left cursor = `start,wait:3500,down,wait:300,right,wait:300,right,wait:300,shoot,wait:1500,left,wait:700,shoot`
(title within 2 s; from the title `start,wait:2500,shoot,wait:5000,start,wait:7000` reaches the mode select as a guest).
On a settings page reached from a home page row `start` or `switch` goes back to it (cursor on the row that opened
it); from the training menu use the page's 戻る row.

Machine select return to the mode select: `start,wait:60,start` opens 「ゲームモード選択に戻りますか？」 with an 8 s countdown, so answer in the same press script: `start,wait:60,start,wait:1200,left,wait:500,shoot`. From the EX burst select press `start` once first (back to the machine select). `battle` presses decide on the mode select's current panel: move the cursor to トレーニング first (`right,down`).

Boot note: `up` picks training on the mode select. To test a mode select feature, boot with `up`, then `battle` and
`end-training` (back on the mode select, which no longer routes itself anywhere), or press from the mode select
right after the boot instead of using `up`.

Performance check: the log's `[CpuGovernor] N fps over 5.0s` lines every 5 s; a CPU course battle on this machine runs
46-59 fps (2026-11-14). A sudden run of `WSASocketW(23, SOCK_DGRAM ...)` lines (about five a second) is the game's STUN
retry loop and costs 10-20 fps: it starts when the server issues matching node ids without a STUN server.

With `[home] HideMenuTimer` the mode select shows no timer. `start` on the mode list opens the options window
(`[home] QuitToTitle`): a list of the 12 game settings (`down` / `up` move, `left` / `right` change, five rows
visible; with `[graphics] Enabled`, 10 without) and then 保存して閉じる, 保存しないで閉じる, タイトルに戻る, 初期設定に戻す (stages
the defaults and reopens the list on its first row; `down` x15 from the top); `shoot` runs the row under the cursor (a
setting row saves and closes). Row 10 (`down` x9) is 愛用機: なし / 登録中 (the saved [home] FavoriteUnit) / 前回の機体 (the
machine decided last, after a play); saving it opens the machine grid on it from then on (log `[Home] favourite
machine: unique id N`). From the top, `down` x14 reaches タイトルに戻る; `shoot` there asks 「タイトル画面に戻りますか？」
(はい / いいえ, cursor on いいえ, 15 s countdown): `left,wait:500,shoot` = はい → title (log `[Home] quit to title`),
`shoot` = いいえ → menu. A saved restart setting asks to restart (cursor いいえ). Saving writes config.ini, which
stays that way (tests do not restore config.ini; the user's file is backed up once in `tmp/ai-game-test/backup/user-config/`).

Triad from the mode select (verified): `wait:3000,down,wait:800,shoot` -> machine select; `wait:6000,shoot`
(unit) -> `wait:3000,shoot` (burst) -> `COURSE SELECT` shows about 10 s later (take a `shot` if unsure)
-> `shoot` -> battle about 20 s later. Log proof of the solo entry: `[Home] solo entry: CPU partner, no
partner search` (once after the mode select, once per stage).

## 5. Course select

`COURSE SELECT`: `コース1/2/3` tabs, `WANTED` panel, course cards `A-01`, `A-02`, ... and difficulty
bands `EASY / NORMAL / HARD / LIMITED / 2 ON 2 / EXVS.FES`. `shoot` picks the highlighted card.
Its timer shows `29.98` frozen (hook DLL menu countdown freeze). A `shoot` sent before the page is up is
lost: the page stays until the next `shoot`.

A stage ends on time-up (about 170 s idle); the CPU partner often wins EASY stages alone (course 1 can clear
idle, then `COURSE SELECT` opens on コース2). A loss that would end the play opens "Retry this stage?"
(はい / いいえ, cursor on はい, 15 s, answers itself): はい replays the stage (`[Home] course retry: the stage
starts again`), いいえ (`right,wait:500,shoot`) ends the play (`[Home] play N ended`). For a sure loss pick
a HARD course (`down,wait:600,down,wait:600,shoot` on the course select).

## 5b. Test mode (read-only checks)

`press "test:2000,wait:8000" --menu` (a short `test` press does nothing) opens TEST MENU (`SELECT: UP/DOWN`,
`ENTER: BUTTON1` = `shoot`). Items from the top: COIN OPTIONS, GAME OPTIONS, DISPLAY TEST, SOUND TEST, I/O TEST,
CARD R/W TEST, NETWORK STATUS, BOOKKEEPING, OTHERS, EXIT & SAVE. NETWORK STATUS
(`down` x6, `shoot`, about 30 s of checks) lists GAME / MATCHING / UPDATE SERVER and LIVEMONITOR as OK / NG
(LIVEMONITOR is NG on a standalone PCB). Change nothing there; stop the client with `down` afterwards. The page also
shows the PCB's network identity (IP, PCB ID, shop name): do not copy those into notes.

EXIT & SAVE (`down` x9, `shoot`) leaves test mode the native way: the PCB tears its session down and registers again
(`[Home] standalone cycle 2: registered locally` about 1 s later), then the title shows FREE PLAY. It rewrites
`27/testmode_pcb.json` (a binary file): copy it before the test and put the copy back after `down`.

## 6. Known stalls and dead ends

| Where | What you see | Cause | Do |
|---|---|---|---|
| After `COURSE SELECT` confirm, on a build older than 2026-11-14 | purple background forever | the course select HUD's 10-frame exit step was frozen with the menu countdowns, and the solo entry waited for a server partner search | deploy a current hook DLL build |
| Versus screen before a course battle, card play, build older than 2026-11-14 | `5.00 TIMER EXバースト変更` stays at 5.00, no battle | the EX burst change prompt was frozen with the menu countdowns | `start,wait:1500,shoot` closes it; deploy a current build (the prompt closes after 5 s) |
| Machine select with a `PARTNER INFORMATION 僚機検索中…` panel and an `INFORMATION` window behind the unit art | confirm keys do nothing, timer runs | the play is waiting for an in-store partner (local group partner coordination on, no partner search): not reached by the home flow | stop the client; report the build |
| Any screen | `X-Nue-Protobuf-Revision: 6` every 10 s in the log | the game polls its online server; harmless offline | ignore |
| Machine select, `start` twice with a pause | weapon panel opens and closes; no return window | the two presses were too far apart | `start,wait:150,start` opens 「ゲームモード選択に戻りますか？」 (cursor いいえ, 8 s): `left,wait:700,shoot` = はい (verified 2026-11-14) |
| Training Setting reached through the menus, build older than 2026-11-15 | `melee` / `switch` do nothing | no way back from that page | restart the client; a current build goes back to a new machine select on `switch` (the squad cards page, screens-and-input.md) |
| Title or game data page | nothing happens on `shoot` | these pages only take `start` | `start` |

## 7. Log lines that replace screenshots

| Line | Means |
|---|---|
| `[Home] standalone PCB: hosts its own local group...` | hook DLL loaded with `[home] Standalone` |
| `[Home] free play: START needs no coin` | title shows FREE PLAY |
| `[Home] notice: confirmed, the start continues` | notice window closed, the entry starts |
| `[Home] notice: the game data page opens` | game data page next (START = guest, `card` = the card) |
| `[Home] notice: the entry goes on without the game data page` | no game data page this time: the mode select comes by itself |
| `[Home] standalone cycle 1: registered locally, facilitator kind 0` | boot done, title next |
| `[MachineSelectRing] versus opened` | machine select is up |
| `[TrainingBattleRules] player placed` | battle loaded (unit takes input about 9 s later) |
| `[Home] play N ended: back to the mode select` | a play ended, mode select next |
| `[Home] solo entry: CPU partner, no partner search` | solo play entered (after the mode select, before each course stage) |
| `[CrashReport] access violation` | crash: run `crash` |
| `[Home] server: game request MTHD_...` / `game answer HTTP N` | with `config-set home.ServerLog=true`: every request to the configured server and its HTTP status (card load = MTHD_PRE_LOAD_CARD / MTHD_LOAD_CARD, card save at the end of a play = four MTHD_SAVE_* requests) |

Menu lines can reach the log file up to 30 s late (`traps.md`); battle and load lines arrive quickly.
