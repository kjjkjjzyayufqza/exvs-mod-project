# Local multi-client lab (`gt_lab.py`)

Online battle, team match, rooms and co-op need two to four clients. The lab runs them on one PC from one install:
no copy of the game, no public server, the user's own client and `config.ini` untouched.

## Layout

```
E:\OBHK0.3_v27\
  vsac27_Release.exe, data\, bngrw.dll     shared by every client (read-only for the lab)
  lab\homehost\                            HomeHost = Server-Over + the home patch, published once (below)
  lab\homehost.log                         HomeHost output
  lab\p1 .. lab\p4\                        instance folders, ~3 MB each
      config.ini    the user's config.ini + the lab overrides (rewritten by every lab-setup)
      card.ini      written by the hook DLL on the first boot (a new random card per client)
      27\           the client's own save folder (copied from the install's 27\ once)
      plugins\      the deployed projectile plugin (refreshed on every lab-up)
```

Lab client N runs `vsac27_Release.exe E:\OBHK0.3_v27\lab\pN` with the game folder as working directory. Its
config overrides: `[config] Server = 127.0.0.1:28080`, `IpAddress = 127.0.0.1` (loopback interface, no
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
`pcb2` folder before, original kept as `lab\C2-pcb2-original.lnk`). `HomeHost (lab server).lnk` starts the server
minimized; start it first or the clients stop on 21-01. Clients started from a shortcut are lab clients for the tool
too (`lab-press`, `lab-down` find them by their command line). For a controller on one of them: `lab-setup --controller N`.

## Commands

| Command | Does |
|---|---|
| `lab-setup [--clients 4] [--reset] [--controller N]` | write the instance folders; `--reset` deletes them first (new cards, empty saves) |
| `lab-server start` / `stop` | HomeHost alone (`lab-up` starts it when needed); start sets its STUN responder to 127.0.0.1 |
| `lab-up [--clients 2 \| 4 \| 1,3] [--card]` | HomeHost, then the clients, each pressed from the title to the mode select (HOME) in parallel (about 45 s) |
| `lab-press N KEYS [--grep RE]` | a key script on client N, its new log events |
| `lab-shot N [--out F]` | a screenshot of client N (background capture in background mode) |
| `lab-log N [--last 30] [--grep RE]` | events of client N's run |
| `lab-status` | clients, pids, logs, cards, HomeHost |
| `lab-down [--keep-server]` | stop every lab client (never the user's client) and HomeHost |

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

## Building HomeHost (once, again after a server patch change)

```bash
ST=<scratch folder>; git -C E:/research/EXVS2-POC archive HEAD Server-Over WebUIOver | tar -x -C "$ST"
cd "$ST" && git apply E:/research/EXVS2-POC/xDocs/HomeVersion_research/server-patch/server-over-home-matching.patch
printf '{ "sdk": { "version": "9.0.200", "rollForward": "latestFeature" } }\n' > global.json
dotnet publish Server-Over/Server-Over.csproj -c Release -o E:/OBHK0.3_v27/lab/homehost
```

The committed upstream source plus the one patch is the tested baseline (the POC working tree's Server-Over does not
build). HomeHost listens on `0.0.0.0:28080` (Configurations/kestrel.json) and keeps its database in
`lab\homehost\ServerOver.db`.

## Limits

- AI run 2026-11-16: four windowed clients at the mode select, 60 fps each; p1 + p2 random match -> online battle at
  58 fps each (match found 23 s after the second ENTRY_MATCHING).
- Not run yet: TEAM MATCH with four clients, rooms, co-op Triad pairing.
- `fatal` shows a message box on the user's desktop: avoid starting a clashing client on purpose.
- Two PCs on a LAN: same HomeHost on one PC, `[config] Server = <its LAN IP>:28080`, each client `IpAddress` /
  `BindAddress` = its own LAN address, StunConfig `Host` = the HomeHost PC's LAN address (xDocs 10 in EXVS2-POC).
