# MB common → OB common resources

kjjkjjzyayufqza's direction (2026-10-19): converted MB effects use the **OB common** resources wherever the
MB effect uses MB **common** resources; MB resources without an OB equivalent are decided with
kjjkjjzyayufqza. This file holds the facts and the match tables for that rule (`plan.md` Phase A).

Tools (local, `local-note/olea-research/tools/`): `mb_common_usage.py` (census),
`ob_common_xref.py` (OB cross-pack references), `common_texture_dump.py` (decode both sides),
`common_texture_match.py` (texture ranking), `common_model_match.py` (model ranking). Outputs
stay in `local-note/olea-research/` (`mb/common_usage.json`, `ob/ob_common_xref.json`,
`common_tex/match/`).

## 1. MB common pack

- Pack `FABAA98C`, `EIDX` owner name `common`: 133 effects, 87 NUT (one texture each), 50 NUD.
- Every other `EIDX` (266 unit `chr_*`, 62 stage `stg_*`, 24 UI) names `common` as its shared
  group. An ALEO file names its textures and models by file name; a name the pack does not
  hold resolves in the common pack.
- Census over the 5,179 effects outside the common pack (latest version of every pack):
  - **3,928 effects (76 %) use at least one common texture or model**;
  - 73 of the 87 common NUT and 38 of the 50 common NUD are used;
  - every texture / model name resolves either in the own pack or in the common pack (0
    unresolved names).
- Most used common textures: `grow_001` 2,051 uses, `color_001` 1,410, `smoke_001` 788,
  `vernier_002` 572, `ground_004` 504, `grow_003` 186, `ring_001` 180, `vernier_001` 172,
  `dust_003` 166, `trace_001` 165, `exp_001` 161, `dust_002` 126, `lightning_002` 111.
- Most used common models: `vernier_002` 469, `sphere_001` 189, `vernier_001` 175,
  `plane_001` 158, `plane_002` 130, `lightning_002` 100, `hahen_001` 77, `sword_001` 64.

(File names below drop the prefixes `eff_common_` (MB) and `eff_000common_000common_001_` (OB).)

## 2. OB common pack and cross-pack references

- OB effect common pack `000common_000common_001` (006effect): 322 EFXBN, 164 nutexb, 93
  models; a second pack `000common_006effout_001` holds 17 EFXBN.
- **OB unit effects reference common resources by hash alone**: a scan of every EFXBN of the
  named OB effect unpack for the CRC-32 of common texture / model stems (values the scanned
  pack does not hold itself) finds references in 297 unit packs to 199 distinct common files
  (`glow_001` 1,128 references, `sphere_001` 661, `vernier_001` 471, `blur_009` 455 …).
- So a converted effect points at an OB common texture or model by writing its CRC
  (`color_map_hash` / model hash); the resource is not copied into the converted pack. The
  common pack registers before unit packs, so the texture-before-EFXBN rule
  (`docs/efxbn-current-analysis-summary.md`) holds.
- All 164 OB common nutexb are VS2 nutexb (footer tag `46XT`, versions 1.1 and 1.2), BC3,
  linear (unswizzled) data from offset 0.
- The counts above come from the named `vs2/x64` unpack. The package OB actually loads at boot
  is `0x1587139A` (`com/file/006effect/000common_001`, the folder the shared pack is appended
  to): 1,433 entries, 199 nutexb, all `eff_000common_000common_001_*`. Every swap target of §3
  is checked against it (2026-10-19, session 6): 22 targets are present and byte-identical to
  the `vs2/x64` files; `ring_001` is only a **model** there, no OB package holds a
  `ring_001` texture, so the two swaps onto it were withdrawn (§3.1, §3.3).

## 3. Texture matches

Method: both sides decoded to PNG; candidates ranked by the normalised cross-correlation of
luminance × alpha maps; identity checked by the relative error of 64 × 64 premultiplied RGBA
over the 8 rotations / mirrors; every pair below was then **checked by eye** (contact sheets
in `common_tex/match/`). The metric misses re-rendered art at a higher resolution
(`water_001` → `water_004`), so the verdicts below are the visual ones.

Conversion note for every swap: ALE texture records and EFX texture parameters both give
corner UVs in **pixels** with the texture size, so the converter rescales the corners by
OB size / MB size. A swap that needs a rotation or mirror permutes the four corners: EFX keeps
four independent corners per particle (`uv_u[t].xyzw`, `uv_v[t].xyzw` for texture slot `t`,
filled in `efxKineticParticleBillboard3rd` from `SEfxTextureParameter.uv_u[0..3] / uv_v[0..3]`
divided by the texture size, and passed per corner to `efxConstructDrawBufferBillboard3rd`).
For models the texture parameters act on the model's own UVs; rotated swaps on models are
not used.

### 3.1 Same art — swap (3,534 of the 8,026 common texture uses)

| MB | uses | OB | note |
|---|---:|---|---|
| `color_001` | 1,410 | `color_001` | plain white; OB 256 vs MB 128 |
| `smoke_001` | 788 | `smoke_001` | OB 256 vs MB 128 |
| `vernier_002` | 572 | `vernier_001` | renamed in OB |
| `ground_004` | 504 | `vernier_002` | renamed in OB |
| `dust_002` | 126 | `dust_001` | renamed in OB |
| ~~`ring_002`~~ | 105 | ~~`ring_001`~~ | withdrawn: the art matches the `vs2/x64` texture, but `0x1587139A` has no `ring_001` texture (§2) → shared pack |
| `color_003` | 64 | `glow_002` | horizontal gradient; falloff slightly different |
| `color_002` | 46 | `glow_002` | same gradient turned 90° — corner permutation |
| `brur_005` | 12 | `blur_004` | rotated — corner permutation |
| `beam_001` | 7 | `beam_001` | |
| `water_001` | 5 | `water_004` | OB re-rendered at 512 |

### 3.2 Same art, recoloured in OB — kjjkjjzyayufqza's decision

| MB | uses | OB | difference |
|---|---:|---|---|
| `beam_002` | 6 | `beam_002` | tan → gold |
| `beam_003` | 3 | `beam_003` | green → lime |
| `beam_004` | 0 | `beam_004` | pale blue → cyan |

### 3.3 Similar, not the same — kjjkjjzyayufqza's decision

| MB | uses | closest OB | difference |
|---|---:|---|---|
| `grow_001` | 2,051 | `glow_001`, `flare_002` | MB is a small soft dot (about a quarter of the texture); `glow_001` fills the texture (looks about twice as large), `flare_002` has a hard core |
| `grow_003` | 186 | `glow_001` | soft disc; OB softer |
| ~~`ring_001`~~ | 180 | ~~`ring_001`~~ | withdrawn with `ring_002` (§2) → shared pack |
| `flash_001` | 78 | `flare_002`, `flare_001` | star burst vs soft flare |
| `flash_005` | 38 | `flare_001` | four-point star vs soft flare |
| `flash_002` | 42 | `rainbow_001` | same lens-ring idea, OB 512 and wider |
| `grow_002` | 8 | `flare_001` | |
| `boost_001` | 5 | `boost_001` | OB adds sparkles |
| `aura_001` | 4 | `aura_001` | same wisp cells, but MB is a 5 × 5 sheet (640) and OB a 4 × 4 sheet (512): cell keys need remapping |
| `hibana_001` | 36 | `hit_002` | yellow-white block vs orange glow |
| `trace_002` | 29 | `glow_003` | soft capsule |
| `hit_001` | 93 | `boost_011`, `boost_012` | spray of streaks |
| `ring_005` | 23 | `ring_002` | OB edge harder |
| `water_002` | 0 | `water_004` | sparser variant |

### 3.4 No OB equivalent — kjjkjjzyayufqza's decision

Used: `dust_003` 166, `trace_001` 165, `exp_001` 161, `lightning_002` 111, `flash_004` 99,
`muzzle_001` 73, `ground_002` 56, `muzzle_002` 54, `brur_003` 44, `muzzle_003` 42,
`sword_001` 41, `fire_003` 36, `ground_003` 32, `swordstrip_001` 32, `swordstrip_011` 31,
`ground_001` 29, `brur_004` 22, `dust_001` 22, `swordstrip_002` 23, `hibana_002` 20,
`sword_002` 17, `ring_003` 16, `lightning_003` 15, `brur_001` 14, `hit_004` 14, `muzzle_004` 13,
`start_001` 12, `gunmuzzle_001` 9, `aura_002` 7, `rock_001` 7, `sword_003` 7, `bazooka_001` 6,
`laser_004` 6, `brur_002` 5, `laser_001` 5, `flash_003` 3, `hit_002` 3, `sword_004` 3,
`sword_005` 3, `laser_002` 2, `swordstrip_005` 2, `dust_004` 1, `fire_001` 1, `hibana_012` 1,
`ring_004` 1, `swordstrip_004` 1.

Withdrawn swaps (no texture in `0x1587139A`, §2): `ring_001` 180, `ring_002` 105.

Unused by any MB effect (14): `beam_004`, `dispersion_001`, `exp_002`, `hit_005`, `hit_006`,
`hit_007`, `kinghit_001`, `laser_003`, `overdrive_002`, `rainbow_001..003`, `swordstrip_003`,
`water_002`.

## 4. Model matches

Vertex count, triangle count and the bounding box normalised by its largest extent, MB OBJ
(`mbon_tool nud-obj`) against OB numshb (`exvs2_json inspect --raw-fields`):

- only one geometric match: MB `hit_001` = OB `line_001` (160 vertices, 80 triangles, same
  normalised box) at a different size (OB × 0.40);
- every other MB common model differs in vertex count or shape; OB common models with the same
  names (`sphere_*`, `plane_*`, `vernier_*`, `hahen_*`, `ring_*`) are different meshes, often
  at 10 × or 100 × another size.

A model also fixes the UV layout its texture is drawn with, so a model is only swapped
together with a geometry match. Result: **MB common models have no OB common equivalent**
(kjjkjjzyayufqza's decision, §6).

## 5. Effects

The 133 MB common effects are system effects (hits, explosions, boost, landing, guard …).
OB triggers its own common effects for those systems. kjjkjjzyayufqza's decision 3 (§6) still converts
them into the shared pack, so an MB unit or stage that asks for a common effect by name
(scripts, depictions) can keep the MB look or name an OB common effect of the same role
(`plan.md` C6). ALE files never reference other effects; they reference textures and models
only.

## 6. kjjkjjzyayufqza's decisions (2026-10-19)

1. §3.2 recoloured textures: **use the OB textures** (OB colours, mixed look accepted).
2. §3.3 similar textures: **swap to the closest OB texture** listed in the table (first
   candidate).
3. §3.4 textures and §4 models without an OB equivalent, and the MB common effects
   themselves: **one shared pack** holds the converted MB common textures, models and EFXBN;
   converted unit and stage effects reference it by hash. It must be registered before the
   packs that use it (`plan.md` B1).
