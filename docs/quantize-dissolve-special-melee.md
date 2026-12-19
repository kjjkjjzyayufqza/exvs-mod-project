# Quantize dissolve on a ported unit (00 QAN[T] mode 2 special melee)

Status: built and seen in game on the XEQ mod (unit 900000009, Legilis
character slot), 2026-12-19. The author's verdict on the result: "this effect
is very cool". Material details are in
[Render modes and numbered material sets](render-mode-material-sets.md#the-dissolve-keys-in-the-metallic-map).
The XEQ workspace (`E:\XB\xeq`, primary) holds the full research log:
`process/20261219/RESEARCH-bc-quantize.md`. A local copy is in
`local-note/xeq/` (local only, refreshed by the workspace's
`tools/mirror_to_tauri.py`).

## What it looks like

During the special melee (lever + B + C), the unit dissolves while it
travels:

1. Particles gather on the chest for a few tenths of a second.
2. The torso turns green and breaks away. The legs, arms, wings and weapon
   follow, out to their tips, with grain at the front.
3. The unit is invisible for the rest of the travel. No particles stay on it.
4. At the arrival, a green dot appears at the centre and grows into a green
   silhouette. The torso turns back to its normal colour first and the wing
   tips last.

This is what 00 QAN[T] (27001001) does in mode 2, its quantum form while
awakened.

## The four parts

### 1. Native controllers

The engine dissolves a model through
`VDK::GAM::CActorMaterialQuantizeController` (vtable `0x141347008`). The
script drives it with `sys_4B(0x14, mode, frames, set)`. Mode 1 fades out,
mode 2 brings the model back, and `set` is the material set it acts on.

Only the character class slot 61 (`+0x1E8`) of 00 QAN[T], QAN[T] Full Saber,
00 Sky and 00 Gundam builds these controllers. On any other character slot
the controller is null, and `sys_4B 0x14` crashes.

EXVS2-POC's `sys_56('QNTZ' 0x514E545A, shell key)` (main DLL,
`MscUnitSyscalls`) builds the controllers on the unit task's holder
(`+0x30D0`) and registers the shell in every material set that has the
uniforms `FadeoutRatio`, `QuantizeRatio` and `changeDirection`. It returns a
mask of those sets. The script calls it once per model before the first
dissolve. A detour on the per-entry update (`sub_14065FE60`) ends a running
transition whose shell is no longer hung, instead of reading freed memory.

### 2. A material set on the quantize shader

The dissolve acts on a material set whose shader is `vsngCharaQuantize`. XEQ
gives every dissolving model (body, rifle, four wing instances) an `_m002`
set: QAN[T]'s mode-2 body material with the unit's own base values and
textures (`build_model` tone `quantize`, `look: base`). While quantized, the
script shows that set on every model with `sys_4B(0x6, shell, 2)`, in and out
of the burst. The set stays until the reform has run.

### 3. The dissolve order lives in the metallic map

The quantize pixel shader keys each texel on its `MetallicMap`:

- G is the vanish key.
- B is the green key.
- `changeDirection` flips both keys on the way back.

A plain grey metallic map makes the whole model switch at one ratio. XEQ's
grey had a median of 0.45 sRGB, which is 0.17 linear.

The XEQ build bakes the keys and keeps R as the metallic value
(`tools/quantize_mask.py`):

- **Order.** Each texel's order is its bind-pose distance from a centre. The
  scene plan's triangles are rasterised in UV space, and gutters are filled
  from the nearest island texel.
- **Per-slot ranges.** Each slot sets the range in `slots.json`
  `quantizeOrder`:
  - body: from the chest, 0.04–0.9;
  - wings: from their root, 0.35–0.92;
  - rifle: from its grip, 0.65–0.92, so it never goes before the arm.
- **Grain.** A grain of ±0.07 breaks the front into particles.
- **Green key.** `B = 2 (G + 0.01 − 0.12)` keeps every texel green before it
  vanishes, and green again when it comes back.
- **Encoding.** The keys are written sRGB-encoded, because the metallic maps
  are BC3 sRGB. The build refuses a non-sRGB metallic format.

### 4. Timing in the script

The native ramp runs `QuantizeRatio = 2p` and `FadeoutRatio = p` over the
dissolve. The reverse runs `v` from 1 to 0 with `QuantizeRatio = v / 0.6`.

| Frame (from the dissolve start) | XEQ | 00 QAN[T] BC |
|---|---|---|
| 0 | `sys_4A(0x11, 0xED30CC3E)` disappear particles, `sys_4B(0x14, 1, 40, 2)` | same project, 20 frames |
| every quantized frame | `sys_4A(0x6, 0)`, `sys_4A(0x4)` (boost trail and dash effect off) | the same plus afterimage off |
| 0–38 | torso, then limbs, then tips vanish | gone in about 4 frames (its map's keys are high and grainy) |
| 60 (arrival) | `sys_4B(0x14, 2, 30, 2)` reform | 5 frames |
| arrival + 5 | `sys_4A(0xB, 0xA)`, `sys_4A(0x10, 0x74399D84, 0xA)` return particles | same |
| interrupt, respawn | `sys_4B(0x14, 2, 0, 2)`: back at once | same |

The dissolve must end before the arrival. If the reform starts while the fade
is still running, the reverse begins mid-ramp and the model pops back in its
normal colour.

## Checking it

- `tools/probe_quantize_look.py` in the XEQ workspace holds the native ramp at
  chosen progress values by writing the controller entries' remaining time,
  duration and state, then grabs a frame of each. It works for any unit with
  controllers. `--single` steps every value inside one press, for moves that
  cannot repeat.
- `tools/probe_quantize.py` logs the entry state changes (0 idle, 1 fading,
  2 gone, 3 coming back).
- Offline: `check_callbacks` (dissolve and reform pairs, every exit path
  restores, no `0x14` without `QNTZ`) and `check_native` (controller and
  detour mocks).

## Evidence

| Claim | Grade | Source |
|---|---|---|
| Controller class, `sys_4B 0x14` modes, holder `+0x30D0`, slot-61 owners | E2 | IDA v27: `sub_14067F620`, `sub_14065FCC0`, `sub_14065FB90`, `sub_14065F7C0`, `sub_1403EC510` |
| Per-texel keys in `MetallicMap` G and B | E2 | DXBC of `vsngcharashaderlist.nushdb` |
| Torso first, limbs last; reform green then normal | E3 | XEQ in-game holds and natural-speed capture, 2026-12-19 14:05 |
| `HalfFloat2_0` is not the key | E3 | in-game hold with a radial `HalfFloat2_0`, 2026-12-19 13:59 |
