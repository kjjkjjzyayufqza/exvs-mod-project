# Conventions and math

## Space

- Engine space is right-handed, +Y up. The unit stands at the origin (feet) and faces +Z, so the
  player's right is **-X**. Specs write `[right, up, forward]`; `rfu_to_engine` maps it to
  `(-right, up, forward)`. Keep this when you take numbers from game data: a param that is a world
  X offset is "left", not "right".
- Plots use `(x, -z, y)`: matplotlib's right-handed Z-up axes without a mirror. `top` shows the
  player's right to the right and forward up; `side` is seen from the player's right (forward to
  the right). 3D views keep true proportions (`set_box_aspect`), so a flat formation looks flat.
- 3D cameras (elevation, azimuth): `chase` (24, 110) behind the player and a little right,
  `ground` (4, 110), `air` (78, 110). The HTML viewer uses the same numbers, plus `top` / `side`
  as orthographic presets.

## Moving unit and enemy

The simulation runs in world space. With `scene.unit_motion` the unit translates (it keeps facing
forward); the skeleton, the facing arrow, anchors, rings, keyframes and static members ride with
it, the views and the HTML camera follow it. A deploy slot with `follow: true` keeps moving with
its reference (an attached part); with `follow: false` it is pinned where the reference was at the
member's launch (a part that is left in the world). Return flights aim at the anchor's current
position. `reach` is measured from where the unit is at each frame.

`body_spin` separates the model from the unit's transform, as the game does: a motion clip can
flip the model, but the unit's position and facing (what projectiles and attached slots follow)
do not roll. So the skeleton, the mounts (anchors), static members and the bone axes turn:
world = unit + pivot + R(t) (local - pivot), with R a right-handed turn about the axis in engine
space. A member launched mid-flip leaves along its turned mount axis, and an anchor-relative slot
(`around: "anchor"`) is placed on the turned model at launch; other slots, rings and keyframes stay
upright. The preview turns the whole idle pose, while a real clip moves each bone, so treat
the posture during a flip as a sketch and the mounts' path as the point.

## Time

- Everything is a pure function of the frame number (60 a second). No randomness: the same spec
  gives the same picture, which is what makes options comparable and lets an in-game capture be
  compared with the preview frame by frame.
- Speeds are units a frame; `stats` also prints units a second (x fps).

## ring_orbit

For member `k` at frame `f`:

```text
angle = radians(turn) * f - k * gap * sign(turn)       gap = 360/count or the fixed spacing
node  = radians(node) + precession * radians(|turn|) * f
dir   = rot_y( (cos angle, -sin angle sin tilt, sin angle cos tilt), node )
pos   = hub + radius * fold(dir)
```

At `node = 0`, `angle = 0` is the player's left; a positive `turn` then runs clockwise seen from
above, a positive `node` turns the circle counter-clockwise. Members trail the leader, so the
ring reads as a chain.

`fold` (with `floor_clearance`): seen from the hub, the circle reaches elevations
`[-|tilt|, |tilt|]`. If `-|tilt|` is below the floor angle `asin((clearance - hub_up) / radius)`,
elevations are mapped linearly onto `[floor, |tilt|]` and the horizontal heading is kept. The top
of the ring is untouched and the lowest point lands exactly on the clearance (the FAUC trio's
`lowest` is 4.0 with clearance 4).

Useful numbers: neighbour chord on a ring `2 r sin(pi / count)`; lap time `360 / |turn|` frames;
speed `radius * radians(|turn|)` a frame (plus the precession share on a tilted ring).

## deploy

Per member: `docked` at its anchor until `launch.start + index * stagger`, then `out` to its slot
(the slot can move: `spin`, or a slot around the enemy), `hold` on it for `hold` frames, with an
optional beam from `beam.start` frames after arrival, then `back` to the anchor (`return`) or
gone (`vanish`, drawn as nothing, ignored by stats).

- `ease`: `pos = leave + (slot - leave) * smoothstep(t)`, `t = frames since leaving / frames`.
- `speed`: straight line, `speed` a frame; snaps onto the slot when the remaining distance is at
  most one step.
- `homing`: move `speed` along the heading, then turn the heading toward the slot by at most
  `turn` degrees (great-circle step). Snaps like `speed`. Turning radius = `speed / radians(turn)`;
  a slot inside that circle is never reached, which is the usual reason a homing design "orbits".
- `curve`: cubic Hermite from the leave point P0 to the slot P1 with tangents
  `m0 = start_dir * start.strength`, `m1 = toward(end) * end.strength`, parameter
  `u = smoothstep(frames since leaving / frames)`:
  `p = (2u³-3u²+1)P0 + (u³-2u²+u)m0 + (3u²-2u³)P1 + (u³-u²)m1`. The first step goes along
  `start_dir`, the last arrives along `toward(end)`, so a part that leaves "the way it faces" and
  must end aimed at the enemy is one curve. Tune the strengths by the printed dip / reach.
- Beam end: `forward` = `length` straight ahead; `enemy` = toward the enemy, capped at its distance;
  `nose` = along the member's nose on the first frame of each beam (its last step, so a part that
  flew straight out of its mount fires along the mount axis), held. A beam pointing down ends where
  it meets the ground (height 0); one that starts under the ground is an error.
- Turning a part about the unit's front-back axis (a side flip) never changes the forward share of
  its nose: a muzzle that leans back on the mount still leans back after any amount of roll. Check
  that before promising a `nose` beam will reach the enemy.
  `aim: "track"` recomputes the direction every frame; `aim: "shot_start"` keeps the direction (and
  length) of the first frame of each beam, so a moving target walks out of it; `aim: "parallel"`
  takes the group's heading: the unit's level heading to the enemy (height ignored) at
  `launch.start`, one direction for every member and every beam, so the lines are exactly parallel
  at each member's own height and pass the enemy at their sideways offset (a fence). Taking it per
  beam would let the lines drift apart while the unit moves; taking the line of sight from the air
  would tilt them down into the ground.
- Beam sweep: with `t` = frames since the beam started, the aimed direction is turned about +Y by
  `yaw * clamp((t - delay + 1) / frames, 0, 1)` toward the player's right (`rot_y` by minus that
  angle). The turn is in the horizontal plane for every member, so parts above and below the unit
  also swing sideways. At distance `D` the beam end moves sideways about `D * radians(yaw / frames)`
  a frame at the start of the turn (faster as the angle grows); compare that with how fast a target
  sidesteps before promising that a sweep "catches" anyone.
- Scatter and rounds: points are thrown uniformly in the box and kept when at least `gap` from every
  kept point (numpy `default_rng(seed + round)`), so a spec always shows the same "random" layout;
  change the seed to see another. Between rounds a member strafes in a straight eased line with
  its nose held (a part that keeps aiming while it repositions). The next round's points go to
  members by a minimum-cost assignment on squared distance (Hungarian method): a nearest-first
  greedy handout leaves the last members with moves across the whole box.
- Return curve with `start.nose`: the nose when the member leaves its slot (the last beam's
  direction, or its last step). `"reverse"` backs away from what it was shooting; ending on
  `axis: "-y"` brings it in along its own body.
- Dock flip: the return move targets `anchor + axis * approach` (moving with the anchor); then the
  'dock' phase slides it from there into the anchor (smoothstep over `frames`). The nose flips over
  the last `lead + frames` frames with `flip_over_top`: first from its direction at the window start
  to the world-up direction perpendicular to it (a pure pitch, zero sideways component), then down
  onto the mount axis. Do not use a direct slerp for this: between nearly opposite vectors it picks
  an almost arbitrary axis and the part visibly turns sideways (the author caught exactly that).
  Check a flip by the sideways component of the nose in the first half (should be 0) and that the
  last nose matches the mount axis.
- Nose / jet: while a beam is on, the member's nose points at the beam end; otherwise it points
  the way it moves (this frame's step, or the last one), and a member that stops without firing
  keeps its last direction. The jet starts `jet.start` behind the member point along the reversed
  nose and is `jet.length` long. Active = out, hold and back phases; docked / home = idle = no jet.
  Whether the real part turns to face its travel direction on the way back is a design choice the
  preview does not decide.

## Stats

`closest` (pairs among groups flagged `closest`, every frame of the window), `lowest`, `highest`
(height above the feet; negative = under the ground), `reach` (horizontal distance), `count`.
Report them in `stats_line`, because the user decides by these numbers: spacing between shields,
ground clearance, how far out the formation goes.

## Where numbers come from

The preview is a design aid (evidence grade E0). Its value is the decision it supports, so each
number in a spec should name its source in the option label or subtitle:

- a value the user chose in conversation ("半径 42"),
- a game data field: resolve the field through the project's param pools and
  `docs/param-evidence-registry.tsv`, never by its name alone (several bulletparam names were
  proven wrong, e.g. turn rate vs speed),
- a model position: use a pose file (below) and reference bones by name; do not copy coordinates
  into the spec by hand.

## Pose files (`skeleton_pose.py`)

`exvs2-json inspect` prints parent-relative bone matrices (row-major, translation in the last row)
and, for a `.nuanmb`, per-frame Transform values plus override flags. `skeleton_pose.py` composes
`world = parent_world @ local` for every bone. With a clip, an animated bone's local matrix is
`T * R * S` from the clip, except each part whose `override_*` flag is set keeps the skeleton's
value (Anim 1.2 held tracks often animate only rotation). Positions and the world directions of
each bone's x / y / z axes are written as `[right, up, forward]` (model space faces +Z like the
engine, so `(x, y, z) -> (-x, y, z)`).

- The bind pose is usually a T-pose: arms out, anything mounted on them far from where it is in
  game. Pose with the clip the unit actually idles in, and name it in the spec subtitle.
- A mount bone's axes tell which way the mounted part points; check the part's own skeleton (for
  example a funnel's `shoot` bone) to learn which axis is its muzzle before using `slots.along`.
- Regenerate the pose file whenever the skeleton, the mounts or the idle clip change.

Once a design is built, compare an in-game capture (`ai-game-test` skill) with the preview at the
same frame; a mismatch is a bug in the implementation or in the preview, and both are worth
knowing before the next build.
