# Story Editor

The app's **Story Editor** page (sidebar, EXVS2 group, after Scene Edit; route `/StoryEditor`) edits a story pack
source tree (`docs/story-mode/story-pack-format.md`) the way a game-engine editor does: every chapter object stands
in 3D on the real stage, carries a move / rotate / scale gizmo, and the chapter plays back with the director's
camera, the battle HUD, the sound mix and the voice lines. It is a separate feature from the Scene Editor and shares
no state with it (it reuses the stage loader commands and viewport parts read-only).

Code: `src/page/StoryEditor/` (page), `src/services/storyEditor/` (command wrappers),
`src-tauri/src/story_editor_commands.rs` (Tauri commands), `src-tauri/src/story_pack/` (the format, validation,
lint and pack rules; the only authority).

## Layout

```
Toolbar: Open · Reload · Save · Undo / Redo | Q W E R · Snap | Edit / Preview | Scene / Director camera | Standard / EXVS2 | Copy for AI · Lint · Pack · Settings
Left dock (Hierarchy | Story) | Viewport (real stage, gizmo, HUD in Preview) | Inspector (selection)
Bottom dock: Sequencer | Problems | Console | Texts | Voice bank | Media
```

- **Hierarchy**: the open chapter: actors (and their spawn alternatives), areas, paths (and points), objectives,
  triggers (expand to their actions), cutscenes (expand to their tracks), camera shots (trigger shots and cutscene
  `camera.shot` / `camera.path` tracks). `+` on a group creates the item at the viewport's look-at point (a new shot
  is framed from the scene camera; with a cutscene or a track selected it becomes a track after it, on its frame).
  Context menu: focus, duplicate, delete.
- **Story**: series, then stories, then chapters; click opens a chapter; *New chapter* runs `story new`
  (refused while there are unsaved changes; the source is read again afterwards).
- **Inspector**: the selection's fields (schema driven), its problems, and for a camera shot (a trigger action or a
  cutscene track): *Pilot* (look through the shot), *Set framing from view*, *Pilot end (to)*, *Set end (to) from
  view*, *Preview from here*. A cutscene (or one of its tracks): *Open its timeline* (the Sequencer on the cutscene's
  clock) and *Preview from here* (its lead-in). A track's form is its action's with `frame` (the cutscene's clock)
  first; *Add track* offers only the ops a track may run, and a trigger's action list never offers `media.*`.
- **Viewport**: right drag orbits, middle drag pans, wheel zooms, Alt + left drag orbits, right drag + W A S D Q E
  flies. Click selects a chapter object; a click on nothing selects the chapter.
- **Sequencer**: the simulated timeline (`sim/simulate.ts`, a port of the director's rules): START / READY / GO /
  BATTLE / RESULT marks, tracks Cutscene (lead-in, then the run to its fade back), Camera, Media (pictures, movies,
  scene effects), Hold, Lines, Messages, Sound mix, Screen (fades of both layers, shakes, slow motion), Units,
  Objectives, Log, Scenario. A block click selects the action or track that made it (a cutscene block the cutscene)
  and seeks to it; click or drag the ruler to scrub. *View* narrows it to one cutscene's run: the ruler counts from
  the cutscene's frame 0 (its lead-in counts back), with LEAD-IN / 0 / END marks; a cutscene no trigger played in the
  preview says so.
- **Problems**: the Rust validator on the unsaved tree (400 ms after the last change); a chapter problem opens the
  chapter and selects the actor / objective / trigger (or area) it names.
- **Console**: what open, save, lint, pack, new chapter, stage and audio loading reported.
- **Texts**: every text key in every pack language; edit in place, add a key to all languages, remove a key.
- **Voice bank**: speakers and lines (key, kind, speaker, text key, frames, last words); play a line's WAV and set
  `frames` from the WAV length.
- **Media**: the media member (`media/media.json`, created here when the source has none): key, kind, file (one for
  every language or one per language), the recorded facts. *Probe files* reads every file under the media folder as
  the game's loader takes it (`story_editor_probe_media`, the same probe as `fhm2d_tool story media`): its facts, or
  why the game would refuse it; ✓ writes the probed facts into the item (one undo step). The eye previews the file
  (`<img>` / `<video>` through the asset protocol) in the caption language.

## Objects in the scene

| Object | Look | Gizmo |
|---|---|---|
| Actor spawn | team-coloured dummy standing where the unit lands (player blue, ally green, enemy red; `deploy: trigger` translucent), facing wedge, label `key · unit`; selected, a diamond marks the spawn point and a dashed line the way down | move (W): x / z move the unit, y raises or lowers its spawn point; rotate facing (E) |
| Spawn alternative | ring where the unit would land from it, dashed line to the unit | move (as the unit) |
| Area | amber cylinder or sphere | move; scale (R): x / z set the radius, y the cylinder height |
| Path | violet line; points as boxes | the path handle moves every point; a point moves alone |
| Place (`aimAt`, `lookAt`, `at`, `actor.place` `pos`) | orange marker | move |
| Camera shot | cyan camera with a frustum, looking at its subject; `to` as a ghost camera (cutscene tracks too, labelled `cutscene~index`) | move: the framing (azimuth, distance, height, elevation) is solved again around the shot's subject |

Coordinates are the game's: x / y / z as in the files, facing in degrees about y, facing 0 looks along +Z. Snapping
(toolbar magnet): move step in units, rotate step in degrees, on the stored point (a unit's spawn point). One gizmo
drag is one undo step.

A unit's `spawn.pos` is where the game lets it go, not where it stands: the official rows put it about 200 over the
ground, and the unit drops onto the stage while the screen is still black, so the intro's first frame shows it
standing. The viewport draws it that way: the dummy stands on the first stage surface under its spawn point (a unit
deployed by trigger that flies in lands where its fly-in ends). The stage's opaque models stand in for its collision
(the sky and see-through draws are left out); one downward ray on their BVH per point. Until the stage is loaded,
and where nothing of the stage is under a unit (listed under the stage problems), the unit stays at its spawn point.
*Frame* (F, the hierarchy, the inspector, the agent bridge) frames a unit where it stands.

## Stage

The viewport draws the extracted stage pack folder chosen for the chapter's `stage.map` (a folder, not a `.fhm2d`):
the base model and every sub-model at its OBJECT placements, textured; the sky unlit. Without a folder for the map
hash a banner offers *Pick stage folder* or *From map library* (the Scene Editor's map library rows: the stage list
of the EXVS2 workspace and the OB dplcache; the pack is extracted into the library when it is not there yet). The
choice is remembered per map hash (Settings). *Standard* draws with three.js materials; *EXVS2* switches to the
deferred renderer (`src/components/exvs-renderer`). The dashed square is `story lint`'s field limit (±480).

## Preview

*Preview* plays the timeline: units follow the simulation (start units already standing on the stage, units deployed
later dropping onto it), shots fired and explosions flash; camera shots frame a unit where it stands. As in the game, a
unit deployed by trigger stands (actions on it run) 14 frames after its appear request with entry `stand` and 19 with
`flyIn` (measured in game 2026-12-08), and its fly-in and drop go on from there; a `stage.hold` waits for its featured
units to stand and pins every standing unit where it is until the hold ends, so a unit let go in the air is shown held
in the air (a featured unit off the field stops the preview, as it stops the battle). The director's
camera looks through the simulated cut, which only Preview plays: picking *Director camera* starts Preview, and
*Edit* gives the scene camera back. Scrub the Sequencer's ruler or press Space to play; a camera shot's *Preview from
here* (inspector) seeks to the shot's start. A chapter the simulator cannot play shows no cut (the Sequencer says why). With the *Director
camera* the viewport is the director's view (framing, `to` moves, roll, fov, shake) under the battle HUD: clock,
READY / GO, hold, mission board, info bar, warning, line caption on the partner plate, the screen fader and the
sound mix readout. The plates are the game's pictures from the UI-kit parts folder
(`0xF537C45B_battle_message/`); without it they are drawn plain. Voice lines and sound cues play from
`<WAV folder>\<key>.wav` on the voice bus, whose gain follows `sound.mix` of the `voice` bus.

Cutscenes (R22) play as the game's `StoryCutscene` runs them: `cutscene.play` fades the top layer over its lead-in,
then the HUD hides, the cutscene's letterbox bars (none, top, bottom or both) slide in and the cast stands (14 / 19 frames, as any appear); the cutscene's frame
0 follows. Each track runs as its own task at its frame; a `media.movie` stops the cutscene's clock for the movie's
length (the media member's `frames`) and pushes every later track by it. Meanwhile the battle holds (every unit
stands, takes no hits, forced moves wait), its clock stands (`clock: freeze`: time events, timers and the time limit
wait; the HUD clock reads the same before and after) and its trigger tasks pause; triggers matched meanwhile fire
after the end (`cutscene.finished` / `media.finished` reach theirs at once). At the end the picture clears, the cast
leaves, units go back where they stood (`restore`), the HUD comes back and the top layer fades out over `outFrames`
(a cutscene that ends the battle waits for a 30-frame fade). A battle decided while a `battle.decided` trigger plays
a cutscene keeps its result until that cutscene ends (then the frame after); a loss waits `loseDelayFrames` (180
when a `battle.decided` lose trigger exists). Over the HUD the preview draws the media layer: the letterbox, the
picture (from the media folder, with its fade and pan) or a movie block with its time, the top fader, and the line
captions a hidden HUD moves onto the layer. `time.scale` shows as a span (the preview runs at normal speed).
`actor.visible` off hides the unit's dummy over its span (a cutscene track's hide ends with the cutscene).

Combat the simulator cannot produce comes only from the scenario: *Fire* (an event the chapter waits for, at the play
head); no unit goes down by itself (the auto-kill stand-in is gone: user 2026-12-09). To preview a later wave, fire the
`actor.destroyed` of the units before it (it raises `actor.down` too); a seat's `actor.down` and a loss
(`battle.decided` lose) are fired as events of their own. A trigger that waits for a down dealt `by` a given actor
gets its own entry (`actor.destroyed ... by ...`): a plain `actor.destroyed` says nobody dealt it, so it never
matches a `by`. As in the game every unit is invincible while a hold or a
cutscene lasts (the opening's until GO too), so a fired hit (`actor.destroyed`, `actor.hpBelow`, `actor.damaged`,
`actor.down`, a loss) inside one takes effect when it ends; the Scenario track shows the fired events, kept per chapter in this window's local storage (× removes one).

## Files

Open reads every member (`story_editor_open`: text and SHA-256). The folder opened last opens by itself the next
time; it changes only when another folder is opened, and a folder that is gone (or no longer holds `story.json`)
is forgotten, at start or while it is open (the page closes it when nothing is unsaved). Every edit changes the
in-memory tree; *Save* (Ctrl+S) writes only the changed members, 2-space JSON with a final newline, after checking
that each one is still what was read. A file changed on disk in between stops the whole save and lists it:
*Reload from disk* (drop the edits) or *Overwrite*. *Lint* runs `story lint` on the unsaved tree (output in the
Console). *Pack* saves, then packs the tree on disk into the pack output folder (`<key>/`, `<key>_structure.json`,
`0x<pack id>.fhm2d`; `story_editor_pack`, the same as `fhm2d_tool story pack --replace`). Leaving the page with
unsaved changes asks first; the edits stay in the window until it closes.

The open tree is watched (`story_editor_watch`, `story-editor://changed` 300 ms after the last change): a member
file another tool or an agent writes comes into the page by itself, as one undo step (Ctrl+Z, then Save, writes
the page's old text back). The page's own saves come back as the same text and change nothing. A file the page
holds unsaved edits of is kept as it is in the page and reported; the next save asks. A file that is not valid
JSON yet (half written) is reported and taken with the next change.

## Working with an agent

- **Copy for AI** (toolbar) puts the page's context on the clipboard: a `# story-editor-context` header and JSON
  with the source folder, the open chapter's file, the unsaved files, the selection (id, file, JSON pointer,
  position, for a unit where it lands, value), the open cutscene (the one the Sequencer shows, else the selected
  one: its pointer, value and where the preview played it), the media items, the scene camera, the play head (frame,
  READY / GO, battle clock, HUD hidden, cutscene and its frame, media, the shot and captions playing) and the
  chapter's problems. The agent edits the member files; the page takes them (above).
- While the page is open, `window.__storyEditor` offers the same context and a few commands (`context`,
  `openChapter`, `select`, `focus`, `seek`, `play`, `setMode`, `setCameraView`, `view`, `setView`, `save`, `reload`);
  an agent reaches it in a debug build through the app's MCP bridge (127.0.0.1, ports from 11000,
  `webview_execute_js`). It never edits the page's memory: edits go through the files.
- The agent's working guide is the local skill `local-note/skills/story-editor/SKILL.md`.

## Keys

| Key | Action |
|---|---|
| Q / W / E / R | select / move / rotate / scale |
| F | frame the selection |
| Delete | delete the selection |
| Ctrl+D | duplicate the selection |
| Space | play / pause |
| Esc | clear the selection |
| Ctrl+S | save |
| Ctrl+Z, Ctrl+Y (Ctrl+Shift+Z) | undo, redo |

Keys typed into a field stay with the field (Ctrl+S still saves); letter keys do nothing while the right mouse
button flies the camera.

## Settings

Kept in the app settings under `storyEditor`: the story source folder opened last (set by Open only), the pack
output folder, the voice WAV folder, the UI-kit parts folder, the media folder (the cutscenes' pictures and movies,
`E:\XB\mod\800etcetera\movie\story`), and the stage folder per map hash.

## Not yet

Actors are dummies: real unit models (unit id to `character_id_table` to the model pack) are a later step. Movies
show as a block in the preview HUD (the Media dock plays them); scene effects (`effect.play`) show only on the Media
track.
