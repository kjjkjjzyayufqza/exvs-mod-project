# IBMB (EXVS-Force, PS Vita) effect format

Status: container, node tree, pointer fix-up, data pool, string pool, global parameters and the
node schedule block are decoded and checked against the whole corpus. The per-type scalar
parameter words (the bulk of every node) are only partly named; section 7 lists what is open.

Evidence grades: **E1** = read from engine code (address given), **E2** = checked against the
corpus data, **E3** = statistical inference only (not proven, do not build on it without a
check). Engine: `force_origin.elf` (ARM Thumb-2, base `0x81000000`, IDA instance `ida-55212`).
Names given to functions in the database use the prefix `ibmb_`.

Reference parser: `local-note/force-unit-port/tools/ibmb.py` (strict; raises on any unknown type,
bad pointer, untiled block, non-zero reserved word or unclaimed byte). JSON of the 43 NZ effects:
`local-note/force-unit-port/research/ibmb-json/`.

Corpus: 43 NZ effects (EIDX pack root `[9]`) plus 402 `.bmb` files under `bmsln/` (copies in three
folders; 240 unique files). **445 / 445 parse, 5,040,240 bytes, every byte claimed exactly once,
0 errors, 5 s on all cores.**

## 1. File layout (E1 + E2)

```
0x000  header (0x60)
0x060  root node (type 0, 0x300 bytes)
       child nodes, depth first, contiguous (each node: own struct, then its children)
B1     string pool (NUL-terminated Shift-JIS strings, 0xBA padding to 16)       header +0x58
B2     data pool: child slots, key arrays, string reference list,
       global parameter entries (11 x 24), global table header (16), 0xBA tail   header +0x5C
```

`B1` and `B2` are the two relocation bases. The node tree must end exactly at `B1` (E2: all 445
files). All pointers in the file are **u64 offsets, `0xFFFFFFFFFFFFFFFF` = null**; the loader adds
the base (B1 for strings, B2 for everything else) in place, overwriting the low 32 bits
(`ibmb_relocate`, `0x8133D1D6`; walker `ibmb_walk_nodes_fixup`, `0x8133AEC4`, E1). A relocated
image sets bit 0 of byte `+9` (`0x8133D4C8` tests it, `0x8133D1D6` sets it at `0x8133D4C0`); the
parser rejects a file that has it set.

### 1.1 Header (`0x00..0x5F`)

| Off | Meaning | Evidence |
|---|---|---|
| `0x00` | magic `IBMB` (`0x424D4249`) | E1 `0x8133D7CC` |
| `0x04` | version 84 | E1 `0x8133D7CC` |
| `0x08` | `0x41`; `byte & 0xC0` is a class 1 or 2 (`0x8133D858`, 0x40 -> 1, 0x80 -> 2); byte `+9` bit 0 = relocated | E1 |
| `0x0C`, `0x1C`, `0x44`, `0x50` | zero in all files | E2 |
| `0x10`, `0x14`, `0x18` | small counts (1..6); meaning unknown (not equal to any node type count) | unknown |
| `0x20`, `0x24`, `0x28` | offsets / -1; meaning unknown | unknown |
| `0x2C..0x3F` | `0xFFFFFFFF` | E2 |
| `0x40` | offset of the global parameter table header, relative to B2 (`ibmb_get_param_table`, `0x8133D778`) | E1 |
| `0x48` | effect duration in frames; negative = loop (`ibmb_check_get_duration` returns it, `0x8133D7CC`; the creator at `0x81338398` calls `0x813354B8(instance, 1)` when it is negative) | E1 |
| `0x4C` | flags, 256 in 441 files, 257 / 1 in 4 | E2, meaning unknown |
| `0x54` | `1.0f` | E2 |
| `0x58`, `0x5C` | B1 and B2 offsets | E1 `0x8133D1D6` |

Accessors that read other header words exist (`0x8133D7AE` -> word `0x44`, `0x8133D83A` -> word
`0x50`, `0x8133D7EA/D812` -> bytes `0x4C/0x4D` `== 1`) but both words are zero in the corpus.

## 2. Node tree (E1 `0x8133AEC4`, E2)

Every node starts with 0x20 bytes:

| Off | Meaning |
|---|---|
| `+0x00` | type |
| `+0x04` | node size in bytes (constant per type) |
| `+0x08` | child count (u32) |
| `+0x0C` | zero |
| `+0x10` | child count (u64, same value; the runtime reads it as `node+16`) |
| `+0x18` | u64 B2 offset of the **child slot array** (8 bytes per child, zero in the file, the walker stores the child node pointers there at load: `STR R4,[R5,R3]` at `0x8133B10E`); null for leaves |

Children follow their parent's struct immediately, depth first. The root (`0x60`) is a type-0
node whose own fields the loader fixes up inline (`0x8133D1D6`) before it calls the walker for
its children. `sub_8133D9F4` and the per-type functions at `0x813E..0x8142` walk `node+0x18` as
`child pointer array` of `node+0x10` entries (E1).

Types and sizes in the engine switch: 0, 2, 3, 4, 5, 6, 7, 9, 10-15, 17 (1, 8, 16 abort). Types
seen in the corpus (excluding the 445 roots): **0** x576 (size `0x300`), **2** x123 (`0x910`),
**3** x46 (`0x7C0`), **6** x1526 (`0x800`), **7** x16 (`0x800`), **9** x76 (`0x90`). Types 4, 5,
10-15, 17 have fix-up code but no sample; the parser raises on them.

| Type | Role | Evidence |
|---|---|---|
| 0 | null / group node with transform and a schedule; also the root | E1 (`0x813DAEA8`: mode word `+0x1F8 == 1` makes its life the maximum of its children), E2 |
| 6 | **model particle**: BR3M model name at `+0x4A0`, GXT texture name at `+0x4B0`, optional second texture at `+0x4C0`; billboards are drawn as `eff_common_plane_*` models | E1 `0x8133F868` (FNV-1a of `node+0x4A0` looks the model up, mesh records are 80 bytes), E2 (name classes against the EIDX lists) |
| 7 | strip / trail: only a texture name (`eff_common_trace_001`, `eff_common_swordstrip_00x`) at `+0x4A0` | E2 for the names; E3 for "strip" |
| 2 | texture-only element; can name the special texture `@backbuffer0` (frame buffer) and `eff_common_brur_*`: screen-space / distortion / ground planes | E2 names; E3 for the role |
| 3 | texture-only element (`gimcommon_base`, `smoke`, `exp`) | E2 names; E3 for the role |
| 9 | modifier / sub-record, size `0x90`, one string at `+0x40`, key arrays at `+0x70` (20-byte) and `+0x88` (52-byte); the engine groups types 9-15 as per-instance "modifier" records of 24 / 88 / 76 / 56 / 20 / 100 / 32 runtime bytes (`0x813E11F8`) | E1 for the grouping; role unknown |

The per-type runtime object sizes in `0x813E11F8` (64 / 88 / 88 / 88 / 116 / 88 / 88 bytes for
types 0 / 2 / 3 / 4 / 5 / 6 / 7) are only allocation sizes.

## 3. Pointer fields per node type (E1 from the control flow of `0x8133AEC4`, E2 tiling)

B1 string pointers (u64): type 0 `+0x1A0 +0x1A8 +0x1B0`; type 2 `+0x560..+0x590` step 8; type 3
`+0x460..+0x490`; type 6 `+0x480` and `+0x488..+0x4C0`; type 7 `+0x480..+0x4B0`; type 9
`+0x40`. Pairs are (directory, name): the directory is always the string at B1+0
(`../../`), the name is `<pack>/<resource>` (`00common/eff_common_plane_002`,
`chr_80boss_39nzng_1/eff_nzng_arc_001`). A type-6 node uses `(+0x498,+0x4A0)` as model,
`(+0x4A8,+0x4B0)` as texture, `(+0x4B8,+0x4C0)` as second texture (E1/E2 above).

B2 pointers are arrays whose count sits in the u64 immediately before the pointer
(`ptr-8`; E2: the arrays tile the pool with zero gaps in 445 files), except the four **flip-book
tables** (type 2 `+0x8C0`, type 3 `+0x778`, type 6 `+0x7B8`, type 7 `+0x7B0`) whose count is the
u16 at `ptr-6` (E1 `0x81428808`: `*(i16*)(node+1970)` and `node+1976`; the word at `ptr-8` holds a
second u16 flag). Array element formats (E2):

| Kind | Stride | Layout |
|---|---|---|
| curve key, vec3 ("k52") | 52 | `u32 interp[3]` (1, 2 or 3), `f32 tangent[6]`, `f32 value[3]`, `f32 time` (0..1, monotonic, first 0 and last 1 in the samples checked) |
| curve key, scalar ("k20") | 20 | `u32 interp`, `f32 tangent[2]`, `f32 value`, `f32 time`; the schedule curve `value` is a count (summed with `(int)` in `0x8141A154`) |
| flip-book frame | 20 | `u32 weight`, `f32 u, v, du, dv` (weights drive a random pick: `0x81428808` walks `20*i` records subtracting `weight*mult`) |

Curve field offsets per type are in `ibmb.py` (`PTR_B2`). Which property each curve drives is
open (section 7).

The 24-byte **per-node parameter array** (type 2 `+0x660`, 3 `+0x558`, 6 `+0x598`, 7 `+0x580`)
is empty in all 445 files; the parser raises if one is populated.

## 4. B2 data pool order (E2)

Blocks appear in exactly this order, with no gaps: child slot arrays and key arrays in the order
the nodes reference them, then a **string reference list** (u64 B1 offsets, 8 to 120 bytes; the
set equals the non-directory strings the nodes reference in 427 of 445 files; the 18 outliers are
`gim_*` files), then the 11 global parameter entries (264 bytes), the 16-byte table header, and
0 to 12 bytes of `0xBA`.

## 5. Global parameter table (E1 `0x81335514`, E2)

Header at `B2 + word[0x40]`: `{u32 count = 11, u32 0, u32 entries_offset (rel. B2), u32 0}`. Each
24-byte entry: `u64 name (B1)`, `u32 type`, `u32 uninitialised exporter memory`, `u32 value`,
`u32 uninitialised`. Type codes seen: 0 int, 1 float, 5 bool. The relocation code treats types 2
(value = B1 offset) and 3 / 4 (value = B2 offset) as pointers but none occur. The eleven names are
identical in all files and read into the instance by `ibmb_read_global_params` (`0x81335514`):

| # | Name (Japanese) | Meaning | Instance field |
|---|---|---|---|
| 0 | 画面外カリング | cull when off screen | `+232` |
| 1 | 画面外カリングサイズ | cull size (float) | `+236` |
| 2 | ニアクリッピング | near clip | `+240` |
| 3 | ファークリッピング | far clip | `+244` |
| 4 | 消え方挙動 | vanish behaviour | `+248` |
| 5 | フェードアウトを行う | fade out on end (bool) | `+252` |
| 6 | フェードフレーム | fade frames; instance stores `(int)((v+1)*0.5)` | `+256` |
| 7 | アルファフェード | alpha fade (bool) | `+260` |
| 8-10 | スケールX/Y/Z | scale flags (bool) | `+261..+263` |

## 6. Node schedule block (E1)

Every node type carries the same 16 schedule words (positions differ per type; `SCHEDULE` in
`ibmb.py`; type-0 offsets shown). Formulas read from the estimators `ibmb_type0_last_frame`
(`0x813DAEA8`) and `ibmb_type6_last_frame` (`0x8141A490`), the sizing function
`0x8141A154` / `0x813DAFF4` and the runtime builder `0x8141A5E0`:

| Role | Type 0 | Meaning |
|---|---|---|
| fixed_off, keyed_off | `+0x1BA`, `+0x1BB` (bytes) | disable the fixed / keyed schedule formula |
| delay_a, delay_b | `+0x1C8`, `+0x1CC` | start delays (frames, summed) |
| life, life_extra | `+0x1D0`, `+0x1D4` | instance life; extra added to the node's last frame |
| spawn_mult | `+0x1DC` | multiplier of the per-wave instance count |
| wave_spawn, wave_count, wave_gap, wave_extra | `+0x1E0`, `+0x1E4`, `+0x1E8`, `+0x1EC` | wave pattern |
| keyed_mult | `+0x1F0` | multiplier in the keyed formula |
| rate_divisor | `+0x210` (f32) | `ceil(wave_spawn / rate_divisor)` instances per wave |
| keyed_mode, keyed_count, keyed_ptr | `+0x234`, `+0x240`, `+0x248` | keyed schedule: 20-byte key array |

Last frame, fixed formula: `life + life_extra + (wave_spawn + wave_gap + wave_extra) * wave_count
- wave_gap + delay_a + delay_b - 1`. Keyed formula: `life * mult + (int)(life * lastKey.value)
+ life_extra + delay_a + delay_b`. Instance count per node = `(estimated waves) * life-sized
count * global spawn scale (instance +64)`. The role names are descriptive (the engine has no
names); the arithmetic is E1.

## 7. What is decoded and what is not

Byte accounting over the 445 files (5,040,240 bytes; `ibmb.py --corpus`): scalar words 71.69 %,
node pointer + count words 12.25 %, vec3 keys 5.77 %, strings 2.50 %, global entries 2.33 %,
node headers 1.78 %, scalar keys 1.59 %, file header 0.85 %, child slots 0.38 %, string ref
list 0.32 %, pad 0.17 + 0.14 + 0.06 + 0.04 %, flip-book 0.12 %.

**The 71.69 % "scalar words" are claimed (no byte is unowned) but not named.** Only the schedule
words (section 6), the pad words and the pointer / count words are named. Observed structure
(E3): each node begins with a pool of `vec4` slots (`x y z 1.0`, 16 bytes) from `+0x20`; type 0
uses 0x20..0x1B0 (non-default values at `+0x20` (0.2 / 25 / 15), `+0x50` (xyz, up to +-11),
`+0xB0` (angles 90 / 180 / 360), `+0x110` (xyz 0.4..1.3, probably scale)), types 6 / 7 use
`+0x20..+0x47F` and then flag, enum and count words up to the string pointers. The 40 factory
selectors in the table at `0x81520AC0` (18) / `0x81520B08` (17) / `0x81520B4C` (5) pick the update
function per configuration from these words (for example `0x8142DC88` tests `node+0xD0..0xE8`
against 1e-6); they are the way to name the rest and were not read in this pass. Specifically open:

1. which property each vec3 / scalar curve array drives (position, scale, colour, alpha, UV ...);
2. the vec4 slot semantics, blend mode, culling, billboard mode, texture UV mode bits;
3. node types 2, 3, 7, 9 roles (only the resource-name classes are proven);
4. header words `0x10 0x14 0x18 0x20 0x24 0x28 0x4C`, the string reference list order,
   `0x8133D858` class (1 / 2) users;
5. types 4, 5, 10-15, 17 layouts (code only; the pointer lists are in
   `local-note/force-unit-port/research/dumps/fix_extract.txt`);
6. the curve `interp` codes 1 / 2 / 3 and the tangent order.

## 8. Resource references

Strings are `<pack>/<resource>` without extension. Resolution (E1): `0x8133F868` hashes the string
with FNV-1a (offset basis `0x811C9DC5`, prime `16777619`) and binary-searches a 32-byte-entry
table in the loaded set (`instance+72 -> +4`); the hit points to the BR3M model, whose 80-byte
mesh records name the textures. The EIDX of the pack lists the same resources as
`eff_nzng_xxx.gxt` / `eff_nzng_xxx.m3r` (E2: all `chr_80boss_39nzng_1/...` names match the NZ
EIDX lists). `00common/...` and `00subcommon/...` names live in the Force common effect packs and
need an OB common-resource mapping (`common-resources.md`).

## 9. IBMB -> OB EFXBN conversion table

OB target blocks: see `aleo-to-efxbn.md` section 2 (`SEfxElementData`, 880 bytes). Only what is
proven above can be converted today.

| IBMB concept | OB EFXBN | Status |
|---|---|---|
| file, `duration_frames`, negative = loop | effect loop, lifetime of the root emitter | mappable (E1) |
| global params 0-3 (cull, near, far) | none (OB culls by bounding sphere `boundingSphereInfo`); cull size -> `boundingSphereInfo` radius | approximate |
| global params 5-7 (fade out, frames, alpha fade) | `delete_settings`, `fadeTimeBase` (`aleo-to-efxbn.md` 7.2) | mappable, rule untested |
| global params 8-10 (scale X/Y/Z flags) | effect scale | open |
| type 0 node (children, schedule) | type-9 emitter wrapper + type-6 null particle (`level`, `childIndexArray`) | structure mappable |
| schedule: `life + life_extra` | `lifeTimeBase` / `lifeTimeRandom` | mappable |
| schedule: waves (`wave_*`, `rate_divisor`, `spawn_mult`) | `numEmit`, `intervalBase`, loop / burst bits of `actionFlags` | derivable from the formula in section 6 |
| `delay_a + delay_b` | `delayEmitTimeBase` | mappable |
| keyed schedule (20-byte keys) | no curve for counts in EFX (curve -> scalar, as for ALE `w7 -> w8`) | lossy |
| type 6 node, model name = `eff_common_plane_*` | billboard (type 1) under a type-9 emitter | name rule E2; sizes need the open curves |
| type 6 node, other model | model particle (type 3), `nudHandle` = CRC of the converted model (BR3M -> NUD needed) | needs BR3M converter |
| type 6 texture names (`+0x4B0`, `+0x4C0`) | `SEfxTextureParameter` (`colorTextureParameterIndex[2]`), GXT -> nutexb | mappable |
| flip-book table (weight, u, v, du, dv) | `uv_pattern_type` 2 / 3 with a cell grid, per-frame UV rectangles | structure proven, UV units unverified |
| vec3 / scalar curve arrays | `EfxElementKeyArrayInfo` key arrays (percent of life, linear) | blocked until section 7 item 1 is solved; interpolation codes 1 / 2 / 3 -> linear is a loss for any non-linear code |
| type 7 | strip (type 5), `stripSegment*` | role E3 only |
| type 2 with `@backbuffer0` | OB type-10 post effect or UV-distortion texture parameter | no proven equivalent |
| type 2 / 3 other, type 9 | none proven | open |
| blend mode, culling, z flags, billboard mode, colour, size, speed, gravity | `blendState`, `cullingType`, `zTest/WriteEnable`, `actionFlags`, `colorR..A`, `sizeBase`, `speedBase*`, `worldGravityAccel` | all in the unnamed scalars / curves |

No OB equivalent (so far): curve interpolation modes other than linear, the per-node 24-byte
parameter arrays (empty), the global culling / clipping parameters as separate fields, the
`@backbuffer0` screen texture on a normal element.
