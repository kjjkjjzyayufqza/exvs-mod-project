---
name: mod-trajectory-preview
description: Design and compare how a modded unit's weapons move before building them - funnels, bits, orbiting shields, deploy-and-hold beams, homing shots, formations. Write one spec JSON, get side-by-side option images (behind / top / side / ground / air views with spacing, height and reach numbers) and an interactive HTML player computed from the same numbers. Use when discussing or designing weapon / bit / funnel / shield motion for a mod unit, when the user asks for 轨道图, 轨迹预览, 预览图, 方案对比, 浮游炮/浮游盾怎么飞, or before writing orbit, deploy or beam behaviour into data, MSC or hooks.
---

# Mod trajectory preview

Turn a motion idea into numbers and pictures the user can choose from, before any data, MSC or
hook work. One spec JSON -> `scripts/preview.py` -> PNG comparison sheet + HTML player.
Agent contract: `CLAUDE.md` / `AGENTS.md` (InRepoWork, Over Boost and earlier only).

## 0. Rules

1. **Options, not a verdict.** Draw 2-4 options side by side (`columns: "options"`) with their
   numbers in `stats_line`; the user picks. Write down which option was chosen and why.
2. **Every number has a source.** Name it in the label or subtitle: the user's value, a game data
   field (resolved through the param pools and `docs/param-evidence-registry.tsv`, never by its
   name), or a skeleton position. Illustrative numbers are labelled as such.
3. **Always show the ground and report `lowest`.** A preview that ignored the floor misled the
   FAUC shield design; rings now fold above `floor_clearance`, and other patterns print a negative
   `lowest` when they go underground.
4. **Labels live in the spec.** Chinese text goes in the JSON only; Python stays English.
5. **A preview is E0.** It supports a design decision; it is not evidence of game behaviour. After
   the build, compare an in-game capture (`.cursor/skills/ai-game-test/SKILL.md`) with the same
   frame of the preview.
6. **Where files go.** Templates and tools here are committed. A unit's design notes (rules the
   author gave, options shown, decisions, open questions) go in the unit's docs folder when it
   has one (AGE-2: `docs/msc-research/units/33002001-age-2/phoenix-weapons/`). Its specs, pose
   files and renders go in `local-note/mod-preview/<unit>/` (local only, indexed by
   `local-note/mod-preview/README.md`). Scratch renders go in `tmp/mod-trajectory-preview/`;
   `exvs2-json` inspect outputs go in `tmp/exvs2-json/<task>/`.
7. **Real mounts, real pose.** When the weapon starts from parts on the model, anchor on the mount
   bones of a pose file posed with the unit's idle clip (section 2a), never on guessed points.

## 1. Setup

```powershell
python -m pip install -r .cursor/skills/mod-trajectory-preview/scripts/requirements.txt
```

Python 3.11+, numpy, matplotlib 3.9+. The HTML player needs nothing (no network, no libraries).

## 2. Loop

From the repository root (`$p` = the tool, `$u` = the unit's folder):

```powershell
$p = ".cursor/skills/mod-trajectory-preview/scripts/preview.py"
$u = "local-note/mod-preview/<unit>"
Copy-Item .cursor/skills/mod-trajectory-preview/templates/deploy-beam.spec.json "$u/<topic>.spec.json"
python $p check  "$u/<topic>.spec.json"
python $p stats  "$u/<topic>.spec.json"
python $p render "$u/<topic>.spec.json" -o "$u/<topic>.png"
python $p html   "$u/<topic>.spec.json" -o "$u/<topic>.html"
```

1. Restate the user's idea per weapon: who moves, from where, to where, how fast, how long, what
   it fires, what ends it, and the input / ammo timeline (put it in the option's `events`).
2. Pick the pattern (section 3), copy the closest template, fill numbers, `check`.
3. `stats` first: closest pair, lowest point, reach and top speed already rule options in or out.
4. `render`, look at the PNG yourself (Read the image) before showing it: overlapping labels,
   members off screen, a homing member that never arrives.
5. Show the PNG; offer the HTML for scrubbing frames and free camera.
6. Iterate on the user's answer. Keep each round's spec + PNG, note the decision in the unit's
   `README.md`.

### 2a. Mounts from the model

Find where the parts hang (for MSC-mounted parts: the `sys_4B(0x2, child, parent joint key, ...)`
calls and the parent key's bone in the body's `.jnttbl`), then pose the body with its idle clip:

```powershell
$e = "src-tauri/target/debug/exvs2_json.exe"; $w = "tmp/exvs2-json/<task>"
& $e inspect "<body>.nusktb" --pretty > "$w/skel.json"
& $e inspect "<idle clip>.nuanmb" --pretty > "$w/idle.json"
python .cursor/skills/mod-trajectory-preview/scripts/skeleton_pose.py "$w/skel.json" --anim "$w/idle.json" --frame 0 -o "$u/<body>-idle.pose.json"
```

In the spec: `scene.skeleton` draws the posed body, `anchors: {"pose": ..., "bones": [...]}` puts
members on the mounts, `kind: "static"` shows the mounts a weapon leaves alone, and
`slots: {"around": "anchor", ...}` places each member relative to its own mount.
Worked example: AGE-2 Phoenix main shot (`local-note/mod-preview/age2-phoenix/main-shot.spec.json`).

## 3. Patterns

| kind | for | key numbers |
|---|---|---|
| `ring_orbit` | shields or bits circling the unit; tilted, precessing rings; ring counts | radius, tilt, deg/frame, count, spacing, node, precession, floor_clearance |
| `deploy` | funnels leaving mounts, holding a slot (near the unit or the enemy), beaming, returning or vanishing; spinning slot rings; homing launches | anchors, slots (points / ring + spin / own anchor), launch stagger, move model (ease / speed / homing), hold, after_hold, beam (aim, repeated shots, sweep, fixed direction, ground blast), scatter + rounds (re-positioning bombardment), tail jet; with `body_spin` the mounts turn with a flipping model |
| `keyframes` | any hand-authored path the other two cannot express | `[frame, point]` keys, linear / ease / spline |
| `static` | mounted or parked members that do not move in this weapon | anchors |

Full schema: `references/spec-format.md`. Coordinates, view cameras, the exact formulas and the
stats: `references/conventions.md`.

Templates (`templates/`):

- `orbit-rings.spec.json` - the Full Armor Unicorn mod standby-shield trio (36) against a
  six-ring layout (128), shared scale.
- `deploy-beam.spec.json` - 7 arm-mounted bits: fan beside the unit / ring around the enemy /
  homing launch to above the enemy, with beams.
- `keyframes.spec.json` - hand-authored mirrored loops, laid out as a timeline
  (`columns: "frames"`).
- `viewer.html` - the HTML player; `preview.py html` fills it, do not edit generated copies.

## 4. Reading the output

- Header per column: the option label, then `stats_line`. Black pole + arrow = the unit and its
  facing; red pole = the enemy (shown when an option uses it). Colored dots = members at the
  snapshot frame, short arrows = their next step x `arrow_scale`, thick translucent lines = beams.
- `extent: "shared"` keeps one scale across options (compare sizes); `"auto"` fits each column
  (compare shapes). A fixed number pins the view.
- Console `stats`: per group the fastest step a frame and a second, lowest point and reach.
- HTML start state from the URL hash, to point the user at a moment:
  `main-shot.html#frame=40&option=B&view=top&pause` (`view`: chase / ground / air / top / side).

## 5. Extending

Add a pattern only when a real design needs it: a dataclass in `trajlib/model.py`, its parser in
`trajlib/spec.py`, a `Track` builder in `trajlib/patterns.py`, a row in both references, a template
that uses it, and one `render` + `html` run of every template. A new required key means adding it
(usually as `null`) to every existing spec; then regenerate the existing HTML and compare the
embedded data with the old pages, which must be identical. Keep validation strict (unknown or
missing keys are errors) and keep every pattern a pure function of the frame (random layouts use
a seed).
