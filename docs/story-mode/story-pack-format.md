# Story pack format (`exvs2.story/1`)

The story mode (原作故事モード, shown in game as STORY) reads all of its
content from **one `.fhm2d` story pack** plus **one `.nus3audio`** of voice
lines. Every member of the pack is a UTF-8 JSON document, so a pack can always
be turned back into its named source: nothing is lost when FHM2D drops the file
names. The game-side runtime that reads the pack lives outside this
repository; this document covers the file format and the tool.

| Item | Where |
|---|---|
| Typed schema | `src-tauri/src/story_pack/model.rs` |
| Checks | `src-tauri/src/story_pack/validate.rs` |
| Source ↔ pack | `src-tauri/src/story_pack/layout.rs` |
| CLI | `fhm2d_tool story ...` (`src-tauri/src/story_pack/cli.rs`) |
| Editor (hierarchy, 3D viewport on the real stage, inspector, sequencer) | the app's **Story Editor** page, `src/page/StoryEditor/` (`docs/story-mode/story-editor.md`) |
| Source tree (user rule: `E:\XB\mod` is the source of every pack) | `E:\XB\mod\051mission\story\source\` |
| Built pack | `E:\XB\mod\051mission\story\` (`900story_pack\`, `900story_pack_structure.json`, `0x7B3CCED0.fhm2d`) |
| Game copy | `data\x64\mod\0x7B3CCED0.fhm2d` and `data\x64\091waveform\voice\story\STORY_VOICE_0000.nus3audio` |

## 1. Ids

| Id | Rule | Lab pack value |
|---|---|---|
| pack DPLID (file name) | mission script package family hash of the pack key: CRC-32 continued from state `0xAA71E366` over the upper-case key (`format/mission_hash.rs`, `family_hash`) | `900story_pack` → `0x7B3CCED0` |
| member id | `crc32(UPPER(key))` (zlib CRC-32) | `test.lab.ch01` → `2894631340` |
| voice cue hash | `crc32(UPPER(cue name))`, the native cue rule | `lab_ch01_001` |
| FHM2D item id | the member id, written to the structure `Item.unk1` (little-endian bytes) | |
| story voice key | `crc32("STORY_VOICE_0000")`, the voice key the DLL swaps in for a line | `0x03B96A80` |
| story vot pack | reserved DPLID, served from the `.nus3audio` track `__story_vot_pack` | `0x81B25E0E` |
| story bank pack | reserved DPLID, served from the `.nus3audio` track `__story_bank_pack` | `0x3F159AFC` |

`0x7B3CCED0` was checked against the 23 441 package ids in the OB
`dplcache_release` and `mod` folders on 2026-12-05: no collision. Member ids
must be unique across the whole pack; `story pack` refuses a collision.

## 2. Source tree

```text
source/
  story.json             { format, kind: "pack", key, languages }
  series/<key>.json      one series
  stories/<key>.json     one story
  chapters/<key>.json    one chapter (one stage)
  texts/<lang>.json      one table per language (ja, en, zh-Hans, zh-Hant)
  voice/<BANK>.json      the voice bank: the cue list of the one .nus3audio
  effects/<stem>.efxbn   the field marker and scene effects (section 4.6); effects.json may describe them
  media/media.json       the pictures and movies of the cutscenes (section 4.7); the files stay outside the pack
```

Rules: the file name is the member key; only these entries may exist; no
UTF-8 BOM; unknown JSON fields are errors. Keys of series / stories /
chapters / texts use `a-z 0-9 . _`; keys inside a chapter (actors, areas,
paths, objectives, triggers, flags, timers) and voice line keys use
`a-z 0-9 _`; the voice bank key uses `A-Z 0-9 _`.

## 3. Pack layout

One top folder `0` (the native convention), one folder per kind, members
sorted by key inside a folder. A member's path is
`<folder>/<flat index>.bin`, the flat index being the order of the member in
the packed file.

| Folder | Kind | Lab pack |
|---|---|---|
| 0 | manifest | `0/0.bin` |
| 1 | series | `1/1.bin` |
| 2 | story | `2/2.bin` |
| 3 | chapter | `3/3.bin` .. `3/5.bin` |
| 4 | text | `4/6.bin` .. `4/9.bin` |
| 5 | voice | `5/10.bin` |
| 6 | effect | `6/11.efxbn` .. `6/27.efxbn` |
| 7 | media | `7/28.bin` (one member, key `media`) |

Effect members are the EFXBN files as they are (not JSON). The manifest lists
them with kind `effect`, the stem as key and the effect id as id: the CRC-32
(zlib) of the lower-case stem, the rule of the game's effect registry, which is
also their FHM2D item id.

Every member starts with the envelope `format`, `kind`, `key`, `id`, `path`.
In source files `id` and `path` may be left out; when present they must equal
the computed values. The manifest lists every member with its `index`,
`path`, `kind`, `key` and `id`, plus `packId` and `languages`.

## 4. Members

### 4.1 Series and story

```json
{ "format": "exvs2.story/1", "kind": "series", "key": "test.lab", "order": 9000,
  "title": "series.test.lab.title", "stories": ["test.lab.trial"] }
{ "format": "exvs2.story/1", "kind": "story", "key": "test.lab.trial",
  "title": "story.test.lab.trial.title", "synopsis": "story.test.lab.trial.synopsis",
  "chapters": ["test.lab.ch01", "test.lab.ch02", "test.lab.ch03"] }
```

`title` / `synopsis` are text keys. Every story belongs to exactly one series,
every chapter to exactly one story; series `order` values are unique. A series may name `obSeries`, the
series_list entry id of an OB series: the STORY series card shows that series' machine select logo (series_list
`iconFileIndex`, a texture of pack 0xA0253AA0); without it the card shows no logo (its picture box stays black).

### 4.2 Chapter

| Field | Content |
|---|---|
| `title`, `briefing` | text keys |
| `stage.map` | native map hash (the mission `sys_0(0x40e)` value), `"0x"` + 8 hex digits |
| `stage.bgm` | BGM cue hash (`sys_0(0x33f)` value) |
| `stage.timeLimitFrames` | 1..216000 (60 fps) |
| `stage.seed` | u32 seed of the chapter's random numbers |
| `stage.partner` | `none` / `cpu` (story mode is single-player: the partner seat is always a CPU) |
| `stage.machine` | `{ "rule": "free" }` or `{ "rule": "fixed", "unit": <id> }`; with `fixed` the briefing asks after SORTIE: the story machine (no machine select and no burst popup: the grid decides that unit with V burst) or the player's own machine (the usual machine select); AGAIN / NEXT CHAPTER keep the choice |
| `stage.teams.player.cost`, `.enemy.cost` | team costs (player > 0) |
| `actors[]` | see below |
| `areas[]` | `{ key, shape: sphere / cylinder, center: [x,y,z], radius, height }` (height 0 for a sphere, > 0 for a cylinder) |
| `paths[]` | `{ key, points: [[x,y,z], ...] }` (at least one point) |
| `objectives[]` | `{ key, caption (text key), primary, goal }` (at least one primary; at most 5 mission board objectives: primary, not hidden, a goal that can be met, i.e. not `protect` / `timeUnder` / `noDamage`. In battle the board shows them one at a time as MISSION 1..5, with met / total for `destroy` / `destroyCount` goals of 2..10 (at most 10; a step bar for 2, 3, 5, 6 and 10), and the chapter's `scene` text on its headline; every other objective uses the info bars) |
| `triggers[]` | `{ key, once (default true), when, if [], do [] }` |
| `stageEdits[]` | `{ tag: <stage part model tag>, change: hide / show }` applied at battle start |

Actor:

| Field | Content |
|---|---|
| `key` | name used by triggers |
| `unit` | `"player"`, `"partner"` or a native unit id (`mst_mobile_suit_id`). Ids from 500000000 to 999999999 (the 5xx assist units, and the 7xx mission mob ids, which the game creates as 5xx assist characters, e.g. 733001001 Genoace as `CHR_533GNDAGE_701GENACE`) are **assist-only**: a trimmed MSC with no control scripts, only the summon sequence, and no CPU AI (0 of 5 AI contexts); they stand as targets and can be shot down, but never fight, move on their own, perform inputs or follow a forced move, so both validators refuse `actor.setAi`, `actor.perform`, `actor.retreat`, `actor.moveTo` and the role `escort` on them (a `protect` target that stands is fine) and `story lint` warns on every one. Ids from 1000000000 up are GVS ports (`1000000000 + GVS id`, e.g. the Gafran 1733005001, the Genoace 1733001001): OB's unit class table (`dword_1412E3EC0` in the exe, every id below 1e9) does not list them, so the game builds them as full characters with their CPU AI. A unit's packs must ship with the game: the unit list names units whose packs are not in the game data (the OB mission mob Gafran 733005001, pack 0xC57855F7: the loader crashed on it); `story validate --units` checks every unit (section 5) |
| `team` | `player` / `enemy` / `ally` |
| `pilot` | optional `{ name: <pilot_name_list row id>, show }` |
| `role` | `normal` / `boss` (team enemy) / `protect` / `escort` (team player or ally) |
| `deploy` | `start`, `trigger` (must be spawned by `actor.spawn` / `wave.spawn`), or `cast` (only inside cutscenes, section 4.7) |
| `aiLevel` | 0..9 |
| `spawn` | `{ pos: [x,y,z], facing: 0..359, entry: { style, frames } }`; style `stand` / `run` / `flyIn` / `hop` / `flip` = native initial action 0..4. The player / partner seat enters with `stand`, frames 1 (every official seat row; another style keeps moving the seat through the READY intro). The official rows on Side 7 (ground y 0) stand units at about y 200 (they land during the READY intro) and fly units in low, y 80..160 with 60 frames |
| `start` | optional `{ hp: {permille: 1..1000} or {value: >0}, exPermille: 0..1000, awaken: burst / endless }` (`awaken` fills the gauge itself, so not with `exPermille`) |
| `revive` | stock count (default 0) |

Exactly one actor has `unit: "player"`; one actor has `unit: "partner"`
exactly when `stage.partner` is not `none`; both are team player and deploy at
the start.

Goals (`"type"`): `destroy {actors}`, `destroyCount {team, count}`,
`survive {frames}`, `protect {actors}`, `escort {actor, area}`,
`capture {area, team, frames}`, `boss {actor (role boss), escapeCounts}`.

Events (`"event"`): `stage.start`, `battle.intro` (section 4.5), `battle.go`, `time.at {frames}`,
`time.every {frames}`, `timer.done {timer}`, `actor.spawned {actor}`,
`actor.hpBelow {actor, permille}` (`actor.spawned` fires on the appear request, the
unit's first frame; actions on the unit still wait until it stands), `actor.destroyed {actor, by?}` (`by`:
section 4.7),
`actor.escaped {actor}`, `area.entered {area, who}`, `area.left {area, who}`,
`area.held {area, team, frames}`, `team.countBelow {team, count}`,
`flag.set {flag}`, `objective.completed {objective}`,
`objective.failed {objective}`, `voice.finished {line}`, `actor.perform.finished {actor}`.
`who` is `{ "actor": "<key>" }` or `{ "team": "<team>" }`.

`actor.perform.finished` is an extended victory cue (`stage.winDelayFrames > 180`).
Use a non-seat CPU actor (not the player, partner or an assist-only unit).
Only a performance started during the pending win can finish this way: its
last scripted input and any longer turn must complete while the performer
is still present. A replaced, interrupted or missing performer does not
finish; losing the target after the action started does not cancel it.
Use `once: false` for retries. Completion does not imply a hit or a kill.
During this extended delay, `battle.win` requests results on the next tick;
the original deadline remains a fallback if the action cannot finish.

Conditions (`"is"`): `all {of}`, `any {of}`, `not {of}`, `flag {flag, set}`,
`actor.alive {actor, alive}`, `actor.hp {actor, cmp, permille}`,
`team.alive {team, cmp, count}`, `time {cmp, frames}`,
`area.contains {area, who}`, `objective.state {objective, state}`;
`cmp` is `lt` / `le` / `eq` / `ge` / `gt`; `state` is `hidden` / `active` /
`completed` / `failed`.

Actions (`"op"`): `actor.spawn {actor}`, `actor.despawn {actor}`,
`actor.setHp {actor, hp}` (`hp` a per mille of the maximum or an exact value, 1 at least, the unit's maximum at most:
the game keeps a unit's HP within its own maximum), `actor.finish {actor}` (from now on the unit takes every hit but cannot fall: the
director tops its HP up every frame; once its hits pause for 18 frames (a combo's finishing blow follows its rapid
hits after a pause, AGE-1's forward melee: stabs, then the upward thrust) or a hit knocks it into the air or down, its
HP is 1 and the next hit destroys it the game's own way, its attacker the killer: the finishing blow destroys it
whatever damage came before. Never a seat. A finisher without a pause before it lands on a full unit; a unit with no
hit after it is armed stays on the field), `actor.setEx {actor, permille}` (EX gauge, 500 = burst
ready), `actor.awaken {actor, mode: burst / endless}` (forced awakening of any
unit, enemy or ally: `burst` is a full burst that drains, `endless` stays awake
on a full gauge), `actor.endAwaken {actor}`,
`actor.setInvincible {actor, on}`,
`actor.retreat {actor, path, invincible, despawnAs: escaped / removed, speed?}`,
`actor.moveTo {actor, path, speed?}` (`speed` in units per second, 30..600,
default 360: an escort or a pursuit sets its pace with it, since the field's
wall keeps a route short; the unit first recovers: knocked, downed or
getting up, it plays the battle's own fall, down and get-up (or an air
recovery) while its CPU presses jump now and then, and once it is free
(the native reaction word clear) and rises on its own at a steady pace for a
third of a second it is carried through the path's
points in the air; meanwhile its CPU presses nothing else, so it neither
attacks on its way out nor steers against the move, and buildings on the
ground do not stop it; it flies at the path's heights (eased toward each
point's height at the move's speed; keep them under the stage's ceiling,
about y 500 on Side 7, `story lint` warns above y 480), a point counts as
reached when the unit is over it on the ground plane, a hit while carried
(a move without invincibility) makes it recover again first, a unit not
recovered after 15 s stops the battle, and an escort waiting for a hostile unit
holds its height; a point it cannot come over for
ten seconds stops the battle with its position. The field's wall (the stage's border collision,
about 491 from the centre on Side 7) holds a carried unit: a `retreat` held
there for 1.5 seconds leaves the field at the wall (its `despawnAs` applies),
so its path may aim beyond the wall; a `moveTo` point beyond it is an
authoring error that stops the battle. `moveTo` gives its `setAi` control back on
arrival, a `setAi` sent during the move applies then), `actor.setAi {actor, mode: hold / normal, target?}`
(CPU units only, never the player's seat: `hold` presses nothing, `target` makes
the CPU lock that unit of the other side and never switch away), `wave.spawn {actors}`, `objective.show / complete /
fail {objective}`, `flag.set / clear {flag}`, `timer.start {timer, frames}`,
`timer.stop {timer}`, `wait {frames}`, `bgm.play {bgm, fadeMs}`,
`voice.play {line, actor?}`, `message.show {text, bar: blue / red / green}`
(the text, in the game's display language, on one of the battle's own info
bars: the in-battle message HUD's InfoBar clips, which slide in, hold and
leave by themselves in 180 frames; a new message replaces the one on screen),
`stage.part {tag, change}`, `effect.spawn {actor, row, at: {pos} / {area} /
{actor}}` (a bullet row of `actor`'s own bullet table spawned by that unit at
a point: an explosion, smoke, a mine, a beam, or the unit's native assist row,
which appears there, attacks the owner's target and leaves by itself; the row
must be loaded in the battle, else the battle stops with that message),
`team.setCost {team, cost}`, `battle.win`, `battle.lose`, `battle.countdown`
(intro only, below).

The actions of one trigger run in order in their own task, so `wait` paces
them; an action on an actor that is still appearing (spawned by an
`actor.spawn` / `wave.spawn` just before) waits until it stands on the field,
so `wave.spawn` followed by `actor.setAi` on the new units works as written.
The battle's own clock decides the timing: `stage.start` and `battle.go` both
fire on GO (the first frame of the battle clock, after the READY intro), when
the battle has set every unit's HP / EX; start HP / EX / awakening are applied
then, and `time.at` / `time.every` / `survive` count from that frame. A unit
is counted destroyed only after it was seen on the field with HP. A chapter
has no draw: the player's team running out of cost is a loss, and the time
limit is a loss unless a primary `survive` objective makes it the win.
A support unit called into the battle is an ordinary actor: deploy
`trigger`, its own spawn point and entry, then for example

```json
{ "key": "support_attack", "when": { "event": "actor.spawned", "actor": "support" },
  "do": [ { "op": "actor.setAi", "actor": "support", "mode": "normal", "target": "ace" },
          { "op": "wait", "frames": 600 },
          { "op": "actor.retreat", "actor": "support", "path": "support_exit",
            "invincible": true, "despawnAs": "removed" } ] }
```

attacks the ace for ten seconds and withdraws; without the last two actions it
stays in the battle.

Static rules checked by the tool: every reference resolves; every flag that is
read is set somewhere; every timer that is used is started somewhere; frames
are 1..216000; per mille values are 0..1000 (HP thresholds 1..1000); text keys
exist in every language.

Run-time meaning the game side gives these values: a sphere area holds what
is within `radius` of `center`; a cylinder holds what is within `radius`
horizontally and between `center.y` and `center.y + height`; `area.held` /
`capture` count the frames a team has a unit inside while no hostile unit is
inside (they pause, never reset, while contested); HP thresholds compare at
the game's own percentage, so per mille values act in steps of 10.

All numbers are integers. Positions use the coordinates of the mission
scripts (the lab chapters take theirs, the map hashes `0xFE67F4F9` /
`0x08BEAE86`, the BGM hashes `0xBA15DF91` / `0xB5C4E41E` and the unit ids from
the official A-01 scripts `000triad_battle_a001_001` / `_003`).

### 4.3 Text

```json
{ "format": "exvs2.story/1", "kind": "text", "key": "ja", "strings": { "<text key>": "..." } }
```

One table per language of `story.json`; every key in any table must be in
all of them; no empty strings.

### 4.4 Voice

```json
{ "format": "exvs2.story/1", "kind": "voice", "key": "STORY_VOICE_0000",
  "audio": "091waveform/voice/story/STORY_VOICE_0000.nus3audio",
  "speakers": [ { "key": "pilot", "name": "speaker.pilot", "pilot": "0x........" } ],
  "lines": [ { "key": "lab_ch01_001", "speaker": "pilot", "text": "voice.lab_ch01_001", "frames": 120 } ] }
```

A voice member entry is a spoken line (`kind` `line`, the default: a
`speaker` and a caption `text`) or a sound cue (`kind` `sfx`: no speaker, no
caption). A line may be marked `"lastWords": true`: it still plays when its
speaker was shot down while it waited in the line queue (section 4.5). Every
pack carries the nine system sound cues of section 4.5 as `sfx` entries.

`audio` is fixed to `091waveform/voice/story/<key>.nus3audio` (relative to
`data/x64/`), and the key to `STORY_VOICE_0000` (the reserved voice ids of
section 1). The `.nus3audio` holds, in this order:

1. one BNSF (IS14) track per line, named and ordered as `lines`;
2. `__story_vot_pack`: a complete FHM2D pack (DPLID `0x81B25E0E`) with the
   voice order table (one situation per line, situation id = cue id =
   `crc32(UPPER(line key))`, chance 100 / 100, param14 900, heard by everyone,
   the shape of the official `sys_0(0x355)` situation `0x2655484B`) and an
   empty KPKP;
3. `__story_bank_pack`: a complete FHM2D pack (DPLID `0x3F159AFC`) whose
   nus3bank is named after the file (`STORY_VOICE_0000`) and lists the line
   tracks.

`story voice-build` writes this file; `story validate --audio <file>` /
`story pack --audio <file>` check the line tracks against `lines` and the two
pack tracks after them, and refuse any difference. At pack load the DLL reads
the two pack tracks and serves them as in-memory packs, so no other voice file
ships.

### 4.5 Play design

The rules behind these fields are the story mode game design (EXVS2-POC
`docs/agent-sessions/story-mode/game-design.md`); `story lint` reports where a
chapter works against them (section 5).

Chapter fields: `scene` (text key: the original scene the chapter recreates,
or an IF scene), `hook` (an authoring note: the one idea that makes the chapter
different; the lint compares the hooks of a story), `tempo` (`blitz` /
`standard` / `siege` / `duel` / `escort` / `pursuit` / `prologue`), `epilogue`
(text key shown on the result page after a clear and as "previously" on the
next chapter), `phases[]` and `variants[]`.

Stage fields: `parFrames` (the time of a good clear, 1..`timeLimitFrames`;
the rank compares with it), `openingHoldFrames` (default 90, 0..600: enemy
CPUs hold after GO), `winDelayFrames` (default 180, 180..900: frames between
the clear and native results, for victory scenes; the recorded clear time is
frozen while this delay runs), `partnerLoss` (`free`, the default: the partner's fall
costs the team nothing / `costs`), `partnerPullBack` (per mille 1..999: the
partner CPU flies back behind the player below this HP, then fights on; needs
`partner: cpu`), `maxAttackers` (default 2, 1..8: enemy CPUs that may target
the player at once; the nearest ones do, the others go for the partner or a
protected unit, bosses always fight freely).

Actor fields: `spawn.alternatives` (up to 8 more points; a unit spawned after
GO takes, of its points, the one farthest from the player outside the
player's view of the fight), `spawn.graceFrames` (default 45, 0..600: its CPU
holds once it stands), `spawn.telegraph` (default true: an enemy spawned after
GO is announced by the reinforcement call-out and sound 75 frames before it
appears; `false` is for an authored ambush),
`profile` (text key for the briefing / result pages), `card` (`{ title, text }`
text keys: the pilot card the player collects by shooting the actor down;
enemies only). The seats take no alternatives.

Chapter field `loadingScreen` (required): the course's loading briefing
(BF_Briefing) of the chapter. `code` is the scene code the screen shows, a
letter A..D or F, a hyphen and a number 1..99 (E would show "2on2" instead of
the class); `class` is `standard` / `target` / `boss`; `bosses` holds up to two
boss / target frames and `enemies` up to three enemy frames, at least one frame
in all, each `{ "actor": <enemy actor key>, "pilotName": <bool> }` with an
enemy actor listed once. The director builds a BSFO from it (one cast record
per frame, the frames on sec0 [2..3] and [5..7], the pilot-name bits in sec0[11],
the class as sec4[0] raw 0 / 1 / 2, the map, the time) and serves it to the
briefing alone under a private scene key; the battle keeps the carrier scene's
BSFO. The briefing loads each frame's unit and pilot pictures from the
character list, so frame units should be ones a shipped briefing shows
(`docs/agent-sessions/story-mode/briefing-bsfo-research.md` in EXVS2-POC).

Area field: `marker` (`capture` / `goal` / `hazard` / `waypoint`).
An area without one shows the marker of the active objective that uses it
(capture: the capture ring, escort / reach: the goal ring); `area.mark` shows
an area with a marker kind regardless of objectives.

Objective fields: `failHint` (text key of the result page hint when this
objective lost the chapter), `hidden` (secondary only: shown as ??? until
met). New goals: `reach {area, who}`, `pursuit {actor}` (an enemy shot down
before it escapes; its escape fails the goal), `flag {flag}` (met when the flag
is set), `timeUnder {frames}` and `noDamage {actor}` (secondary only: a star,
never the clear). `escort` takes `pause: { radius }`: the escorted unit waits
while a hostile unit is that close.

`phases[]`: `{ key, objectives: [...], bgm? }`. The first phase begins at GO;
`phase.begin` activates a later one's objectives (earlier objectives keep
counting), switches the music when it names one and plays the mission update
call-out and sound. An objective belongs to one phase at most.

`variants[]`: `{ key: hard / ex, unlock: clear / rankS, aiLevelDelta,
timeLimitFrames?, flags: [...] }`: the same chapter with every enemy's AI
level raised, its own time limit and flags set at GO (triggers read them);
`ex` needs `hard`. The play runs as `normal`, `hard` or `ex`.

Events: `phase.begun {phase}`, `actor.damaged {actor, permille, withinFrames}`
(the actor lost that much HP within the window), `pool.empty {pool}`.
Conditions: `player.unit {unit}` (the player flies this unit), `variant
{variant: normal / hard / ex}`.

Actions: `voice.play` takes `priority` (`story`, the default: waits its turn;
`callout`: dropped after waiting 180 frames; `bark`: plays only when nothing
plays or waits, at most once per 600 frames per line and twelve times per
chapter) and `skipOnRetry` (skipped from the second attempt of the chapter in a
session); `voice.pool {lines, actor?, priority}` (one line picked with the
chapter seed); `sfx.play {sfx}` (lines and sound cues share the game's one
pilot-line channel: one sound at a time, nothing is cut short; a cue behind a
line waits for it and its gap, a line behind a cue waits for the cue, a cue
waiting over 180 frames is dropped, so time an opening as alarm then lines);
`warning {text, bgm?}` (warning sound, the
text on the red bar, the music); `phase.begin {phase}`; `pool.start {pool,
actors, alive}` (keeps `alive` of the trigger-deployed actors on the field
until the list runs out; each refill is a spawn after GO) and `pool.stop
{pool}`; `actor.addHp` / `actor.addEx {actor, permille}` (-1000..1000, not 0);
`hazard.strike {area, actor, row, warnFrames}` (the red warning ring for
`warnFrames` >= 60, then the actor's bullet row fires at the area);
`area.mark {area, on}`.

Staging actions (演出): `stage.hold {frames, featured}` (1..600 frames, at
least one featured actor = the units its shots show, on the field; until
`stage.release` or its frames run out the battle holds as OB's own mission
camera beats do: the player's stick and A / B / C / D are not read, every CPU
presses nothing and locks on no one, every unit is invincible and held where it
stands, also one that appears during the hold (a trigger actor that stands in the
air stays there, so an entrance can be filmed far out and the unit comes in when
the hold ends; the hold itself starts when its featured units stand, and a unit
stands about 14 frames after its appear request with entry `stand`, 19 with
`flyIn` (game log 2026-12-08), then falls or flies on until a hold pins it, so a
pair let go at y 120 is held a little lower, still in the air); an `actor.perform` plays meanwhile (its unit acts and is not held),
a forced move keeps its own carry; the battle clock keeps running and the HUD
stays, so line captions show; a hold while one lasts stops the battle) and
`stage.release`; `camera.shot {actor, azimuth,
distance, height, elevation, fov?, frames}` (the view orbits the unit:
azimuth -180..180 degrees from its facing, 0 = in front of it, distance
10..3000 (a normal unit is about 20 units tall, its body centre 10 x its scale
above its root: distance 10..20 with height 12..14 frames its chest), look-at height -600..600 over the unit, elevation -80..80 degrees,
fov 10..90 degrees or the game's, 1..600 frames; the shot also ends with
`camera.release`, when its unit is gone, or when the battle ends; optional
`orbit` (degrees per second -180..180, not 0: the azimuth turns), `to`
(`{azimuth, distance, height, elevation}` in the same ranges, reached at the last
frame with a smoothstep ease; not with `orbit`), `lookAt` (exactly one of
`{actor}` / `{pos}` / `{area}`: the eye stays where azimuth / distance / elevation
put it around `actor`, the view looks at that place plus `height`), `blendFrames`
(0..60, default 0: the view blends in from the current camera and back out to the
battle camera; in and out must fit in `frames`), `fixed` (default false: the eye
takes the unit's position and facing on the shot's first frame and keeps them, so
the unit turns or moves inside a still frame; the azimuth still counts from that
first facing); a shot may film an actor that is
still appearing, from its appear request) and
`camera.release`; `actor.finish {actor}` (see above); `actor.perform {actor, target?, aimAt?, inputs: [{keys, frames}]}`
(a CPU unit, never the player's seat, plays 1..32 steps of held buttons, each
1..300 frames: `forward` / `back` / `left` / `right` (relative to the unit),
`shoot`, `melee`, `jump`, `search`, no opposite directions in one step, an
empty list releases everything; `target` (the other side) is locked
meanwhile; a perform whose target the battle already took (shot down, removed or escaped, e.g. by the
scene's own hits before its next perform) is skipped and logged, a target never on the field stops the battle; `aimAt` (exactly one of `{pos}` / `{area}`, not with `target`) turns the
unit toward that place and holds no lock while its steps play (the DLL switches the
unit's lock-on off, so its shots fly along its facing into the place; EXVS2-POC
architecture §14l); `turnFrames` (0..120, needs `aimAt` or `target`: the unit
turns toward that place, or toward the target where it stands when the perform
starts, over that many frames, the short way round and eased, its position kept;
without it `aimAt` turns the unit at once and `target` does not turn it); no unit
attacks before the battle starts, so a perform belongs after GO, in a
`stage.hold` when the battle should wait for it, or in the intro after
`battle.start`; a unit in a forced move cannot perform); `actor.kill {actor}` (not
a seat: HP 0 and the battle's own destruction, explosion, cost and the
destroyed event, as a lethal hit starts it). The input block and the camera
are leases the director renews every frame: a battle left in the middle of a
beat gives them back within a quarter second. `stage.machine
fixed` puts that unit in the player's seat whatever the machine select
picked (the player row's P1 makes the participant refresh take the row's
unit).

Intro (before GO): event `battle.intro` fires once, before the battle-start
countdown (the battle-start jingle: READY, 3-2-1, GO, about 4 s). The start units
land while the screen is still black, so the intro's first frame already shows
them standing and its first camera shot. Its triggers may only use `camera.shot`,
`camera.release`, `voice.play`, `voice.pool`, `sfx.play`, `wait`, `flag.set`,
`flag.clear`, `battle.start`, `battle.countdown` and, after `battle.start`,
`actor.perform` on actors deployed at the start, with conditions `flag`, `variant`, `player.unit` (and `all` / `any` /
`not`); every other action is refused ("cannot run before GO"), and so is a
`camera.shot` on, or `lookAt` an, actor deployed by trigger ("not on the field
before GO"). Action `battle.countdown` (no fields) starts the countdown: the
battle waits for it, so the director's own opening (shots, lines, a CPU firing)
plays first; the intro trigger may go on during the countdown. At most one per
chapter, only in a `battle.intro` trigger without conditions, at most 1800 frames
of `wait` before it in that trigger. Without one the countdown starts with the
intro. No unit acts before GO (the game starts its battle manager at GO): an
intro `actor.perform` never fired in game (two runs, 2026-12-07), so both
validators refuse it there unless `battle.start` comes before it in the same
trigger ("battle.intro: actor.perform cannot run before the battle starts").
Action `battle.start` (no fields) starts the battle behind the opening: the game
runs its own battle start at once (the battle manager, every unit may act, the
clock runs) but keeps READY, 3-2-1, GO for `battle.countdown`, and the stage holds
as in `stage.hold` until GO (the player's input off, every CPU but a performing
one pressing nothing, every unit invincible and held where it stands). GO, and
event `battle.go`, is the end of the countdown. At most one per chapter, only in
the unconditional `battle.intro` trigger that holds the `battle.countdown`, before
it; after it that trigger may use `actor.perform` on actors deployed at the start
(a `target` too). The battle clock runs from `battle.start`, so the battle's time
limit is the chapter's (or its variant's, plus ASSIST time) plus the waits from
`battle.start` to `battle.countdown` plus 246 frames of countdown (READY, 3-2-1,
GO, measured in game): the HUD clock shows the chapter's time at GO. The AGE chapter's opening fires the Gafran's
volley this way (EXVS2-POC architecture §14o).
Lines and captions play before GO. `story lint` warns
on a `camera.shot` longer than 120 frames outside a `stage.hold` and outside the
intro, since the player keeps the controls. The director-mode actions below
(`sound.mix`, `sound.reset`, `camera.shake`, `screen.fade`, `screen.fadeIn`,
`caption.show`, and `actor.place` on an actor deployed at the start) may run in
the intro too.

Director mode (R18, EXVS2-POC plan R18 / architecture §14p):

- `camera.shot` films exactly one of `actor` and `at` (`{pos}` / `{area}`: a
  place of the map, for an establishing shot; the azimuth then counts from the
  map's +Z axis, and `fixed` is refused). `roll` (-45..45 degrees) tilts the view;
  `to` may also ease `fov` (the shot needs its own `fov` to start from) and `roll`.
- `sound.mix {bus, db, fadeFrames?, frames?}`: one bus of the director's mix goes
  to `db` (-90..12, relative to its normal 0 dB; -90 mutes) over `fadeFrames`
  (0..600, default 0); with `frames` > 0 (not shorter than the fade) it comes back
  to 0 dB after that many frames over the same fade, with 0 (the default) it stays
  until the bus's next `sound.mix` / `sound.reset` or the battle's end. Buses:
  `bgm`, `se`, `voice` (the game's BGM / sound effect / voice option groups,
  added on top of the player's own volume setting; a muted channel stays muted),
  `battleSe`, `moveSe` (the battle and movement / landing effect sub-groups),
  `muzzle` (every unit's firing sounds), `hit` (impacts), `hitMark` (hit marks):
  mix groups of the game's sound config that no game code sets, so the director
  owns them (whether each carries exactly those sounds is checked in game, plan
  gate G-A1). Every bus goes back to 0 dB when the battle ends or is left.
  "Make the Gafran's volley louder" is `sound.mix muzzle 9` with `frames` covering
  the shots, with `sound.mix bgm -10` under it.
- `sound.reset {bus?, fadeFrames?}`: one bus, or every bus without one, back to 0 dB.
- `camera.shake {amplitude, frames, frequency?}`: the view (a story shot or the
  battle camera) jolts by up to `amplitude` map units (1..60; a unit is about 20
  tall) `frequency` times a second (2..30, default 12), fading out over `frames`
  (1..600). A new shake replaces one that runs.
- `screen.fade {color: black / white, alpha?, frames}`: the battle's screen fader
  (the scene-change fader) goes to the colour at `alpha` per mille (1..1000,
  default 1000) over `frames` (1..600); it stays until `screen.fadeIn {frames}`;
  a faded screen fades back in over 10 frames when the battle ends. A white flash
  is `screen.fade white 400` over 4 frames, then `screen.fadeIn` over 30. `story
  lint` warns on a fade the same trigger never lifts.
- `caption.show {text, speaker?, frames}`: "speaker：text" (or the text alone)
  on the line caption plate for `frames` (1..600), without a voice; a line's own
  caption replaces it when the line starts (one plate).
- `actor.place {actor, pos, facing}`: the unit stands at `pos` facing `facing`
  (0..359) at once (a cut between two beats); refused at run time on a unit in a
  forced move; a hold keeps it at the new place.
- The editor's `actor.perform` move presets (main / sub / special shot, special
  melee, a three-hit melee, forward melee, jump, burst) only add input steps of
  the existing keys (sub = shoot + melee, special shot = shoot + jump, special
  melee = melee + jump, burst = shoot + melee + jump), each followed by a release;
  no new field.

`story lint` also warns on a bus pushed above +6 dB with `frames` 0 that the
trigger never resets.

The director also: plays one line at a time with 20 frames between lines;
plays sound cues on the same channel (one sound at a time, see `sfx.play`); lets a
won chapter play on 3 s after its deciding moment (the player invincible, the
last lines and shots go on) before the battle ends; keeps the loading briefing
up at least 6 s; holds an info
bar at least 90 frames before the next replaces it (red ones go first); shows
the time warnings at 60 / 30 / 10 seconds left (red bar and sound) unless a
primary `survive` objective makes the clock the goal; marks the last two
enemies of an active destroy / boss / pursuit objective with beacons and a
call-out; records the score when the battle is decided (stars = secondary
objectives met; rank S / A / B / C from time against par 40, damage taken 30
and stars 30 points; a play with ASSIST is A at best; a loss's reason).

System texts every language defines: `story.sys.reinforcements`,
`story.sys.warning`, `story.sys.mission_update`, `story.sys.time_60`,
`story.sys.time_30`, `story.sys.time_10`, `story.sys.last_enemies`,
`story.sys.fail.time_up`, `story.sys.fail.shot_down`,
`story.sys.fail.protect_lost`, `story.sys.fail.escort_lost`,
`story.sys.fail.escaped`, `story.sys.fail.objective`, `story.sys.assist`, the STORY pages' sortie button
`story.sys.ui.sortie`, the briefing's machine choice of a chapter with `stage.machine` fixed
`story.sys.ui.machine_story` / `story.sys.ui.machine_own`, and the STORY pages' texts (templates: each `{field}` must stay in every language):
`story.sys.ui.series_prompt`, `story.sys.ui.story_count` (`{n}`), `story.sys.ui.chapter_count` (`{n}`),
`story.sys.ui.clear_count` (`{n}` cleared, `{m}` chapters), `story.sys.ui.previously` (`{text}` = the last cleared
chapter's epilogue), `story.sys.ui.seconds` (`{n}`), `story.sys.ui.lock`, the briefing headings
`story.sys.ui.head_goal`, `story.sys.ui.head_time`, `story.sys.ui.head_variant`, `story.sys.ui.head_partner`,
`story.sys.ui.head_enemy`, `story.sys.ui.head_pilot` (the actors' `profile` texts under it), `story.sys.ui.partner_none`, `story.sys.ui.partner_cpu`, and `story.sys.ui.enemies`
(`{n}` enemies, `{b}` bosses, `{r}` of them arriving after the start), and the result page's buttons
`story.sys.ui.next_chapter`, `story.sys.ui.again`, `story.sys.ui.to_chapters`. The STORY v3 pages add
`story.sys.ui.best` (the RECORD card's best-time head), `story.sys.ui.rank`, `story.sys.ui.clear_time`,
`story.sys.ui.secondary` (the result panel's heads), `story.sys.ui.machine_fixed` / `story.sys.ui.machine_free`
(the MACHINE card's rule line), `story.sys.ui.enemy_units` (the briefing's slab of unnamed enemies) and
`story.sys.ui.new_chapter` (the result's newly opened chapter, an OB-style English caption in every language).

System sound cues (voice entries of kind `sfx`): `sys_warning`,
`sys_reinforce`, `sys_objective_done`, `sys_objective_failed`,
`sys_mission_update`, `sys_time_warning`, `sys_capture_tick`,
`sys_capture_done`, `sys_hazard`.

### 4.6 Field marker effects

`effects/` holds the 13 marker EFXBN files the director shows (a
closed set) and any number of scene effects `eff_story_fx_<name>` that
`effect.play` plays (section 4.7). The markers: `eff_story_capture_neutral`, `_capture_own`,
`_capture_contested`, `_capture_enemy`, `_capture_progress`, `_capture_done`,
`_beacon`, `_goal`, `_protect`, `_protect_danger`, `_hazard_warn`, `_shield`,
`_waypoint` (`eff_story_` prefix). Enemy beacons, reinforcement telegraph
columns, objective-done rings and exit gates were dropped after the user's
in-game test (2026-12-06). They use only textures and models of OB's boot common
pack, referenced by hash. The contract: a persistent marker is emitted again
every 36 frames and lives 48 (it fades in and out over 12 frames so two
instances cross-fade); one-shots play once; areas are authored at a radius of
100 units on the ground plane and scaled by the area's radius. At pack load
the DLL registers them with the game's effect manager the way an effect pack
resource does. `effects/effects.json`, when present, must describe exactly the
files: `{ "format": "exvs2.story-effects/1", "effects": [ { "stem", "id",
"kind": "persistent" | "oneShot", "lifeFrames" (48 for persistent) } ] }`.
Every block stays on the native draw scheme: a file with `extraFlags & 0x2000`
(full brightness) is refused, because no shipped OB effect uses it and the
markers that carried it blacked out the battle's 3D layer in game
(`olea-effect-research/aleo-to-efxbn.md` §7.3).

### 4.7 Cutscenes and media (R22)

A cutscene is one authored scene on its own clock. `cutscene.play` starts it:
the lead-in fades the top layer (drawn by the DLL over the whole frame and the
HUD) while the battle holds, the HUD hides at full colour, then the tracks run
on the cutscene's clock; at its end the battle resumes where it stood (units put
back, cast removed, HUD back, top layer fading out), concludes (results), or is
won / lost. Pictures and movies are drawn by the DLL's own media layer (Media
Foundation H.264 + AAC, XAudio2, WIC, DirectWrite; no USM).

Chapter `cutscenes[]`:

| Field | Meaning |
|---|---|
| `key` | `a-z 0-9 _`, unique in the chapter |
| `clock` | `freeze` (default): the battle clock, the clear time and par stand still; `run` |
| `hud` | `hidden` (default) or `shown` |
| `letterbox` | the black bars of a 2.35:1 picture on the top layer: `none` (default), `top`, `bottom` or `both`; they slide in over 20 frames and out the same way at the end. A caption sits inside (or above) the bottom bar when there is one |
| `skip` | hold START 1 s: `never`, `seen` (default: once the scene was watched to its end, `story_progress.ini` section `[cutscenes]`, `<chapter>.<cutscene>=1`), `always` |
| `cast` | the `deploy: cast` actors this cutscene stands on the field at frame 0 (or with an `actor.spawn` track) |
| `end` | `resume`, `conclude` (only from a `battle.decided` trigger), `win`, `lose` |
| `restore` | with `resume`: units go back to where they stood (default true) |
| `outFrames` | with `resume`: the top layer fades out over this many frames (0..600, default 30) |
| `frames` | the cutscene's clock length, 1..36000 (ten minutes) |
| `tracks[]` | `{ frame, op, ...the action's own fields }` in frame order, every `frame` <= `frames` |

Track ops: `camera.shot`, `camera.release`, `camera.path`, `camera.shake`,
`actor.spawn`, `actor.despawn`, `actor.place`, `actor.perform` (the player's
seat too: the director presses its pad), `actor.kill`, `actor.finish`, `actor.visible`,
`actor.setInvincible`, `actor.setHp`, `actor.setAi`, `effect.spawn`,
`effect.play`, `voice.play`, `sfx.play`, `caption.show`, `sound.mix`,
`sound.reset`, `screen.fade`, `screen.fadeIn`, `time.scale`, `media.image`,
`media.movie`, `media.clear`, `flag.set`, `flag.clear`, `bgm.play`. Anything
that changes the battle's rules (objectives, phases, pools, timers, holds,
waits, the result, another `cutscene.play`) stays in triggers. Inside a cutscene
with a hidden HUD, line and caption texts draw on the media layer (the native
caption plate is part of the HUD).

`deploy: cast` actors exist only inside the cutscenes that cast them: never
counted (objectives, team counts, cost, deciding downs, score, cards, beacons,
briefing frames), no call-out, grace or alternatives, role normal, no card /
profile / revive, invincible unless a track kills them, removed when the
cutscene ends. Only the tracks of a cutscene that casts one may name it. Any unit
id whose packs ship stands as a cast actor; assist-only ids cannot perform.

Actions:

- `cutscene.play {cutscene, leadIn?: {color: black / white, fadeFrames 0..600,
  alpha? 1..1000}}`: the trigger's later actions run after the cutscene. A
  `battle.decided` trigger plays only `end: conclude` cutscenes; a
  `battle.intro` trigger plays `end: resume` ones before its `battle.countdown`.
- `hud.hide` / `hud.show` (triggers only): the battle HUD layer is not drawn
  until `hud.show` or the battle's end.
- `actor.visible {actor, on}`: the unit's model is not drawn; it keeps its hit
  box, its AI and its place (the DLL switches every shell of the unit off and
  tells each shell's scene object, as the game's own part hiding does, and keeps
  them off each frame; showing writes back exactly what was on, gate G-CS4). From
  a trigger it lasts until changed or the battle ends (the native finish shows
  it again); from a cutscene track the unit is drawn again when the cutscene ends.
  A unit not on the field is left as it is (logged).
- `time.scale {rate 100..999 per mille, frames 1..600}`: slow motion for that
  many real frames.
- `effect.play {effect: eff_story_fx_<name>, at: {pos | area | actor}, scale?
  100..10000 per mille}`: a scene effect of the pack, once.
- `camera.path {keys[2..16], lookAt?, blendFrames?}`: each key `{frame, pos,
  azimuth, distance, height, elevation, fov?, roll?}` (as `camera.shot` at a
  place); the first key at frame 0, frames rising, at most 1800; the eye moves
  smoothly through the keys (fov on every key or none).
- `screen.fade` / `screen.fadeIn` take `layer: native` (default, the battle's
  scene fader) or `top` (the media layer, over the HUD).
- Tracks only: `media.image {media, frames, fit: contain / cover, fadeFrames
  0..120, pan?: {from, to: {x, y: -500..500 per mille, zoom 1000..3000}}}` (the
  picture ends inside the cutscene), `media.movie {media, fit, volume?
  0..1000}` (the cutscene's clock waits until the movie has played; its sound
  plays at the player's music volume times `volume`, the BGM ducked under it),
  `media.clear {fadeFrames}`.

Events: `actor.down {actor, by?}` (every down, the player's and partner's
seats included), `battle.decided {result: win / lose}` (the result pages wait for
the trigger; a lose trigger defers the loss as `stage.winDelayFrames` defers a
win), `cutscene.finished {cutscene}`, `media.finished {media}`. Stage:
`loseDelayFrames` (180..900). `by` on `actor.down` / `actor.destroyed` (gate
G-CS7) names the actor whose unit dealt the down: the down's last attacker, an
assist or a sub-unit counting as its owner; a down nobody is known to have
dealt (`actor.kill`, an attacker that is no chapter actor or is no longer on
the field) never matches it. `by` is another known actor (not empty), never
the actor itself. A unit's new life (a revive) forgets the last down's killer.

Media member `media/media.json`:

```json
{ "format": "exvs2.story/1", "kind": "media", "key": "media",
  "items": [
    { "key": "age_ch01_still", "kind": "image", "file": "age/ch01_still.png", "width": 1920, "height": 1080 },
    { "key": "age_ch01_end", "kind": "movie", "file": { "ja": "age/ch01_end_ja.mp4", "en": "...", "zh-Hans": "...",
      "zh-Hant": "..." }, "width": 1920, "height": 1080, "frames": 1800, "audio": true } ] }
```

Files live under `data/x64/800etcetera/movie/story/` (source
`E:\XB\mod\800etcetera\movie\story\`), paths in lower case with `/`. A
per-language file names a file for every pack language (no fallback).
Movies: MP4 with `moov` first (faststart), H.264 Baseline / Main / High
(8-bit 4:2:0) up to 1920x1080 and 60 fps, no sound or AAC-LC 48 kHz stereo, up
to ten minutes; pictures PNG / JPEG up to 4096 a side. `width`, `height`,
`frames` (battle frames, 60 a second, rounded up) and `audio` are the files'
facts: `story media --write` records them, `validate --media-dir` checks them.
Normalise a movie with
`ffmpeg -i in -c:v libx264 -profile:v high -pix_fmt yuv420p -r 30 -c:a aac -ar 48000 -ac 2 -movflags +faststart out.mp4`.

## 5. CLI

From `src-tauri/` (Debug build):

```powershell
cargo build --bin fhm2d_tool
.\target\debug\fhm2d_tool.exe story validate "E:\XB\mod\051mission\story\source"
.\target\debug\fhm2d_tool.exe story lint "E:\XB\mod\051mission\story\source"
.\target\debug\fhm2d_tool.exe story new "E:\XB\mod\051mission\story\source" --chapter test.lab.ch04 --story test.lab.trial --tempo blitz
.\target\debug\fhm2d_tool.exe story timeline "E:\OBHK0.3_v27\EXVS2-debug-<run>.log" --output "..\tmp\story-timeline.html"
.\target\debug\fhm2d_tool.exe story pack "E:\XB\mod\051mission\story\source" --output "E:\XB\mod\051mission\story" --replace
.\target\debug\fhm2d_tool.exe story unpack "E:\XB\mod\051mission\story\0x7B3CCED0.fhm2d" --output "..\tmp\story-pack\unpacked"
.\target\debug\fhm2d_tool.exe story ids test.lab.ch01 lab_ch01_001
.\target\debug\fhm2d_tool.exe story media "E:\XB\mod\051mission\story\source" --media-dir "E:\XB\mod\800etcetera\movie\story" --write
.\target\debug\fhm2d_tool.exe story validate "E:\XB\mod\051mission\story\source" --media-dir "E:\XB\mod\800etcetera\movie\story"
.\target\debug\fhm2d_tool.exe story pack-id 900story_pack
.\target\debug\fhm2d_tool.exe story voice-build "E:\XB\mod\051mission\story\source" --wav "E:\XB\mod\091waveform\voice\story\source_wav" --encoder "E:\research\EXVS2-Audio-Editor\target\debug\exvs2_audio_editor.exe" --dplcache "E:\OBHK0.3_v27\data\x64\dplcache_release" --bank-base 0x87D4809B --output "E:\XB\mod\091waveform\voice\story"
```

`validate --units <character_id_table.bin> --pack-dir <dir> ...` also reads the
unit table (`E:\XB\mod\012list\character_id_table\character_id_table.bin`) and
refuses a chapter unit (an actor's numeric unit, the fixed machine) without a row,
or one of whose six packs (model, effect, sound, param, MSC, motion) is in none of
the folders as `0x%08X.fhm2d` or `.vgsht2` (give the game's `data\x64\mod` and
`data\x64\dplcache_release`); it lists every unit with the files it found.

`lint` validates, then reports design warnings with the place they come from:
three chapters of one tempo in a row, repeated hooks in a story, a time limit
outside 1.5 .. 2.5 x par, no enemy in the tempo's first quiet span after GO, a
`wait` longer than it, an enemy spawned after GO with one spawn point or
without telegraph, more than 6 marker effects or 8 units at once, a chapter
without a secondary objective, a primary objective that can fail without a
`failHint`, a spawn point, an area edge or a `moveTo` point farther than 480
from the centre in x or z (the field's wall may stand in front of it; a
`retreat` path may aim beyond), an escorted unit's route that ends outside its
goal area, a `moveTo` / `retreat` point above y 480 (the stage's ceiling may
hold the unit lower), a `stage.hold` longer than 6 s, and captions that need
more frames to read
(12 CJK / 15 other characters a second) than the line shows or run past the
plate's two lines.

`new` writes a chapter skeleton for a tempo (map, music and an enemy unit id
taken from the story's first chapter), adds its texts in every language,
lists it at the end of the story and validates the tree; a refused result is
put back as it was.

`timeline` reads the director's beat lines (`[Story] beat <frame> <kind>
<words>`) of the last story battle in a game log and writes a page with the
enemies alive and the player's HP over time, every beat on the time axis and
the dead time (no enemy, no line) shaded.

`voice-build` reads `<line key>.wav` for every entry of the voice member (lines
and sound cues),
encodes them to BNSF with the Audio Editor (`--convert-bnsf-dir`), builds the
vot pack and the bank pack (`--bank-base` names a vanilla pilot-voice bank pack
in `--dplcache` whose 48 kHz record layouts the new bank copies), writes
`<BANK>.nus3audio` and checks it again.

`pack` validates, writes the folder layout and `_structure.json`, packs with
the project packer and reads the result back (every member byte for byte,
every item id equal to its member id). `unpack` runs the same checks on a
packed file and writes the named source tree (with `id` / `path` filled in).
An existing build is only replaced with `--replace`; `unpack` needs an empty
output folder.

Verified 2026-12-05: the first lab pack packed to 11 members (7 506 bytes) and
`unpack` → `pack` gave a byte-identical `.fhm2d`. The current lab pack has 4
chapters (`test.lab.ch00` uses only what the first game-side build runs) and
12 members.
