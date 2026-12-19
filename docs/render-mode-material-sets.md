# Render modes and numbered material sets (OB v27)

Status: the engine path below was read in OB v27 (`vsac27_Release.exe`, image
base `0x140000000`, IDA). What shipped units do with it was read from OB packs
and unit scripts. The fix in the case study and the 00-style burst look were
confirmed in game by the author on 2026-12-15. Each claim carries the MSC
research grade: E1 source-pinned, E2 cross-source (exe and data agree), E3 seen
in game.

Related: [Character NUMATB profiles and custom parameters](numatb-character-material-params.md)
(what the sets contain and how the loader fills them) and the
[projectile class catalog](projectile-class-research/README.md).

## Summary

- Every drawn model instance (shell) has a **render mode**: the index of the
  material set it draws with. Mode 0 is the base Nust set. Modes 1 and 2 are
  the extra Nust sets packed after it. (E2)
- The unit's script sets the mode of the unit's own shells with
  `sys_4B(0x6, <shell id>, <mode>)`. Projectile classes set the mode of the
  shells they draw. (E2)
- **A mode whose set the model lacks draws nothing.** The model vanishes. The
  engine does not fall back to the base set. (E3)
- 46 projectile classes set their drawn shell to mode 1 every frame while the
  owner is awakened, and back to 0 otherwise. A unit that inherits one of them
  must give every model that class draws a mode-1 set. (E2, E3 for Zabanya's
  `Funnel_Fly`)
- OB uses mode 1 for the Trans-am red set (00 Gundam and QAN[T] at burst).
  QAN[T] uses mode 2 for its quantum cyan-green set. (E2, red E3 on a port)

## Case study: launched wings vanished at burst

Unit: the author's XEQ mod, unit 900000009, on Legilis' character slot. Its
side and front sub wings are launched by Zabanya's `Funnel_Fly` class
(`CUnitTaskAutomata_027GN00AW_005ZABNYA_001_Funnel_Fly`, class id 270050101).
One wing model folder carries the four hung wing shells (0x17912C84,
0xC3D0135B, 0x5AD942E1, 0x8E987D3E). A launched wing draws a type-2 SHL record
on the same folder (0x93530BB4).

**Symptom (E3).** When the player awakened, the wings already in flight
disappeared. Hiding the docked copies of launched wings on the backpack is
normal behaviour.

**Diagnosis (E3).** A debug build logged each launched wing's draw object at
the burst frame, 2 frames later and 30 frames later. The only field that
changed was `+208`. It was 0 at the burst frame and 1 from two frames later
on, for all four flying wings. The hung instances on the unit stayed at 0.

**Cause (E2).** `+208` is the material set index of the draw object (see
[The draw object](#the-draw-object)). `Funnel_Fly` sets it to 1 every frame
while the owner is awakened
([Projectile classes that follow the owner's awakening](#projectile-classes-that-follow-the-owners-awakening)).
Zabanya's own models, bits included, each ship one extra Nust set. This was
checked in the VS2 extraction; the OB pack was not re-extracted for it. The
XEQ wing model had only the base pair, so mode 1 selected an empty slot and
nothing was drawn.

**Fix (E3).** Every model that a projectile class draws now carries
`<model>_m001__nust__.numatb` and `<model>_m002__nust__.numatb`. At first they
were copies of the base set, which fixed the vanishing. Later the wing, body
and rifle sets became the 00-style Trans-am red (mode 1) and quantum
cyan-green (mode 2) sets described below. The launched wings then glow red
with the body during burst. The author confirmed both in game on
2026-12-15.

**Ruled out first (each tested or read, none changed the result):**

| Hypothesis | Why it was not the cause |
|---|---|
| The launched wing draws the hung shell id itself | Changing it to a separate type-2 draw record (Sazabi's layout, `0xF7C38735` on `wep_szfunnel00`) did not stop the vanishing. The change was kept because it matches the shipped layout. |
| characterparam ORDER row swap at burst (`sys_1(0x60008, …)`) | Its handler `sub_140694730` → `sub_1405E96A0` rewrites every model instance of the unit. It was removed for that reason, and the vanishing persisted. |
| Burst arms swaps (`sys_4F(0xB, …)`) | `CArmsParamManager_BindSlot` touches arms slots 1 and 2 only; the wings fire from slot 5. |
| `sys_4C` at burst | Writes the unit's sound block (unit `+10728`). |
| Afterimage controller (`CEfxZanzouController`) | Reads the skeletons of the shells it is bound to; it does not hide shells. |
| `sys_1(0xB0004, 1, 2)` from the common burst code | Writes the unit's script value array (`+0x130`), read back only by `sys_0`. |
| Unit hide / show task slots 34 / 35 | Called at task creation and unit death only. |
| Different funnel class internals | Zabanya's and Strike Freedom's funnel classes differ in OnInit (a joint lookup), param block size, action manager and slot 87 (joint 1 of each new shell scaled 0.8). None of these runs at burst. |

The lesson: when a model disappears in one game state, dump its draw object
in that state before reading scripts. The render-mode field explained the case
in one test.

## Engine path

### The draw object

`VDK::ENG::CDrawModelBase` constructor `sub_1402F3A30` (E2):

| Offset | Content |
|---|---|
| `+48` | Five 32-byte material container slots (`eh vector constructor iterator(a1 + 48, 32, 5, …)`). Slot 0 is the base Nust set; slots 1 and up are the extra sets. [Character NUMATB profiles](numatb-character-material-params.md#how-the-game-applies-a-set) covers how they are filled. |
| `+208` | Render mode, `0` at construction. It selects the container slot the model draws with. |

### The setter

`sub_140613DD0(shell, mode)` (E2) resolves the shell's draw object through the
handle at `shell + 88` and the pool `qword_14241E880`, then writes `mode` to
draw object `+208`. It has more than 100 callers. MSC and the classes in the
next sections are the ones mapped here.

### MSC `sys_4B(0x6, shell id, mode)`

The `sys_4B` handler is `sub_14067F620`. It switches on the first argument
(E2):

- `case 0`: `sys_4B(0, model id)` swaps the unit's body model.
- `case 6`: looks the shell up by id (`sub_14035D8D0`, then `sub_14067F070`)
  and calls `sub_140613DD0(shell, arg2)`.

So `sys_4B(0x6, <shell id>, <mode>)` sets one shell's render mode. The shell
id is the SHL record id (for example the body's shell id held in `global20`).
The call acts on the unit's own shells. A projectile's drawn shell is driven
by its class and overwritten by it every frame.

### Projectile classes that follow the owner's awakening

`sub_140EC6230(drawer, shell)` (E2):

```text
state = *(sub_14066E000(*(drawer + 10704)) + 11888)   // owner's state block
mode  = (*(BYTE *)(state + 26) != 0 || *(DWORD *)(state + 12) in {2, 3}) ? 1 : 0
sub_140613DD0(shell, mode)
```

The condition is true while the owner is awakened. The case-study dump shows
the switch two frames after the burst starts (E3). Classes call it every frame
from vtable slot 12 (`sub_140E24650` and siblings), and some also call it from
slot 2. Mapping every caller's vtable through
`projectile-class-research/projectile-classes.json` gives these 46 classes
(E2):

| Family | Class ids |
|---|---|
| Cherudim (014gndm00_004cherdm) | 140040101 FunnelFly, 140040102 FunnelShot, 140040103 FunnelSelfDefense, 140040104 FunnelMateDefense, 140040106 FunnelAssault, 140040109 FunnelAttachAssault |
| Reborns (014gndm00_007rebons) | 140070101 FinFang_Large, 140070102 FinFangSmall, 140070104 EggnerWhip |
| Raphael (027gn00aw_002raphel) | 270020101 AssistSeravee2, 270020102 FunnelFly, 270020103 ClawPunch |
| Quanta Full Saber (027gn00aw_004quntfs) | 270040101 FunnelSheild, 270040105 AttachChangeEnd |
| Zabanya (027gn00aw_005zabnya) | 270050101 Funnel_Fly, 270050102 FunnelTukimatoi, 270050103 FunnelSelfdefense, 270050104 FunnelMateDefense, 270050105 TransparentShooter, 270050106 FunnelAttachChangeAutomata, 270050107 AttachChangeDocking_Rifle, 270050108 AttachChangeDocking_Holster, 270050109 AttachChangeEnd, 270050111 AttachChangeDockingSummonWinlose, 270050112 AttachChangeDockingWinlose, 270050113 FunnelTukimatoiWinlose |
| Hot Scramble (052bldtry_001hotscr) | 520010101 FunnelFly, 520010102 FunnelNet, 520010103 FunnelHissatsu, 520010104 FunnelAttachChange, 520010105 FunnelStayShot |
| Next Gen (059nextgn_001nextge, `_001` and `_002`) | 590010104 / 590010204 FunnelFly, 590010105 / 590010205 FunnelDiffusionFly, 590010113 / 590010213 FunnelFlySword |
| Next Gen assists (059nextgn_002nextgx, `_001` and `_002`) | 590020101 / 590020201 AssistGmRushShot, 590020102 / 590020202 AssistGatlingMissileShot, 590020105 / 590020205 AssistBeamShot, 590020111 / 590020211 AssistRushGrap |
| Cherudim assist (514gndm00_004cherdm) | 845072805 FunnelFly |

A row of any of these classes draws its model in mode 1 during the owner's
burst, whatever unit fires it.

## Which packed file is which mode

The loader takes the base pair and the extra Nust blobs of a model group. The
structure item's `unk3` is the set's variant: the base pair is `unk3 = 1`, and
an extra blob with `unk3 = 1 + n` is mode `n` (E2, E3 on the port).

The `_mNNN` names that the extractor gives shipped packs follow the order of
the blobs in the group, not `unk3`. Read `unk3` before assigning a mode.
QAN[T]'s body is an example (E2):

| Unpacked file | `unk3` | Mode | Content |
|---|---:|---:|---|
| `027gn00aw_001quanta_001_body_normal_m002__nust__.numatb` | 2 | 1 | Trans-am red |
| `027gn00aw_001quanta_001_body_normal_m001__nust__.numatb` | 3 | 2 | Quantum cyan-green |

When TAURI builds a unit model pack, the source folder's numbered variants
`<model>_mNNN__nust__.numatb` (m001 upward, no gaps) are packed with
`unk3 = 1 + NNN`, so in a source folder `_m001` is mode 1 and `_m002` is
mode 2 (`numbered_nust_variants` and `SourceModel::material_files` in
`src-tauri/src/format/unit_model_models.rs`). Every set must repeat the
material labels of the base set (see the NUMATB note).

## What OB units do with modes 1 and 2

### 00 Gundam (`014gndm00_002oogndm_001`)

Every model has one extra set: mode 1, Trans-am red (E2). In the script (E1):

- `func_1146` runs every frame. On the first awakened frame
  (`global23 != 0`, `global794 == 1`) it calls `func_1144`.
- `func_1144`: when not already in that state (`global143 == 0`) it plays the
  common GN particle burst `0xDC4314CD`
  (`eff_000common_000common_001_purge_001`) on the body with
  `sys_4A(0, 0xDC4314CD, global20, 0x4, 0xA, 0x8)` and then sets flag bits 0x38
  on that slot with `sys_4A(0x2, 0xA, 0x8, 0x38)` (sys_4A mode 2 ORs its last
  argument into the slot entry's flags, sub_14067E060 case 2; it does not end
  the effect, mode 1 does). It then calls
  `func_1128` → `func_1138(1)`, which issues `sys_4B(0x6, …, 1)` on `global20`
  and the weapon shells. It also turns the afterimage on (`sys_4A(0x12)`).
- `func_1145` at burst end: the same purge when `global159 == 0`,
  `global785 == 0` and `sys_0(0x400000)` is 0 or 4. Then `func_1129` →
  `func_1138(0)`, and afterimage off (`sys_4A(0x13)`).

### QAN[T] (`027gn00aw_001quanta_001`)

Body and weapon models have mode 1 = Trans-am red and mode 2 = quantum
cyan-green (E2). In the script (E1):

- `func_1064` runs every frame. On the first awakened frame, `func_1065` calls
  `func_1077(2)` in the quantum form (`global143 == 1`). Otherwise it calls
  `func_1077(1)` and turns the afterimage on. `func_1077` issues
  `sys_4B(0x6, …)` on the body, four weapon shells and, outside the quantum
  form, seven more.
- `func_1066` at burst end: `func_1077(0)` and afterimage off.
- `func_1079` enters the quantum form: `sys_4B(0, 0xFAECE6D6)` swaps the body
  model, `global143 = 1`, and the mode becomes 2 when awakened, else 0.

### The two tone materials

Both are `vsngCharaQuantize` entries. Uniform names are those in
[Character NUMATB profiles](numatb-character-material-params.md#from-a-numatb-value-to-a-shader-uniform).
The values are from QAN[T]'s body pbr1 material. 00 Gundam's mode-1 pbr
material has the same red values. (E2)

| Parameter | Uniform | Mode 1 red | Mode 2 cyan-green |
|---|---|---|---|
| `CustomColor1` | `GBufferEmissiveColorMultiply` | `1, 0, 0, 1` | `0.0111, 0.6941, 0.6121, 1` |
| `CustomVector0` | `RimlightColor` | `50, 0, 0, 2` | `0.5, 10, 4, 0.6` |
| `CustomFloat5` | `RimlightPower` | `6` | `2` |
| `CustomFloat1` / `CustomFloat2` | `FresnelPower` / `ReflectionScale` | `3` / `2` | `0.5` / `0.5` |
| `EmissiveScale` | (legacy name) | `15` | `10` |
| `CustomColor3` (id 175) | not in the dictionary | `0.0697, 1, 0.4535, 1` | same |
| `EmissiveMap` | | body-wide red map | body-wide cyan-green map |

The body-wide colour comes from the emissive map, not from the parameters
alone. Each tone has its own map, and it covers the whole UV layout: 100% of
the texels are above 0.1. It is the base colour recoloured. White panels turn
pink-red and blue panels dark red. On the cyan map, brightness is kept and the
hue becomes teal. Mean RGB (E2):

| Map | Mean RGB |
|---|---|
| QAN[T] `pbr1_emissive` (mode 1) | `0.442, 0.020, 0.072` |
| 00 Gundam `pbr1_emissive` (mode 1) | `0.406, 0.025, 0.052` |
| QAN[T] `pbr1_3rd_emissive` (mode 2) | `0.026, 0.290, 0.232` |

### The dissolve keys in the metallic map

The native dissolve (`sys_4B 0x14`, `CActorMaterialQuantizeController`) only
drives three uniforms. Where each texel goes is in the material's
`MetallicMap`. The GBuffer quantize pixel shader in
`005renderinfo/shader/chara/vsngcharashaderlist.nushdb` (DXBC at `0x177A8`,
read with `D3DDisassemble`) does this (E2):

- `m = MetallicMap.Sample(uv0)`. `m.r` stays the metallic value.
- Vanish key `k = m.g + 0.01`, or `1 - k` while `changeDirection` is set.
  The texel is discarded once `FadeoutRatio >= k`. The pre-pass
  (`vsngPreZFadeout`) discards on the same `m.g + 0.01`.
- Green key `q = m.b`, or `1 - q` while `changeDirection` is set. The
  emissive becomes `QuantizeEmissionColor` once `QuantizeRatio >= q`.

The forward ramp is `QuantizeRatio = 2p`, `FadeoutRatio = p`. The reverse
sets `changeDirection` and runs `v` from 1 to 0 with `QuantizeRatio = v / 0.6`,
so the same keys bring the model back in the same order, each texel green
before it turns normal. QAN[T]'s map holds a hand-made order in G and B: per
UV island levels, a texel grain, and bright panel edges that go last. The
basic shaders read only `m.r`, or `m.g` in their fade variants. Metallic maps
in the Legilis-derived format are BC3 sRGB, so the shader reads the keys
linearised. (E2; XEQ in game, E3)

## Recipe for a ported unit

1. **List the classes that draw the unit's models.** If any is in the
   46-class table, or otherwise calls `sub_140613DD0`, the models it draws
   need sets for every mode it sets. Copies of the base Nust set are enough
   when no colour change is wanted. Without them the model vanishes in that
   state.
2. **Number the sets by mode.** In a TAURI source model folder, `_m001` is
   mode 1 and `_m002` mode 2. In shipped packs, read `unk3`.
3. **For a 00-style burst look, build tone sets:**
   - Copy the material entry of the template unit's body set for that mode.
     Replace its label with the unit's material label and point its textures
     at the unit's textures.
   - Point `EmissiveMap` at a tone map generated from the unit's own base
     colour. The XEQ build fits a quadratic RGB map
     (`1, r, g, b, r², g², b², rg, rb, gb` → RGB) by least squares. The
     fit runs from the template units' body base colour to their tone emissive
     map at 256 × 256: 00 Gundam and QAN[T] for red, QAN[T] for cyan-green.
     The fit is then applied to the unit's base colour at 1024 × 1024,
     clipped to 0..1, and written in the template emissive texture format.
     Hold-out R² per channel:
     - QAN[T] red: 0.55 / 0.98 / 0.96.
     - 00 Gundam red: 0.58 / 0.97 / 0.93.
     - QAN[T] cyan-green: 0.92 / 0.69 / 0.65.

     The artists hand-brightened some panels, which the fit does not
     reproduce. The overall tone is right.
   - Keep models that should not change colour (crystals, gates, spikes) on
     base copies.
   - **For the native dissolve, bake keys into the metallic map.** A plain
     grey metallic map makes the whole model switch at about one ratio. Write
     a vanish key into G and a green key into B for every model that draws
     the texture set, and leave R as it is. Encode them as sRGB when the
     texture format is sRGB. Keep `B < 2 (G + 0.01)` so every texel turns
     green before it vanishes. The XEQ build (`tools/quantize_mask.py` in
     its workspace) orders texels by bind-pose distance from the chest, so the
     torso goes first and the limbs last. Weapons and wings start later than
     the torso.
4. **Script the unit's own shells.**
   - Compare the wanted mode every frame and call
     `sys_4B(0x6, shell, mode)` only when it changes.
   - XEQ's priority: quantized → 2, else awakened (`global23 != 0`) → 1,
     else 0. Reset to 0 on respawn.
   - Do not script projectile-drawn shells. Their class owns their mode.
5. **Add the 00 burst effects if wanted.** Play the purge burst at burst
   start and end as 00 Gundam does, in a free slot of the effect group used.
   Turn the afterimage on and off with `sys_4A(0x12)` / `sys_4A(0x13)`. The
   afterimage needs an afterimage controller on the character slot: 00 Gundam
   and QAN[T] build one, but Legilis' slot does not.
6. **Verify before the game.** Read the packed structure back and check:
   - every set's `unk3`;
   - shader label, `CustomColor1` and `CustomVector0` per mode;
   - that every texture path resolves to a packed texture.

## Evidence

| Claim | Grade | Source |
|---|---|---|
| `+48` five set slots, `+208` set index | E2 | `sub_1402F3A30` |
| Setter writes `+208` | E2 | `sub_140613DD0` |
| `sys_4B` case 6 calls the setter on a shell found by id | E2 | `sub_14067F620` |
| 46 classes set mode 1 while the owner is awakened | E2 | `sub_140EC6230`, vtable slots 2 / 12, class catalog |
| Launched `Funnel_Fly` wings switch 0 → 1 two frames after burst | E3 | 2026-12-15 debug-build dump |
| A mode without a set draws nothing, and adding the set fixes it | E3 | author, 2026-12-15 |
| `unk3 = 1 + mode`; shipped `_mNNN` names do not follow it | E2 | QAN[T] / 00 Gundam pack structures and set contents |
| Mode 1 red at burst works on a port (body, rifle, wings) | E3 | author, 2026-12-15 |
| Mode 2 during XEQ quantization: since 2026-12-19 the unit's base look on `vsngCharaQuantize` (no cyan-green map), greened by the native dissolve (`sys_4B 0x14`) | E3 | AI in-game run 2026-12-19 |
| The quantize dissolve is per texel: vanish key = `MetallicMap.g + 0.01`, green key = `MetallicMap.b`, both flipped by `changeDirection`; the basic shaders read only `.r` (`.g` in their fade variants) | E2 | DXBC disassembly of `vsngcharashaderlist.nushdb`, 2026-12-19 |
| With grey metallic maps the model switched at about one ratio (green from QuantizeRatio 0.176): the grey's median 0.45 sRGB is 0.17 linear. With baked keys the torso greens and vanishes first and the limbs last, and the reform brings the torso back first, green before normal | E3 | XEQ in-game holds and a natural-speed capture, 2026-12-19 13:59 and 14:05 |
