# Camera table field names (vgsht2 column hashes)

**Date:** 2026-11-28
**Status:** names are CRC-verified against the OB tables; behaviour notes reuse the E2 IDA work in [camera-clip-bst-loader.md](./camera-clip-bst-loader.md). No in-game run.
**Scope:** OB (`vsac27_Release.exe`) camera pack `E:\XB\mod\002chara\000common_000common_001\camera\parameters\` only.

The four camera tables (`00system`, `01waza`, `02winlose`, `03cpubattle`) share one
55-column layout. Every column is a hash. This note gives the original authoring
name for 54 of them, so editors and research notes can stop using invented labels.

---

## 1. Hash rule

A column hash is the plain CRC-32 (zlib / IEEE) of the UPPER_CASE field name:

```python
import zlib
assert zlib.crc32(b"CAMERA_NAME") == 0x980ABFA6
assert zlib.crc32(b"INTERPOL_TYPE_X_ROT") == 0xFD0C46C8
```

This is the same rule as the GVS tables (`src-tauri/crates/gvs/src/schema.rs`,
`CAMERA` already names 15 of these columns). Nothing in `vsac27_Release.exe` stores
the names as text; they were recovered by a dictionary search (§5).

## 2. Naming pattern

The 25 channel columns follow one template.

| Channel | Editor label in `cameraCommandHashes.ts` | Native token |
|---|---|---|
| pitch | `pitch*` | `X_ROT` |
| yaw | `yaw*` | `Y_ROT` |
| roll | `ch3*` | `Z_ROT` |
| distance from the look-at point | `fov*` | `DIST` |
| field of view | `ch4*` | `FOV` |

Each channel has five columns:

| Editor slot | Native name | Meaning |
|---|---|---|
| `V0` | `START_<C>` | start value |
| `V1` | `END_<C>` | end value |
| `V2` | `VEL_START_<C>` | interpolation velocity at the start |
| `V3` | `VEL_END_<C>` | interpolation velocity at the end |
| `Mode` | `INTERPOL_TYPE_<C>` | easing type (the 7-way remap in `sub_1405DC150`) |

`V2` / `V3` are therefore velocities, not a second value pair. The look-at offset
uses the same idea: `REF_OFFSET_START_<axis>` / `REF_OFFSET_END_<axis>` with one
shared `INTERPOL_TYPE_REF_OFFSET`. The shot blend in from the previous camera and
out to the next one is `START_INTERPOLATE_FRAME` / `START_INTERPOLATE_TYPE` and
`END_INTERPOLATE_FRAME` / `END_INTERPOLATE_TYPE`.

## 3. Full column table

Disk offset is the offset inside the 220-byte row. Compiled offset is the offset in
the 0x134 runtime row from `sub_1405DC540` (see the loader note §3); the five
channel blocks compile into the `sub_1405DC150` blocks at +72..+211 and are left
blank here. Kind 5 is f32 (NaN means inherit), kinds 1 and 2 are integers.

Source: **GVS** = name already in the GVS schema; **S** = found by this search
and confirmed by structure (§5); **P** = probable, see §4; **U** = unknown.

| Hash | Native name | Disk | Kind | Compiled | Editor key | Source |
|---|---|---|---|---|---|---|
| `0x00836396` | `START_FOV` | 0x00 | 5 |  | `ch4V0` | GVS |
| `0x01EE59B8` | `END_FOV` | 0x04 | 5 |  | `ch4V1` | GVS |
| `0x0827538B` | `REF_OFFSET_END_Z` | 0x08 | 5 | +276 | `offsetZEnd` | S |
| `0x0C779808` | `END_INTERPOLATE_TYPE` | 0x0C | 1 | +24 |  | S |
| `0x1C3E3635` | `START_Y_ROT` | 0x10 | 5 |  | `yawV0` | S |
| `0x215E1F85` | `START_X_ROT` | 0x14 | 5 |  | `pitchV0` | S |
| `0x2413B463` | `START_FLAG` | 0x18 | 1 | +52 |  | GVS |
| `0x37FC285F` | `INTERPOL_TYPE_REF_OFFSET` | 0x1C | 1 | +296 | `offsetEase` | S |
| `0x40B88DD7` | `ROT_START_FRAME` | 0x20 | 2 |  |  | S |
| `0x41436715` | `HIT_SLOW` | 0x24 | 1 | +300 |  | P |
| `0x42ACFE7D` | `FRAME` | 0x28 | 5 | +28 | `duration` | GVS |
| `0x4AF79689` | `CAMERA_TYPE` | 0x2C | 1 | +8 | `firstShot` | GVS |
| `0x4B0650C9` | `REF_OFFSET_START_Z` | 0x30 | 5 | +272 | `offsetZ` | S |
| `0x577FE40F` | `END_FLAG_DIST` | 0x34 | 2 | +64 |  | S |
| `0x5B9E4CE5` | `START_Z_ROT` | 0x38 | 5 |  | `ch3V0` | S |
| `0x671E95AA` | `EXE_DIST` | 0x3C | 2 | +60 |  | GVS |
| `0x749B8F0E` | `START_DIST` | 0x40 | 5 |  | `fovV0` | GVS |
| `0x796CB7B3` | `DIR_TYPE` | 0x44 | 1 | +40 | `orientationTarget` | GVS |
| `0x7C1C4F1B` | `VEL_START_FOV` | 0x48 | 5 |  | `ch4V2` | S |
| `0x7FDF0C71` | `CHARA` | 0x4C | 1 |  |  | GVS |
| `0x87CC15A8` | `INTERPOL_TYPE_Z_ROT` | 0x50 | 1 |  | `ch3Mode` | S |
| `0x8ED5B1E3` | `START_INTERPOLATE_FRAME` | 0x54 | 5 | +12 |  | S |
| `0x90CAE2FB` | `VEL_END_X_ROT` | 0x58 | 5 |  | `pitchV3` | S |
| `0x912E0231` | `REF_OFFSET_END_Y` | 0x5C | 5 | +248 | `offsetYEnd` | S |
| `0x96959D16` | `END_Z_ROT` | 0x60 | 5 |  | `ch3V1` | S |
| `0x980ABFA6` | `CAMERA_NAME` | 0x64 | 1 | +0 | `clipHash` | GVS |
| `0x99533970` | (unknown) | 0x68 | 1 | +304 |  | U |
| `0x9C5FA5E6` | `REF_TYPE` | 0x6C | 1 | +36 | `positionTarget` | GVS |
| `0x9DABE9FF` | `VEL_START_X_ROT` | 0x70 | 5 |  | `pitchV2` | S |
| `0xA0CBC04F` | `VEL_START_Y_ROT` | 0x74 | 5 |  | `yawV2` | S |
| `0xA50831E5` | `REF_OFFSET_START_X` | 0x78 | 5 | +216 | `offsetX` | S |
| `0xA84CEFFB` | `END_DIST` | 0x7C | 5 |  | `fovV1` | GVS |
| `0xAB3DFDD0` | `VEL_END_FOV` | 0x80 | 5 |  | `ch4V3` | S |
| `0xADAACB4B` | `VEL_END_Y_ROT` | 0x84 | 5 |  | `yawV3` | S |
| `0xC06C6F78` | `INTERPOL_TYPE_Y_ROT` | 0x88 | 1 |  | `yawMode` | S |
| `0xC27FA594` | `END_INTERPOLATE_FRAME` | 0x8C | 5 | +20 |  | S |
| `0xC488848F` | `CAMERA_MOTION_NAME` | 0x90 | 1 | +32 | `nuanmb` | S |
| `0xC52DEBE5` | `ROT_END_FRAME` | 0x94 | 2 |  |  | S |
| `0xCF73B129` | `START_INTERPOLATE_TYPE` | 0x98 | 1 | +16 |  | S |
| `0xD135E7C6` | `END_Y_ROT` | 0x9C | 5 |  | `yawV1` | S |
| `0xD20F0173` | `REF_OFFSET_START_Y` | 0xA0 | 5 | +244 | `offset` | S |
| `0xDC16B398` | `PIVOT_MOVE` | 0xA4 | 1 | +48 | `frameMode` | GVS |
| `0xE4DE8A17` | `DIR_FIX` | 0xA8 | 1 | +44 |  | S |
| `0xE52F114D` | `CAMERA_DATA_NUM` | 0xAC | 1 | +4 | `sortKey` | S |
| `0xE62932A7` | `REF_OFFSET_END_X` | 0xB0 | 5 | +220 | `offsetXEnd` | S |
| `0xE76BBA9F` | `VEL_START_Z_ROT` | 0xB4 | 5 |  | `ch3V2` | S |
| `0xE7EEEFBF` | `VEL_START_DIST` | 0xB8 | 5 |  | `fovV2` | S |
| `0xEA0AB19B` | `VEL_END_Z_ROT` | 0xBC | 5 |  | `ch3V3` | S |
| `0xEA409385` | `INTERPOL_TYPE_FOV` | 0xC0 | 1 |  | `ch4Mode` | S |
| `0xEB8FD535` | `VEL_END_DIST` | 0xC4 | 5 |  | `fovV3` | S |
| `0xEC55CE76` | `END_X_ROT` | 0xC8 | 5 |  | `pitchV1` | S |
| `0xF0CF0D20` | `INTERPOL_TYPE_DIST` | 0xCC | 1 |  | `fovMode` | S |
| `0xF7CB1B33` | `DIST_TYPE` | 0xD0 | 1 | +68 | `distanceScale` | GVS |
| `0xF8C4D496` | `END_FLAG` | 0xD4 | 1 | +56 |  | GVS |
| `0xFD0C46C8` | `INTERPOL_TYPE_X_ROT` | 0xD8 | 1 |  | `pitchMode` | S |

Some editor keys now have native counterparts that say more than the key:
`positionTarget` is `REF_TYPE`, `orientationTarget` is `DIR_TYPE`,
`distanceScale` is `DIST_TYPE`, `frameMode` is `PIVOT_MOVE`, `nuanmb` is
`CAMERA_MOTION_NAME` (a nonzero value makes `sub_140646C20` call `sub_140646090`;
every shipped OB row is 0),
and `sortKey` is `CAMERA_DATA_NUM` (unique per row, 1..N in table order).

## 4. Columns that need care

- **`END_FLAG_DIST` (`0x577FE40F`).** Three tokens, and it sits with `END_FLAG`
  (`0xF8C4D496`) and `EXE_DIST` (`0x671E95AA`) in the same consumer,
  `sub_140644D70` (outer radius test next to the `EXE_DIST` inner radius).
- **`ROT_START_FRAME` / `ROT_END_FRAME` (`0x40B88DD7` / `0xC52DEBE5`).** The names
  exist in the tables, but OB does not copy these columns in `sub_1405DC540`
  (loader note, settled list). Values in `02winlose`: `0` / `15` and `0` / `25`.
- **`HIT_SLOW` (`0x41436715`, compiled +300), probable.** Two tokens. It is set on
  only 5 rows (4 in `01waza`, 1 in `02winlose`), which fits a hit-slow camera, but
  no OB reader of compiled +300 was found (`sub_140646C20` and `sub_140647290` do
  not read it). Treat the name as likely and the behaviour as unproven.
- **`0x99533970` (compiled +304), unknown.** `sub_140647290`, first tick: when the
  view is blocked (`sub_140643370` / `sub_1406434F0` fail), a zero value toggles the
  side-flip byte (`player+584`) and retries; a nonzero value cancels the clip
  (state 2). It is 1 on 199 `01waza` rows and 0 everywhere else. No dictionary
  candidate fits this meaning; only nonsense collisions came back.

## 5. How the names were found and why they hold

Search: a meet-in-the-middle CRC-32 search over underscore-joined token runs.
CRC-32 is affine in the prefix CRC for a fixed suffix length, so for each suffix
the needed prefix CRC is solved and looked up in a table of all prefixes; four-token
names over a few hundred tokens take seconds. Vocabulary: about 340 camera and
timing words plus 22.6k identifier tokens pulled from `vsac27_Release.exe` and
`docs/`. The scripts were scratch tools and are not in the repo.

Collision risk with a 336-token vocabulary, per target hash: 2 tokens about
0.003 %, 3 tokens about 0.9 %, 4 tokens about 3 random matches. So a four-token
hit alone means nothing. The names in table §3 are kept only when the structure
holds across sibling columns:

- `START_<C>` / `END_<C>` hit for every channel, matching the GVS names
  `START_FOV`, `END_FOV`, `START_DIST`, `END_DIST`.
- `VEL_START_<C>` / `VEL_END_<C>` hit for all 5 channels (10 columns).
- `INTERPOL_TYPE_<C>` hit for all 5 channels and the offset (6 columns).
- `REF_OFFSET_START_<axis>` / `REF_OFFSET_END_<axis>` hit for X, Y and Z, matching
  the axis order already proven in `sub_140646C20`.
- `START_INTERPOLATE_FRAME` / `_TYPE` and `END_INTERPOLATE_FRAME` / `_TYPE` match the
  frame (f32) / easing (remapped int) pairs at compiled +12..+24.

## 6. Clip ids (`CAMERA_NAME` values) are text names too

`CAMERA_NAME` holds one hash per camera clip: 3502 distinct ids
(`00system` 35, `01waza` 2267, `02winlose` 1173, `03cpubattle` 27; the families
do not share ids). These are also CRC-32 of text names. Proof: every row id is

```text
row_id = crc32(CAMERA_NAME_text + "_" + shot)     shot = 1, 2, ... in CAMERA_DATA_NUM order
```

which can be checked without knowing the text, because
`crc32(name + s) == zlib.crc32(s, crc32(name))`. It holds on 6746 of 6796 rows
(all of `00system` and `03cpubattle`); the other 50 rows start their numbering at 2
or 3 or match nothing, which looks like shots that were removed or copied.

Example `0x93E68545` (`02winlose`, data num 825 / 826, frame 100 / 600):
`zlib.crc32(b"_1", 0x93E68545) == 0x3DF80C57` and `zlib.crc32(b"_2", 0x93E68545) == 0xA4F15DED`,
the two row ids. No unit plays it: none of the 613 unit `2.c` files under
`E:\XB\mod\040msc` passes it to `sys_53(0x4, …)`, and no other file under
`E:\XB\mod` contains it.

The clip names themselves are **not recovered**. Tried without a match:

| Hypothesis | Result |
|---|---|
| every ASCII / UTF-16 string in `vsac27_Release.exe` (as is, upper, lower, path parts) | 0 |
| decimal numbers 0 .. 2e7 | 16 hits, the random expectation |
| OB unit ids (961, `tools/ob_unit.json`) + index, with and without `_` | one run, random |
| unit folder codes (`gundam`, `001gundam_001gundam_001`, ...) + vocabulary or numbers, checked against the clips each unit's `2.c` plays | 0 |
| MBON camera numbers (for example `10101`) with any prefix and suffix from the vocabulary, checked against the clips the OB Gundam plays | 0 |

Two traps for the next attempt:

- A run of consecutive numeric hits (seen: `1650700`..`1650707`) is one random
  collision copied by CRC linearity: if the real names differ only in their last
  characters, every candidate with the same last-character change matches too.
  A run is not evidence.
- Only a hit inside a small, unit-scoped search space (a few million candidates
  against the dozen clips one unit plays) is meaningful. A blind search over all
  3502 ids returns thousands of collisions.

MBON, the earlier game, keeps the same data as plain CSV
(`E:\XB\mbon_mod\common\camera_configs\001.bin` .. `003.bin`, header
`CPRM,VERSION,7`). Its rows start with the camera type enum
(`CAMERA_TYPE_ATTACK` 1114 rows, `CAMERA_TYPE_RESULT` 770, `CAMERA_TYPE_DAMAGE` 82,
`CAMERA_TYPE_ZOOMUP` 65, `CAMERA_TYPE_ARRIVAL` 19, `CAMERA_TYPE_FINISH` 12,
`CAMERA_TYPE_AWAKENING` 7, `CAMERA_TYPE_BOSS` 2, `CAMERA_TYPE_START` 1,
`CAMERA_TYPE_DIE` 1), then a numeric camera name (unit number + two-digit index,
for example `10101` .. `10104`, `10151`), then enum values such as `REF_TYPE_ME`
and `DIR_TYPE_MY_Z`. The enum prefixes match the OB column names `CAMERA_TYPE`,
`REF_TYPE` and `DIR_TYPE`. MBON reuses the same number under different types,
while OB clip ids never repeat across families, so the OB name text must carry
more than the MBON number. One real OB clip name would fix the format.

## 7. Not done

The editor (`src/page/TestEditor/components/camera-table/cameraCommandHashes.ts`,
`src-tauri/src/format/camera_table.rs`) and the GVS `CAMERA` schema still use the
old labels. Exported shot JSON uses those keys, so a rename needs a compatibility
step.
