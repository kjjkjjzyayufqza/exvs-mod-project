# AGE-2 凤凰浮游炮挂接

**Status:** E1 source/compiled/pack and matrix verification passed; E2 OB27 native
ABI checked; installed locally, E3 in-game presentation untested.
Scope is fourteen mounted parts, without funnel launches or firing. The user's
latest request authorizes this previously deferred stage.

```text
H  Fourteen distinct SHLL part keys sharing the imported funnel resource can
   attach to the fourteen existing body_px PHX locators during form 4.
P  Entering phoenix shows seven funnels on each pod, at authored scale and
   orientation. Shared equipment rebuilds retain all fourteen; leaving phoenix,
   interruption, result and respawn clear them and restore the destination body.
F  Missing/duplicated/oversized/misoriented funnels, disappearance after an
   equipment rebuild, separation from a moving pod, persistence outside phoenix,
   or a new load crash refutes H.
```

## Identity and resource audit

- Edit the current `E:/XB/mod/040msc/033gndage_002gnage2_001/2.c`, SHA-256
  `e46dc6ee53b47f7e4b20eb4470a6cf192663b426a5459cc98a01fd58c9dca719`.
  Its compiled baseline is
  `05c0f692688ebd4963c9443e4189bde0faeb75f1f7b46ad3d2a39960dc3087a0`.
- SHLL has 30 records; record 29 is `0x4c4e4631`, type 3, model/helper 18.
  Keep it as the first instance and append thirteen aliases sharing its other
  seven fields. Preserve all prior records and resource ordering.
- The 14 parent JNTT keys `0xf0000055` through `0xf0000062` resolve to
  `PHX_funnel01_L`, `01_R`, ..., `07_L`, `07_R`, skeleton indices 85–98.
  These are registered lookup keys, not proprietary name hashes or bone indices.
  The supplied FBX and converted skeleton parent them to `MUNE1`, while each pod
  is fully weighted to `ATH_IP_KARM_L/R` (bones 52/69). These different motion
  owners would separate when the arms move. Reparent only the fourteen locators
  to their side's pod bone, computing `inverse(newParentWorld) * oldJointWorld`
  so every rest position/orientation stays fixed. Preserve the first 85 bones,
  bone indices, JNTT keys, meshes, helper constraints and original FBX files.
  The derived nusktb must be retained/reapplied after future body FBX exports.
- OB27 `sys_4B` handler `0x14067f620` case 2 accepts child SHLL ID, **parent**
  joint key, motion ID, optional explicit parent SHLL ID. Registration loader
  `0x140629dd0`/`0x14062a3e0` permits different keys sharing model/helper slots.
  Missing child or motion registration is unsafe. `0x140614430` stores the
  supplied parent pointer/key; it does not calculate a bone-name hash.
- The ordinary `0x4094b0f4` weapon clip contains translated/rotated `GBL_RT`
  and `STICK` nodes, while the imported funnel uses `PX_GBL_RT` and `stick`.
  Do not rely on unmatched nodes or reuse those weapon offsets. A dedicated
  single-frame attachment clip explicitly holds root/stick at identity; shoot/end
  retain their original local bind offsets. Replacing the root's 100x rotated
  bind transform with identity maps its raw mesh back into authored locator
  space. Keep the supplied FBX and all funnel model/helper files unchanged.

## Lifecycle and ownership

| Path | Existing ownership | Funnel change |
| --- | --- | --- |
| Phoenix entry | Select px, set form 4, call `func_891(1)` | Attach after assembly |
| Equipment changes | Only `func_891` calls `func_892`–`func_900`; each clears all parts | Attach at dispatcher tail, guarded by form 4 and px |
| Normal / TR / interruption / flight | `func_1182`–`func_1185` clear all parts and restore body/form | Existing clear owns cleanup |
| Respawn / result | Restore through `func_1182` | Existing clear owns cleanup |
| Tick | Native body animation and parent joint transforms | No polling, latch, or repeated per-frame spawn |

No new globals, callbacks, action phases, vernier changes, shoulder reattachments,
or projectile resources. The motion pool gains one direct first-group Item;
validate both flat and parsed hierarchy and the packed representation.

## Rejected assumptions and lessons

The first folder-order inspection suggested old SHLL indices were wrong. An
in-memory comparison with the original OB27 archive showed the first 28 records
and original model order already agree. That hypothesis was rejected **before
editing**; do not renumber old resources based on filenames or helper order.
This is a corrected static assumption, not an E3- game failure.

The installed `ssbh_data_py` reads Anim 1.2 but its writer rejects that version;
its `AnimData` also lacks the project Rust API's `name` field. Do not write Anim
2.0 as a substitute. The staged clip preserves the stock 1.2 container and held
property streams, relocates the two node/header strings by their verified
relative pointers, and replaces only root held rotation/translation. Inspect the
result with the project reader before compiling. Those preparation errors did
not modify any source asset or installed pack.

Final parent/skin audit exposed the `MUNE1` versus pod-bone ownership mismatch
after an initial staged version had passed reference checks. The initial version
was locally deployed, then refined before task completion. No in-game outcome
was observed, so this is a static design correction, not an E3- result. The
additional variable is the fourteen locator parents only; the mount IDs and
clip stay unchanged. Static verification must prove unchanged world bind poses
and, under an arbitrary parent rotation, identical pod-relative locator matrices.

Inspection evidence, proprietary native output, backups, staging and validation
belong in ignored `tmp/exvs2-json/age2-phoenix-funnels/`. Do not unpack FHM2D again
or include publisher material in git. Record final artifact hashes and actual
validation below after building. Runtime evidence remains pending until a game run.

## Final implementation and verification

The template `0x4c4e4631` plus thirteen appended IDs through `0x4c4e463e` share
one model/helper at 18/18. Original 30 record bytes are unchanged, count becomes
43. Parent keys are `0xf0000055`–`0xf0000062`, seven per side. The dedicated
Anim 1.2 action is `0x281d90ff`, Item `unk1=ff901d28`.

Only `func_891` gains a call; appended `phoenix_attach_funnels` compiles as
`func_1218`. Removing that call/helper/comments recovers every original
function's token stream. Globals and original exit/respawn clears are unchanged.
The resulting 14 native calls have distinct child IDs and explicit px parent.

The additional px skeleton change only reparents fourteen locators to bones
52/69. All first 85 bone records and all 99 world bind matrices were verified
unchanged within float precision. Synthetic parent rotation preserves each
pod-relative mount matrix. Funnel inverse-bind bounds match its supplied FBX:
`[-0.848074,-0.662304,-0.430000]` to `[0.848073,8.923908,0.430000]`.
This is mathematical/static evidence, not a rendered in-game result.

Legacy compiler/decompiler, AI-block, opaque-pointer and action-shape gates
passed. Flat/parsed/source and packed structure checks passed for all three
packs. Every source payload and ordered semantic Item reference was compared
after packer index remapping. From the user's current unpacked source, only SHLL
and px nusktb change in character, only 2.dscex changes in MSC, and one motion is
added with every old clip preserved. Logical fileIndex gaps remain intact.

| Installed pack | Payloads | SHA-256 |
| --- | --- | --- |
| `0xDDD3E2A3.fhm2d` | 183 | `2deb2b0b9adf43ce8b5ab3e490e3b10edf917411669014b1ccd56d98209f6474` |
| `0x53B845B2.fhm2d` | 3 | `0127e88a524507deb054f7d0d5481e3e3e89e70867ee1b893ec0aaff76af19eb` |
| `0xF315CA20.fhm2d` | 711 | `bee66d5132a317d4e0811f602a1d4a11ac021f7251cd6dde2c16f346630bc758` |

Installed under `E:/OBHK0.3_v27/data/x64/mod/`; scoped source assets updated under
`E:/XB/mod/`. Writes were staged and read back by content hash. Final MSC source
SHA-256 `f39c07b1a9e228d7ab5dbc30e44ba338e8c35e605ffe1dbbfbd622c88c86e28e`,
compiled SHA-256 `d60f68e29def9dbda3dd4c8b362a2ae38d7559b27fcf7f560692494172b1c696`.

Reproduce the artifact verification:
`python tmp/exvs2-json/age2-phoenix-funnels/verify.py`.
Machine-readable evidence is `verification.json`, identity/readback record is
`deployment.json`, original backups are in `before/` under the same directory.
Restore all three original game packs together to roll back runtime files. To
roll back sources, restore `2.c`, `2.dscex`, `shell.shl`, `px.nusktb`, and
`motion_structure.json` to their original paths, and remove only the newly added
`0/0/phoenix_funnel_mount.nuanmb`. Keep the user's imported funnel model/sidecar.

In-game checklist: enter from modes 1 and 2; count seven per pod; check scale,
axis and arm following; attack/reassemble; interrupt/down; exit to original
forms; die/respawn. Record any failure against H/P/F before another behavioral
change. No firing/launch stage was implemented.

## 挂接深度微调分析（2026-10-24，仅记录，未实施）

**Status:** E1 当前 MSC、JNTT、骨架与挂接动作已核对；E2 原生平移 ABI 已核对；
偏移方案未写入 MSC，未编译、打包或实机验证。用户要求保留当前实现，只记录分析。

用户反馈浮游炮已能显示，法线问题解决后，感觉挂接位置稍深，希望以后可以沿每门
浮游炮的方向往外拉一点。这个现象不直接证明 `PHX_funnel*` 挂点做错；挂点与部件
原点对接后的插入深度可以通过 MSC 的部件局部平移调整。只调深度时先保留现有角度。

### 当前资源与坐标依据

- 14 个实例仍为 `0x4c4e4631`–`0x4c4e463e`；父机体为 px `0x58505831`。
- **重新导入后的当前** `models/phoenix_funnel/phoenix_funnel.jnttbl` 为 JNTT v1，
  count 4、flag 0，键 `0/1/2/3` 分别映射 `PX_GBL_RT/stick/shoot/end`。
  因此对浮游炮根骨做 `sys_47` 平移时使用键 **`0`**。此前导入版本的
  `0xf0000000` 等自定义键不能继续照抄；后续重导出后应重新核对 JNTT。
- `sys_4B` 中的 `0xf0000055`–`0xf0000062` 是 **body_px 的父挂点键**，
  与 `sys_47` 要操作的浮游炮自身根骨键属于不同模型。
- 当前挂接动作 `0x281d90ff` 在 `PX_GBL_RT` 与 `stick` 上使用 identity
  rotation/scale 和零平移。当前 14 个父挂点的局部 +Y 轴沿各自向外展开方向。
  例如 01_L 的静态 +Y 方向约为 `(0.9792,-0.2031,0)`，01_R 为
  `(-0.9792,-0.2031,0)`；左右镜像由挂点方向承担。
- OB27 `sys_47(0x11)` 分支 `0x14067cf63` 将有符号整数 XYZ 乘以
  `0.01`（常量地址 `0x141b4e828`，原始字节 `0a d7 23 3c`），解析目标
  模型后经 `sub_1403349c0` 写入平移通道。`0x10` 是旋转，`0x11` 是平移。

### 后续实施写法示例

下例只是记录，没有应用到源文件：

```c
sys_4B(0x2, 0x4c4e4631, 0xf0000055, 0x281d90ff, 0x58505831);
sys_47(0x11, 0x4c4e4631, 0, 0, 50, 0, 0);
```

第二行在第一门实例的根骨上沿局部 +Y 平移 `50 * 0.01 = 0.5` 个游戏单位；
末尾 0 沿用原脚本立即应用的调用形状。初次试验建议只选一门，用 `25` 或 `50`
检查方向和深度，确认后再扩展到 14 门。按当前坐标分析，左右可使用相同正值，
无须分别改成世界 X 正负；最终方向和距离仍以实机结果为准。

如果以后实施，写入 `phoenix_attach_funnels()` 内、每条 `sys_4B` 之后，
继续由现有 form 4/px 条件保护。共享装备重组会清除并重挂部件，因此偏移也应
随每次重挂重新应用；不需要新增每帧 writer，也不需要改模型或父挂点。
退出和重生继续沿用已有部件清理。此次没有修改模型、MSC、动作或任何游戏包。
