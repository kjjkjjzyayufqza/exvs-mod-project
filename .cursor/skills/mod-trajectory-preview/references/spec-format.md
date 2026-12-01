# Spec format

One JSON file describes one question: the scene, how the figure is laid out, and one or more
options to compare. `python preview.py check <spec>` validates it. Every key below is required
(no hidden defaults); an unknown key is an error. Start from a template in `../templates/`.

Units: points are `[right, up, forward]` in game units, relative to the unit's feet, unit facing
forward. Angles are degrees. Time is frames (`scene.fps`, 60 for EXVS2). Text is free (Chinese is
fine); Python code never holds user-facing words.

## Top level

| key | type | meaning |
|---|---|---|
| `title` | string | figure / page title |
| `subtitle` | string | second heading line; `""` for none |
| `scene` | object | below |
| `figure` | object | below |
| `options` | object | option key -> option; key order = column order |

## scene

| key | type | meaning |
|---|---|---|
| `fps` | int | frames a second (60) |
| `unit_height` | number | height of the black unit marker |
| `facing_height`, `facing_length` | number | where the black facing arrow starts and how long it is |
| `enemy` | point or `null` | enemy position, always drawn when set (inside the view box); needed by `around: "enemy"` and `beam.target: "enemy"`; `extent: "auto"` only grows to include it for options that use it |
| `skeleton` | `{"pose": file, "skip": regex or null}` or `null` | draw the unit as its posed skeleton (bone-to-parent lines) instead of a pole; bones whose name matches `skip` are left out (e.g. `"^(ATH_\|PHX_)"` for helpers and mounts) |

| `unit_motion` | motion or `null` | the unit's offset from its start over time; it keeps facing forward. The skeleton, anchors, rings, keyframes and static members ride with it |
| `body_spin` | spin or `null` | the model turning inside the unit's transform (a flip or roll in a motion clip); below |
| `enemy_motion` | motion or `null` | the enemy's offset from `enemy` over time (needs `enemy`) |

A motion is `{"interp": "linear" | "ease" | "spline" | "monotone", "keys": [[frame, point], ...]}`
(increasing frames; before the first / after the last key it waits). Use them to show what follows
what, and what an aim rule does when the target moves. For a jump or a landing use `monotone`: it
carries the speed through the keys like `spline` but never overshoots between them, so a path whose
key sits on the ground does not dip under it (`spline` does).

A spin is `{"axis": point, "pivot": point, "interp": ..., "keys": [[frame, degrees], ...]}`: the model
turns about `axis` (a direction, [right, up, forward]) through `pivot` (from the feet) by the keyed
angle; + = clockwise looking along the axis, so about `[0, 0, 1]` a positive angle tips the head to
the player's right and `-360` is one full side flip to the left. It turns the skeleton and
everything on the model: anchors (docked members), static members and the bone axes used by
`start.axis`, `end.axis` and `dock_flip`. It does not turn slots, rings, keyframes or the facing
arrow: those hang off the unit's transform, as projectiles do in game.

Each option can replace these three with its own (`option.movement`), e.g. a left and a right
version of a move in one page.

`pose` files are `skeleton_pose.py` outputs, given relative to the spec file's folder.

## figure

| key | type | meaning |
|---|---|---|
| `columns` | `"options"` or `"frames"` | one column per option (at `frames[0]`), or one column per frame of `option` |
| `views` | list | rows, any of `chase` (behind the player), `ground` (camera at the floor), `air` (from above at an angle), `top` (flat, forward up), `side` (flat, from the player's right) |
| `frames` | list of int | snapshot frames; exactly one with `columns: "options"`; each at most `stat_frames - 2` |
| `option` | string or `null` | the option drawn with `columns: "frames"`; `null` with `"options"` |
| `trail` | int | frames of trail behind each member (0 = none) |
| `stat_frames` | int | simulated window; stats and the HTML timeline cover frames `0 .. stat_frames-1` |
| `arrow_scale` | number | velocity arrow = one-frame step x this (0 = no arrows) |
| `extent` | `"auto"`, `"shared"` or number | half width of the view box: fit each column, one fit for all columns (same scale, use it to compare sizes), or fixed |
| `panel_inches`, `dpi` | number, int | size of one panel |
| `column_title` | format string | top-row header per column |
| `view_titles` | object | one format string per listed view |
| `stats_line` | format string | printed under the header; `""` for none |

Format strings use Python `str.format` over: `label`, `key`, `frame`, `seconds` (of that snapshot),
and the option's stats `closest`, `lowest`, `highest`, `reach`, `count`, `stat_frames`,
`stat_seconds`. `closest` exists only when two or more members have `"closest": true`; using it
otherwise is an error, not a blank.

## option

`{"label": string, "movement": null | {"unit_motion": ..., "body_spin": ..., "enemy_motion": ...},
"events": [[frame, text], ...], "groups": [group, ...]}`. `movement: null` uses the scene's three;
an object gives this option its own (all three keys, same formats as in `scene`). `events` is a timeline
of notes in frame order inside the window (button presses, ammo, phase changes); the HTML player lists
them, highlights the latest one and jumps there on click. Use `[]` for none.

Every group has `kind`, `name` (legend text), `color` (CSS color) and `closest` (bool: include its
members in the closest-pair stat).

### Anchors (deploy and static)

Exactly one of:

- `{"points": [point x count]}`
- `{"line": {"from": point, "to": point}}` - count points evenly on the segment
- `{"pose": file, "bones": [name x count]}` - bone positions from a pose file; also gives each anchor
  its bone axes, which `slots.along` needs. Prefer this whenever the unit has real mount bones.
- `{"path": file, "bones": [name x count]}` - bones of a `bone_path.py` file: the mounts move with
  the body's clip on every frame (their axes too, for `start` / `end` / `dock_flip` axes). The file
  must cover `stat_frames`. Anchor-relative slots (`around: "anchor"`) are refused with these.

### kind `static`

`{"kind": "static", ..., "count": n, "anchors": {...}}` - members that never move (mounted or parked
units the weapon leaves alone). Drawn as dots; they count in stats.

### kind `ring_orbit`

Members on a circle around `hub`, the circle tilted and optionally precessing.

| key | type | meaning |
|---|---|---|
| `hub` | point | circle center |
| `radius` | number | > 0 |
| `tilt` | number | degrees, -90..90; 0 = flat |
| `turn` | number | degrees a frame along the circle; the sign is the direction (+ = clockwise seen from above on a flat ring) |
| `count` | int | members |
| `spacing` | `"even"` or number | gap between members: 360/count, or a fixed degree gap |
| `node` | number | degrees; turns the tilted circle about the vertical (+ = counter-clockwise from above) |
| `precession` | number | the node turns `precession x abs(turn)` degrees a frame; the sign picks the direction; 0 = fixed. On a flat ring it only shifts the phase |
| `floor_clearance` | number or `null` | lowest allowed height: the low part of the ring folds up along its sphere (see conventions.md). A ring entirely below it is an error |

### kind `deploy`

Members leave anchors, fly to slots, hold, optionally beam, then return or vanish.

| key | type | meaning |
|---|---|---|
| `count` | int | members |
| `anchors` | see "Anchors" | where each member sits before launch (relative to the unit) |
| `slots` | object | `around`: `"unit"`, `"enemy"` or `"start"` (fixed in the world, relative to where the unit stood at frame 0; `follow` must be `false`; use it when members launched over several frames must still land on one exact shape, e.g. a straight line), then one of `points: [point x count]`, `ring`, or `scatter: {"center": point, "width": w, "depth": d, "gap": g, "seed": n}` (random points on the level of `center`, inside a w (left-right) x d (forward) box, at least g apart, the same for the same seed, handed out left to right in member order; a box too small for the members is an error); or `around: "anchor"` (each member's slot is relative to **its own** anchor), then either `offset: point` (same unit-frame offset for all) or `along: {"axis": "x"\|"y"\|"z"\|"-x"\|"-y"\|"-z", "distance": d}` (along that bone axis, pose anchors only); anchor-relative slots are points on the model, so with `body_spin` they are placed on the turned model (a part flung out mid-flip goes the way its mount points at that moment). Always `follow`: `true` = the slot keeps moving with what it is around (attached to the unit / chasing the enemy); `false` = it is placed where that was at the member's launch and stays there in the world. Or `path: {"file": bone_path file, "bones": [name x count]}` (with `around: "unit"`, `follow: true`): each member's slot follows its bone on every frame, e.g. another model's funnel choreography. Or `cloud: {"center": point, "radius_min": r1, "radius_max": r2, "gap": g, "front_gap": deg, "floor": h, "seed": n}` (with `around: "unit"`): random points in the shell r1..r2 around `center`, at least g apart, none within `front_gap` degrees of straight ahead (90 = back half only), none below height h, the same for the same seed; handed to the members so the flights from their anchors (at `launch.start`) are as short as possible together. Or `tour: {"center": point, "radius": [r1, r2], "tilt": deg, "height": h, "floor": f, "lap": [n1, n2], "sync": bool, "back": {"behind": b, "out": o, "away": n, "turn": n, "insert": d, "insert_frames": n, "gap": g, "together": bool, "wait": "behind"/"orbit"}, "formation": {"center": point, "width": w, "height": h, "exponent": e, "start_angle": deg, "offset": f}, "seed": n}` (with `around: "unit"`, `follow: true`; the flight out needs a fixed length): each member, once it arrives, flies one lap of its own circle around `center` (radius in r1..r2, plane leaning up to `tilt` from level toward a random side, centre moved up or down up to h, random way round, n1..n2 frames; circles dipping below f are drawn again), starting where the circle passes nearest its mount; with `sync` true every lap is stretched to end on the frame the latest one ends, so all come back at once. Then it comes back to its place on the formation (a superellipse of w x h in the vertical plane facing forward, exponent 2 = ellipse, larger = squarer, members spaced evenly along it, the first `offset` (0 .. <1) of a spacing past `start_angle`, 90 = top; the places run clockwise as seen from in front of the unit): it flies on past the place to a point b behind it and o further out from the formation's centre (kept above f) in `away` frames, turns round there in `turn` frames to rest nose forward at a point d behind the place, waits for its turn, and slides straight forward into it in `insert_frames` frames (eased in and out). Places are filled in formation order: the member back first takes the first place, and each slide starts at least g frames after the one before; with `together` true the first slide waits until every member is back, so the places fill in one quick sweep. That is `wait: "behind"`. With `wait: "orbit"` (`together` false) nobody waits behind the formation: the members keep circling after their first lap, each place in formation order (g frames apart) is taken by the member that has done its first lap and is nearest the place's turning point when it has to leave, and it turns and slides on into the place without stopping (eased out); the others keep circling |
| `slots.ring` | object | `center` (point, relative to `around`), `radius`, `plane` (`"horizontal"`: 0 deg = forward, 90 = right; `"facing"`: a clock face the player sees, 0 = up, 90 = right), `arc` `[from, to]` degrees (span >= 360 = closed ring), `spin` (degrees a frame) |
| `launch` | object | `start` frame, `stagger` frames between members |
| `move` | object | flight out. `{"model": "ease", "frames": n}` (straight, smooth, arrives exactly n frames after leaving), `{"model": "speed", "speed": s}` (straight, s a frame), `{"model": "homing", "speed": s, "turn": deg, "launch_dir": point}` (moves, then turns at most deg a frame toward the slot; turning radius = s / radians(deg)), `{"model": "curve", "frames": n, "start": {one of "axis": "y"/"-y"/... (pose anchors), "dir": point, "nose": "ahead"/"reverse" (return flights only: the way the member points when it leaves); "strength": a}, "end": {one of "dir": point (fixed direction, e.g. the way a fixed-direction beam will fire), "toward": "enemy"/"heading"/"forward"/"slot" (`heading` = the group's heading: the unit's level heading to the enemy at `launch.start`; end on it before a `parallel` beam so the part does not snap when it fires; `slot` = the way the slot itself moves when the member arrives, flights out only, so a member joins a moving slot such as a tour lap without a kink), "axis": "-y"/... (pose anchors, e.g. slide back into the mount along the part's own body); "strength": b}}` (leaves the way `start` points, arrives in n frames moving along `end`; bigger strengths swing wider, a start pointing away from the target dips and loops back) |
| `hold` | int or `null` | frames on the slot after arriving; `null` = stays forever. Beam time plus any dwell after it (e.g. 132 beam + 18 still = 150) |
| `after_hold` | `"return"`, `"vanish"` or `null` | required with a number `hold`; must be `null` with `hold: null` |
| `return_move` | object or `null` | flight back to the anchor (its current position), required exactly when `after_hold` is `"return"`; any model. A typical curve back: `start: {"nose": "reverse"}`, `end: {"axis": "-y"}` |
| `beam` | object or `null` | `start` (frames after arriving), `frames` (one beam), `target` (`"enemy"`, `"forward"`, `"nose"` or a direction `[right, up, forward]` fixed in the unit's frame, e.g. `[0, -0.7, 1]` = forward and 35 degrees down; `forward` gives parallel lines along the unit's facing, e.g. a beam wall; `nose` fires the way the member itself points when the beam starts, e.g. a part that shoots along its own muzzle), `length` (capped at the enemy distance for `enemy`; any beam pointing down stops at the ground), `shots` (beams fired one after another) and `every` (frames from one beam start to the next, at least `frames`; `null` when `shots` is 1), `aim` (`"track"`: follows the enemy every frame; `"shot_start"`: direction locked when each beam starts; `"parallel"`: the group's heading (the unit's level heading to the enemy at `launch.start`), the same for every member, so members spread around fire level parallel lines toward the enemy (a barrier) instead of meeting at it; `null` for `forward` and `nose`), `sweep` (`null`, or `{"delay": d, "frames": n, "yaw": deg}`: inside each beam the direction turns about the vertical, not for the first `d` frames, then steadily over the next `n` frames to `deg` degrees (+ = toward the player's right; reached on the last of those frames), then held; `d + n` at most `frames`. A fan that opens outward is one group per side with opposite signs); the last beam must end inside `hold` |
| `rounds` | object or `null` | `{"count": n, "frames": f, "advance": point, "scale": s}` (scatter slots and a number `hold` only): after each hold the members strafe for f frames, keeping their nose, to a fresh scatter (seed + round number) whose centre moves by `advance` and whose box and gap are scaled by `s` each round; from the second round on the points are handed out so the moves are as short as possible (minimum sum of squared distances). `count` includes the first round; the beam clock restarts every round |
| `beam.blast` | number or `null` | radius of the explosion drawn where a beam meets the ground (its end at height 0), e.g. a ground-hit explosion projectile |
| `jet` | object or `null` | tail jet drawn whenever the member is not idle (flying out, holding, flying back, docking; off while docked at its anchor): `start` = how far behind the member point the tail bone is, `length` of the flame, `body` = draw the part from its tail to this far ahead along its nose (0 = no body), so its orientation is visible |
| `dock_flip` | object or `null` | a part that leaves nose first has to come back tail first: `{"frames": n, "lead": k, "approach": d, "axis": "y"}` (pose anchors) makes the flight back end `d` out from the mount along that axis, then the part slides straight in over `n` frames. Its nose flips to that axis over the last `k + n` frames (starting `k` frames before the slide, `k` shorter than the flight back) as a forward somersault: nose up over the top, then down onto the axis, never sideways. Needs `after_hold: "return"`; the whole return takes `return_move` frames + `n` |

A homing member whose slot is inside its turning circle circles it forever; the preview shows
that honestly (it never arrives, so it never holds or beams).

### kind `keyframes`

| key | type | meaning |
|---|---|---|
| `interp` | `"linear"`, `"ease"`, `"spline"` or `"monotone"` | straight at constant speed / straight, slowing at every key / curve through every key (Catmull-Rom) / curve through every key without overshoot, starting and ending at rest |
| `members` | list | each `{"keys": [[frame, point], ...]}` with increasing frames; before the first and after the last key the member waits |

## Commands

```text
python preview.py check  <spec.json>
python preview.py stats  <spec.json>
python preview.py render <spec.json> -o <out.png>
python preview.py html   <spec.json> -o <out.html>
python preview.py stage  <stage.json> -o <out.html>
python skeleton_pose.py <skel.inspect.json> [--anim <clip.inspect.json> --frame N] -o <unit>.pose.json
python bone_path.py <skel.inspect.json> --anim <clip.inspect.json> --bones A,B --frames N [--start S] [--hold | --end E] [--origin r,u,f] -o <name>.path.json
```

`stage` reads a stage spec (schema in the docstring of `trajlib/stage.py`): options of a trajectory
spec drawn on the unit's skinned meshes playing its clip, members as their own mesh, through a game
camera clip, in a WebGL page.

`stats` prints, per option and group: members, closest pair, lowest / highest height, horizontal
reach and the fastest one-frame step (also per second). Exit code 2 = spec error; 3 = the spec is valid but the motion cannot do what it asks (a beam starting under the ground, a nose beam or nose return from a member that never flew), with the group, member and frame.
