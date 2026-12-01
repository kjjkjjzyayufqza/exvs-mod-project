# 33002001 Gundam AGE-2 Normal — body 形态与头/胸拆件

**Status:** E1 source-pinned（2026-10-22，shell / nusktb / numshb / `2.c` 对读）；玩家可见结果未实机，不得标 E3
**Phoenix mode:** E1 source edit（2026-10-24）。动作包层级已修复、重打并部署，凤凰模式行为待实机复测。见「动作包加载失败与修复」。
**Phoenix weapons:** 2026-11-02 完整设计范围的脚本、参数和插件已构建部署（E1/E2，未实机验收）。主射、五向副射、特格、左右入场与后觉醒技的当前状态见[实现记录](../../../agent-sessions/2026-11-02-age2-phoenix-weapons.md)；下方旧武装大纲保留为历史记录，现行规格以 `phoenix-weapons/` 各页及本轮作者选择为准。
**Phoenix body:** 2026-10-24 已部署：形态 4 使用现有 `body_px`，shell ID `0x58505831`。切换及动作表现待实机。
**Kind:** unit model + MSC shell 形态（`033gndage_002gnage2_001`）
**Date:** 2026-10-22；凤凰模式补记 2026-10-24

上级入口：`python tools/msc_research_catalog.py --match "age-2"`。
本页只记录已经对过文件的结构。`sys_4B` / `sys_47(0x12)` 的引擎含义沿用
`docs/exvs-msc-syscall-4b-notes.md`，那份笔记的 ABI 不在本页重证。

## 结论分级

| 结论 | 等级 | 依据 |
|------|------|------|
| 三套 body 都是 shell type 0 主机体，id 分别是 `0x6ABAC5E0` / `0x2B87E06B` / `0x7CF2E25E` | E1 | `shell_033gndage_002gnage2_001.shl` 28 条记录，文件夹序与 structure JSON 尾部 nuhlpb 名单一致 |
| `2.c` 用 `sys_4B(0, id)` 切换当前主机体，并把 id 写入 `global20`；`global143` 由 `func_1182`–`func_1185` 写成 0/1/2/3 | E1 | `E:\XB\mod\040msc\033gndage_002gnage2_001\2.c` |
| `body_normal` / `body_db` / `body_tr` 的 `ATAMA`、`ATH_HEAD` 没有蒙皮顶点 | E1 | `exvs2_json inspect` 的 `boneInfluences`；这三根骨不在影响列表里 |
| 头壳在 `wep_head00`（881 顶点，全在 `STICK`）；胸甲在 `wep_mune200`（974 顶点，全在 `STICK`） | E1 | 同上，外加各自 `nusktb` 骨名 |
| 人形态 body 上还有脖子和胸口内框：`KUBI` 20 顶点，`MUNE1` 122，`MUNE2` 64 | E1 | `body_normal` 与 `body_db` 的 dominant 计数 |
| `body_tr` 把普通皮 `ATH_S_NO_*` 和双炮皮 `ATH_S_DB_*` 放进同一个模型的两个网格 | E1 | 122 骨名单 + 两个 mesh object 的主导骨 |
| `func_1186` 对 `body_db` 调用的那组 `sys_47(0x12)` 骨哈希，只存在于 `body_tr.jnttbl` | E1 | 22 个哈希对三份 jnttbl 的命中数：normal 0，db 0，tr 22 |
| 常驻装配 `func_892`–`func_900` 不挂 `wep_head00` / `wep_mune200` | E1 | 这两个 id 在 `2.c` 里的 `sys_4B(0x2, …)` 只有后面列出的几处 |
| 进游戏后待机能看到头和完整胸甲 | 未证 | 需要实机。本页不把「拆件」写成「画面上没有头」 |

`db` 在文件名、`wep_katadb`、`wep_tdodz`、`wep_db00` 和武器图标 `twin_dodscannon` 之间一致，读作 Double Bullet。
`tr` 与武器图标 `transform`、以及 `func_1183` 切到另一套骨架一致，读作变形。这两个词是命名归纳，不是实机招式名。

## 资产位置

| 项 | 路径 |
|----|------|
| 角色包 | `E:\XB\mod\002chara\033gndage_002gnage2_001` |
| structure | `E:\XB\mod\002chara\033gndage_002gnage2_001_structure.json` |
| MSC | `E:\XB\mod\040msc\033gndage_002gnage2_001\2.c` |
| 仓库里已有的角色 id 标签 | `33002001`（`docs/mbon-gvs/pilot-voice-port.md`、任务表）。本页没有重解 `characterid_*.bin` |

同系列另一套研究是 AGE-FX：`docs/msc-research/units/33004001-age-fx/README.md`。不要把 FX 的外部 Param 桥接到 AGE-2。

## Shell 槽

`SHLL` version `100`，原版 28 条，当前 mod 添加 `body_px` 后为 29 条，每条 `0x20`。`folder` 是 structure 里的模型序，不是 Windows 文件名排序。
type 0 是主机体。type 1 是无生成描述的零件。type 3 是零件加生成描述。type 6 是 `wep_charges00`。

2026-11-28 更正：`folder` 是模型在包里的位置（structure 树顺序），名称按这个位置重新对过，旧表的名称整体错位。
包里的模型顺序是 `body_normal`、`body_db`、`body_tr`、`wep_hdodz`、`wep_tdodz`、`wep_saber`、`wep_katanomal`、
`wep_katadb`、`wep_charges00`、`wep_hand_goo00r`、`wep_hand_goo00l`、`wep_hand_par00r`、`wep_hand_par00l`、
`wep_toumei_hit`、`wep_mune200`、`wep_head00`、`wep_db00`、`body_px`、`phoenix_funnel`（body 三个文件夹的骨数 85 / 84 / 122
与下文 body_normal / body_db / body_tr 的描述一致）。按位置对出来的名字和原版 2.c 的挂点全部吻合：`0x28D087A0` 挂
`ATH_TE_R`（步枪），`0x950B65A2` / `0x0C023418` 挂 `ATH_KATANOMAL*`（肩甲），`0x9869C488` / `0x6266F9EB` 挂 `TE_R` /
`TE_L`（握拳手），`0x9AAAB568` 挂 `ATH_MUNE2`（胸甲），`0x41D6B045` 挂 `ATH_HEAD`（头）。所以模式 2（`global143 == 1`，
`0x2B87E06B`）是 `body_db`，飞行（`0x7CF2E25E`）是 `body_tr`。下文各节在这次更正之前写成，仍按旧名称称呼这些 id，
读的时候以本表为准。

| idx | model id | type | folder | unk1 | 名称（按包内位置） |
|----:|----------|-----:|-------:|-----:|------|
| 0 | `0x6ABAC5E0` | 0 | 0 | 0 | `body_normal` |
| 1 | `0x2B87E06B` | 0 | 1 | 0 | `body_db` |
| 2 | `0x7CF2E25E` | 0 | 2 | 1 | `body_tr` |
| 3 | `0x28D087A0` | 3 | 3 | 0 | `wep_hdodz`（右手步枪） |
| 4 | `0xA138CAEF` | 3 | 4 | 0 | `wep_tdodz` |
| 5 | `0x38319B55` | 3 | 4 | 0 | `wep_tdodz` |
| 6 | `0x65E49167` | 3 | 5 | 0 | `wep_saber` |
| 7 | `0xFCEDC0DD` | 3 | 5 | 0 | `wep_saber` |
| 8 | `0x950B65A2` | 1 | 6 | 0 | `wep_katanomal` |
| 9 | `0x0C023418` | 1 | 6 | 0 | `wep_katanomal` |
| 10 | `0x695DDF25` | 1 | 7 | 0 | `wep_katadb` |
| 11 | `0xF0548E9F` | 1 | 7 | 0 | `wep_katadb` |
| 12 | `0xE8DDD3B0` | 6 | 8 | 0 | `wep_charges00` |
| 13 | `0x9869C488` | 1 | 9 | 0 | `wep_hand_goo00r`（右拳） |
| 14 | `0x6266F9EB` | 1 | 10 | 0 | `wep_hand_goo00l`（左拳） |
| 15 | `0x986A548B` | 1 | 11 | 0 | `wep_hand_par00r`（右手张开） |
| 16 | `0x626569E8` | 1 | 12 | 0 | `wep_hand_par00l`（左手张开） |
| 17 | `0x8BEAF04B` | 1 | 5 | 0 | `wep_saber` |
| 18 | `0x158E65E8` | 1 | 5 | 0 | `wep_saber` |
| 19 | `0x998168C8` | 1 | 13 | 0 | `wep_toumei_hit` |
| 20 | `0x9AAAB568` | 1 | 14 | 0 | `wep_mune200`（胸甲） |
| 21 | `0x41D6B045` | 1 | 15 | 0 | `wep_head00`（头） |
| 22 | `0x4596DC47` | 1 | 16 | 0 | `wep_db00` |
| 23 | `0xBF99E124` | 1 | 16 | 0 | `wep_db00` |
| 24 | `0x8E94B994` | 1 | 6 | 0 | `wep_katanomal` |
| 25 | `0x179DE82E` | 1 | 6 | 0 | `wep_katanomal` |
| 26 | `0x06BBBC35` | 1 | 7 | 0 | `wep_katadb` |
| 27 | `0x9FB2ED8F` | 1 | 7 | 0 | `wep_katadb` |
| 28（mod） | `0x58505831` | 0 | 17 | 0 | `body_px`，helper slot 17 |

同一文件夹可以有多条 shell id。挂零件时用的是 id，不是文件夹名。

## 三套主机体

`func_1182`–`func_1185` 都会先 `sys_4B(0x3)` 清掉当前挂件，再 `sys_4B(0, id)`。

| 函数 | 激活的 body | 写入的 `global143` |
|------|-------------|-------------------|
| `func_1182` | `body_normal` | `0` |
| `func_1183` | `body_tr` | `1` |
| `func_1184` | `func_1178()` 为真时 `body_normal`，否则 `body_tr` | 对应写成 `0` 或 `1` |
| `func_1185` | `body_db` | `func_1178()` 为真时 `2`，否则 `3` |

`global143` 的读取：

| 函数 | 条件 |
|------|------|
| `func_1176` | `== 0` |
| `func_1179` | `== 1` |
| `func_1177` | `== 2` |
| `func_1180` | `== 3` |
| `func_1178` | `0` 或 `2` |
| `func_1181` | `1` 或 `3` |

因此脚本里的四态是：`0` 人形态普通，`1` 变形，`2` 从人形态进入的 Double Bullet，`3` 从变形进入的 Double Bullet。
`func_1184` 是退出 `body_db` 的回程：人形态侧回到 `body_normal`，变形侧回到 `body_tr`。
`func_1182`–`func_1185` 仍然只写 0/1/2/3。2026-10-24 的凤凰模式在 `func_1182()` 之后另写 `global143 = 4`，见下一节。

### `body_normal` 与 `body_db`

两套都是人形态骨架（`GBL_RT`、`CENTER_RT`、四肢、`MUNE1`/`MUNE2`、`KUBI`、`ATAMA`、`ATH_HEAD`）。

- `body_normal`：85 骨，1 个网格，4056 顶点。有 `ATH_HDODZ`。
- `body_db`：84 骨，2 个网格（1348 + 3264 顶点）。没有 `ATH_HDODZ`。膝部是 `ATH_OR_KOUL/R`，normal 上对应位置是 `ATH_IP_KOUL/R`。

`body_db` 的 shell `unk1` 是 1。另外两套主机体的 `unk1` 是 0。

### `body_tr`

122 骨。人形态的 `MUNE1`/`MUNE2` 换成单根 `MUNE`。多出来的是 `REAR_ARM_1/2`、`SIDE_ARM_L/R`、成对的腿，以及肩上的两套皮：

- 普通皮：`ATH_S_NO_*`、`KATA_NML_*`。第一个网格 6608 顶点，主导骨是这套。
- 双炮皮：`ATH_S_DB_*`、`ATH_DB_L/R`、`ATH_TDODZL/R`、`ATH_SHOT_DODZ1/2`。第二个网格 3492 顶点。

`KUBI` 在普通皮网格上有 84 个主导顶点。`MUNE`、`ATAMA`、`ATH_HEAD` 没有蒙皮。

`func_1186` 在 `sys_4B(0x1) == 0x7CF2E25E`（当前主机体是 `body_db`）时，对一组骨哈希调用 `sys_47(0x12, 0x7CF2E25E, hash, …)`。
这 22 个哈希（`0xAAE5E1B6`、`0xF4147FE3`、`0x7FFF62B4` 等）全部落在 `body_tr` 的 `ATH_S_DB_*` / `ATH_S_NO_*` 上，`body_db.jnttbl` 和 `body_normal.jnttbl` 一条都没有。
不要把这段写成「已经隐藏了 body_db 上的双炮皮」。哈希和目标模型对不上。实机是否忽略缺失哈希，本页没有测。

## 头和胸为什么不在 body 网格里

body 保留挂点骨，壳被拆成刚性零件。零件骨架只有 `GBL_RT` + `STICK`（胸甲另有三个喷口骨），顶点全部绑在 `STICK`。

| 零件 | 骨 | 网格 | 顶点 |
|------|----|------|-----:|
| `wep_head00` | `GBL_RT`, `STICK` | 2 | 38 + 843 |
| `wep_mune200` | `GBL_RT`, `STICK`, `ATH_V_BACK_L`, `ATH_V_BACK_N`, `ATH_V_BACK_R` | 2 | 18 + 956 |

`wep_mune200` 的喷口骨没有顶点。956 个胸甲顶点都在 `STICK`。

只打开 `body_*` 时，脖子以上没有头壳。人形态胸口能看到的是 `MUNE1`/`MUNE2` 那一圈内框，不是 `wep_mune200` 那块胸甲。

### 脚本实际挂在哪

`func_891` 按 `global143` 和参数选常驻装配。`arg0 == 0` 时：`func_1176` → `func_892`，`func_1179` → `func_893`，`func_1177` → `func_894`，其余 → `func_895`。
`arg0 == 1` 只分 `func_896` / `func_897`。`arg0` 为 2、3、4 分别进 `func_898`、`func_899`、`func_900`。

`func_892`–`func_900` 的原形态装配会挂手、肩和 `wep_hdodz`。按后续用户要求，凤凰形态 4 会跳过普通肩 `wep_katanomal` 及其专用效果/动作调用，详见「凤凰普通肩甲排除」。它们不挂 `wep_head00`，也不挂 `wep_mune200`。
2026-11-21 作者：凤凰不需要右手枪。射击装配 `func_892` 把 `0x28D087A0` 挂到 `0x19`（`ATH_TE_R` 右手挂点），格斗装配 `func_896` 把它收到 `ATH_HDODZ`（`0xB29661BE`）；形态 4 两处都不挂（E1，已部署，待实机）。按挂点位置判断它是右手枪，表里的 `wep_katadb` 只是提取器给的文件夹名。
人形态普通装配 `func_892` 把 `wep_hdodz`（`0x41D6B045`）挂到 `body_normal` 的 `ATH_HEAD`（jnttbl 哈希 `0xBB41A17C`）。头骨上的常驻零件是步枪，不是头壳。

`wep_head00`（`0x998168C8`）在格斗 `func_1074` 里挂到 `CENTER_RT`（`0x1`）并缩到 1%。形态 4 的 `func_892` / `func_896` 曾把它挂到 `ATAMA`（`0xE`）并保持 100% 缩放。2026-10-24 作者实机：待机仍然不锁敌人，这是 E3-。被看着的脖子蒙在 `KUBI` 上，`KUBI` 是 `ATAMA` 的父骨，子壳转不动它。详见 [待机瞄准记录](../../../agent-sessions/2026-10-24-age2-phoenix-idle-aim.md)。把字段 `0x17` 改发成 `0`、脚本里的 `global143` 仍保持 `4`，并已核对打包进去的 `0.bscex` / `2.dscex` 就是这次编译结果。作者实机：头是一样的，待机仍然不锁敌人。这是 E3-，登记 N4。
三套 body 的哈希 `0x1` 都是 `CENTER_RT`。下一行是 `sys_47(0x12, 0x998168C8, 0x1, 0x1, 0x1, 0x1, 0)`。
`wep_head00` 自己的哈希 `0x1` 是 `STICK`。按 syscall 笔记，`sys_47(0x12)` 的 `0x64` 是 100% 缩放，所以这里写成 1%。
这是 `func_1072` → `func_1074` 这条格斗链上的一次性挂载。待机头是不是这块网格，要实机看。

`wep_mune200`（`0x626569E8`）出现在 `func_1020`、`func_1034`、`func_1174`。三处都先 `sys_4B(0x3, 0x6266F9EB)` 卸掉 `wep_toumei_hit`，再 `sys_4B(0x2, 0x626569E8, 0x8, 0x4094B0F4)`。
哈希 `0x8` 随当前 body 变化：人形态是 `TE_L`，变形是 `REAR_ARM_2`。

## 人形态小哈希

`body_normal.jnttbl` 里脚本直接写的小整数。`body_db` 的 `0x00`–`0x1B` 同名；骨序号差 1，因为 db 少了 `ATH_HDODZ`。`body_tr` 的同号哈希是另一套骨，不能拿去套人形态。

| 哈希 | `body_normal` | `body_tr` |
|------|---------------|-----------|
| `0x1` | `CENTER_RT` | `CENTER_RT` |
| `0x3` | `MUNE1` | `MUNE` |
| `0x4` | `MUNE2` | `KUBI` |
| `0x5` | `SAKOTSU_L` | `ATAMA` |
| `0x8` | `TE_L` | `REAR_ARM_2` |
| `0xC` | `TE_R` | `HIZA_L_2` |
| `0xD` | `KUBI` | `ASHI_L` |
| `0xE` | `ATAMA` | `ASHI_L_2` |
| `0x18` | `ATH_TE_L` | `SIDE_ARM_R_2` |
| `0x19` | `ATH_TE_R` | `SAKOTSU_L_1` |

`body_normal` 的具名挂点：`ATH_HEAD = 0xBB41A17C`，`ATH_MUNE2 = 0xC9636C28`，`ATH_HDODZ = 0xB29661BE`，`ATH_KATADB0 = 0xB2CF3C4F`，`ATH_KATADB1 = 0xC5C80CD9`，`ATH_KATANOMAL0 = 0x37BCFD47`，`ATH_KATANOMAL1 = 0x40BBCDD1`。
`body_db` 的 `ATH_HEAD = 0x9CE95407`，`ATH_MUNE2 = 0x0E936C69`。`body_tr` 的 `ATH_HEAD = 0x15B11124`。

## 其它零件（骨名，E1）

| 文件夹 | 骨 | 文件名指向的东西 |
|--------|----|------------------|
| `wep_katanomal` | `HANE_NEMOTO00/01`, `ATH_HANE00/01` | 普通肩甲 |
| `wep_katadb` | `ARM00/01`, `ATH_GRAPPLE`, `ATH_STRIP`, `ATH_SHOT_TDODZ`, `ATH_S_TDODZ`, `ATH_TDODZ` | 双炮肩 |
| `wep_hdodz` | `ATH_OR_GRIP`, `ATH_OT_UNDER`, `ATH_SHOT` | 超 DODS 步枪。武器图标有 `hyper_dodsrifle` |
| `wep_tdodz` | `ATH_OR_GRIP`, `ATH_SHOT` | 双 DODS 炮管 |
| `wep_db00` | `GBL_RT`, `STICK` | 双炮附加件 |
| `wep_saber` | `ATH_GRAPPLE`, `ATH_STRIP` | 光剑 |
| `wep_hand_goo00l/r` | `GBL_RT`, `STICK` | 握拳手 |
| `wep_hand_par00l/r` | `GBL_RT`, `STICK` | 张开手 |
| `wep_toumei_hit` | `GBL_RT`, `STICK` | 透明判定片 |
| `wep_charges00` | `ATH_V_BACK` | 蓄力体 |

肩甲网格不在三套 body 里。body 上的 `ATH_KATANOMAL*` / `ATH_KATADB*` 是挂点。

## 凤凰模式（mod，2026-10-24，E1，未实机）

模式 1 是 `global39 == 0` / `global143 == 0` / `body_normal`。模式 2 是 `global39 == 1` / `global143 == 1` / `body_tr`。飞行是 `global143` 2 和 3，壳是 `body_db`。凤凰模式是新的 `global143 == 4`；按用户后续要求，现已改用 `body_px` `0x58505831`。

进入：模式 1 或模式 2 的左右特射。`0.c` `func_143` 在 `global48 & 0x100` 里先测 `global2 & 0x10 || global2 & 0x20`，提交 `0x50485831`。前特射（`global2 & 0x4`）和其他方向保持原来的哈希。飞行表 `global39` 2 和 3 没有这条。

`2.c` `func_1210` 把 `0x50485831` 登记到 `special_shot_transform_phoenix_mode`。函数在 `2.c` 底部。它按 `ACTION_AC_SPECIAL_SHOT_ALT_3` 的形状走：`func_488`、`func_219(0xaddd20a2)`、`global602 = func_1096`、`func_1182()` 完成原模式 1 设置，然后清理旧挂件、写 `global20 = 0x58505831` 并 `sys_4B(0, global20)` 选 px。随后写 `global143 = 4`、再 `func_1212()`、`func_891(0x1)`、`sys_4A`、`callFunc3(special_shot_transform_phoenix_mode_tick)`。tick 只调用 `func_489`。`func_95` 的后三个参数与前特射相同：`0x1, 0x2, 0x8`。

`func_1176` 把 4 当成模式 1，所以 `func_891(0x1)` 挂 `func_896`。`func_1178` 也包含 4，所以继承来的 `func_1185` 仍选飞行形态 2。待机哈希不由这个谓词决定。`func_1212` 只在 `global143 == 4` 时写凤凰待机表，然后 return。形态 0 和 1 的表没有改。`func_1164` 在形态 4 仍播放 `0x7657eb1e`（`striker_sht_air_fr`，不在下面 28 条里）。`func_1208` 只在形态 0 写 `global152 = 1`。形态 4 和飞行形态一样写 `0`。取消表本来就是先写满 8 格再改 1/2/3，第 4 格留下模式 1 的值，`func_208` 等已经按 `global338` 读形态 4。

凤凰模式自己的按键表是模式 1 的原表，没有左右特射入口。左右、中立、后都落到原来的其他特射 `0x9a66ad8e`。前特射仍是 `0xb7e9d489`。这两条都会进模式 2：前特射立刻 `func_1183`，其他特射在帧 `0x258`。这是沿用模式 1 动作的结果，不是单独做的返回键。

飞行按钮：`0.c` `func_72` 在 `global39 == 4` 时直接 `return 0`，连按变形不会交出 `0x9475130e`。没有改 `func_450`。

重生：`func_880` 调用 `func_1182`，`global143` 回到 0。凤凰模式不跨重生保留。

```text
H  模式 1 或模式 2 按住左或右再按特射后，进入一组与模式 1 相同的按键，并且连按变形不会开始 0x9475130e。
P  进入时播放模式 1 前特射那套前进突击的音效和动作，机体停在 body_normal。模式 1 与模式 2 的前特射仍互换。中立和后特射不变。凤凰模式里连按变形没有飞行。
F  左右特射仍然打出原来的其他特射，或凤凰模式里连按变形仍然进到 body_db，或模式 1 的其他按键变了，则 H 不成立。
```

沿用模式 1 特格 `ACTION_BC_SPECIAL_MELEE` 时，`func_927` 仍会调用 `func_1185`。`func_1178` 含 4，所以这条共享特格会离开凤凰模式，进入形态 2（模式 1 的飞行）。没有另写特格。玩家若要凤凰模式完全没有飞行，需要再改这条共享动作。

## 凤凰模式武装大纲（最终目标，2026-10-24，仅记录）

这是作者指定的最终玩法。上面的进入流程、按键表和 H/P/F 描述的是当前脚本。本节不是源码结论，也不是实机结果。未要求按本节改 MSC、动作或浮游炮资源。

模式 1 和模式 2 进入凤凰模式，只能通过左特射和右特射。左特射和右特射各有一条新动作，并在动作里射出一部分浮游炮。

| 进入键 | 动作 | 浮游炮 |
|--------|------|--------|
| 左特射 | 新动作 | 射出右手臂的 7 个。停在原地，持续照射 |
| 右特射 | 新动作 | 相反：射出左手臂的 7 个。停在原地，持续照射 |

进入凤凰之后：

| 武装 | 足止 | 浮游炮 | 其他 |
|------|------|--------|------|
| 主射 | 不足止 | 射出后留在身边，持续照射。照射很快，所以持续时间短 | 参考 fapt 全装备独角兽第三形态 modding 版的主射。弹数 4，随时间 reload |
| 左右副射 | 足止，本体播放动作 | 和下面的其他副射是同一套本体动作，浮游炮会旋转 | |
| 其他副射 | 足止，本体播放动作 | 一齐射出，留在身边，持续照射敌人 | 左右以外的副射都走这一条 |
| 特射 | 大纲未写足止 | 射出后不到身边，而是到敌人那里 | 只有一种，不再分左右前后 |

已挂在身上的 14 个浮游炮和这份开火大纲是两件事。挂接记录不包含这里的照射、旋转、弹数和 reload。

逐个武装的设计、14 门挂点的待机位置和借出架构：[phoenix-weapons/](phoenix-weapons/README.md)（2026-11-01 起，E0 设计）。
2026-11-01 作者修改了副射计划，上表的「左右副射」「其他副射」两行由 [phoenix-weapons/sub-shot.md](phoenix-weapons/sub-shot.md) 取代；
主射规则见 [phoenix-weapons/main-shot.md](phoenix-weapons/main-shot.md)。
「进入键」表的两行（射出对侧 7 个）由 [phoenix-weapons/phoenix-entry.md](phoenix-weapons/phoenix-entry.md) 取代：
2026-11-01 作者改成往侧边斜上侧翻、最高点停留、带惯性落地，翻转途中从同侧甩出 3 门排成斜直线、朝敌人方向平行照射 2 秒（阻碍）、不耗弹。
新增的后觉醒技（模式 1 / 2 用了直接变凤凰，14 门大范围轰炸）见
[phoenix-weapons/awakening-back.md](phoenix-weapons/awakening-back.md)（2026-11-01）。
上表没有特格；2026-11-01 作者新增的凤凰特格（14 门围成一圈的阻碍照射）见
[phoenix-weapons/special-melee.md](phoenix-weapons/special-melee.md)。实现时它要取代上面提到的、会经 `func_1185` 离开凤凰的共享特格。

## 凤凰待机动作（mod，2026-10-24，E1，已打包，待实机复测）

28 条与 AGE-2 同名、但二进制不同的哈鲁特 body 片段，复制到 `003motion/001hito_033gndage_002gnage2_001/0/0/`。文件名是 `phoenix_<原名>.nuanmb`，没有 `001hito_033gndage_002gnage2_001_` 前缀。MSC 哈希是这个短名的 IEEE CRC32。structure `unk1` 是该整数的小端四字节。`2.c` 写同一个整数。nuanmb 字节原样复制，内部仍是哈鲁特的片段名。

这 28 条在 `func_1212` 的形态 4 分支里替换组 `0x3` 和 `0x4` 的对应槽。地面待机补接后，两组的 `0`、`0x8`、`0x50` 与空中待机 `0x1` 共用 `0xf2f0118e`（已有的 `phoenix_kamae_sht_air_fr`），对应哈鲁特本来的地面/空中共用姿态。空中 step 槽 `0x1e`–`0x25` 仍是 AGE-2 自己的空中 step。四条防御是 body 直挂项，没有原来的剑子文件。没有复制 AGE-2 本来没有的 `runloop_sht_gnd_lf`、`runloop_sht_gnd_rt` 和四条 `spboost11a_sht_air_*`。

`func_1182` 会先把 `global143` 写成 0 再装模式 1 的表，所以进入函数在 `global143 = 4` 之后再调用一次 `func_1212`。`func_1182` 和 `func_1183` 离开时自己会装目标表。`func_1184` 先记住是不是形态 4，写回 0 或 1 之后再 `func_1212`。`func_1185` 若当时是 4，先把 `global143` 写成 0 并 `func_1212`，再按原来的逻辑进形态 2，并覆盖待机和下落为飞行哈希。进入招式本身仍走模式 1 前进突击；`func_1096` 和 `func_1009` 里的 `0x65359c4e` 没有改成凤凰哈希。

```text
H  左右特射进入凤凰模式后，这 28 个待机槽播放复制来的哈鲁特 body。模式 1 和模式 2 仍用旧哈希。经 func_1182、func_1183、func_1184、func_1185 离开后，目标表恢复。
P  凤凰待机、跳跃、地面 step、冲刺、防御的 body 是哈鲁特片段。模式 1 待机仍是 AGE-2。前特射进模式 2 后恢复模式 2 待机。防御没有武器子动作。
F  凤凰待机仍和模式 1 一样，或模式 1 待机变成哈鲁特，或离开凤凰后模式 1 或 2 还留着哈鲁特片段，则 H 不成立。
```

| 文件名 | MSC | unk1 |
| --- | --- | --- |
| `phoenix_kamae_sht_air_fr` | `0xf2f0118e` | `8e11f0f2` |
| `phoenix_jumpbgn_sht_gnd_fr` | `0xdca4c591` | `91c5a4dc` |
| `phoenix_jumpbstrise_sht_gnd_fr` | `0x9582d716` | `16d78295` |
| `phoenix_jumpbsttop_sht_gnd_fr` | `0xfc35930c` | `0c9335fc` |
| `phoenix_jumpbstfall_sht_gnd_fr` | `0x661b7a72` | `727a1b66` |
| `phoenix_landshort_sht_gnd_fr` | `0x6b419670` | `7096416b` |
| `phoenix_landlong_sht_gnd_fr` | `0x97a46b7f` | `7f6ba497` |
| `phoenix_stepbgn_sht_gnd_fr` | `0xfeb1d568` | `68d5b1fe` |
| `phoenix_stepbgn_sht_gnd_bk` | `0xfeb6b8ac` | `acb8b6fe` |
| `phoenix_stepbgn_sht_gnd_lf` | `0x1e84e99f` | `9fe9841e` |
| `phoenix_stepbgn_sht_gnd_rt` | `0x397ca708` | `08a77c39` |
| `phoenix_stepend_sht_gnd_fr` | `0xf6de9d21` | `219ddef6` |
| `phoenix_stepend_sht_gnd_bk` | `0xf6d9f0e5` | `e5f0d9f6` |
| `phoenix_stepend_sht_gnd_lf` | `0x16eba1d6` | `d6a1eb16` |
| `phoenix_stepend_sht_gnd_rt` | `0x3113ef41` | `41ef1331` |
| `phoenix_runbgn_sht_gnd_fr` | `0x589e55ec` | `ec559e58` |
| `phoenix_runbgn_sht_gnd_lf` | `0xb8ab691b` | `1b69abb8` |
| `phoenix_runbgn_sht_gnd_rt` | `0x9f53278c` | `8c27539f` |
| `phoenix_runloop_sht_gnd_fr` | `0xc5d92808` | `0828d9c5` |
| `phoenix_boostbgn_sht_gnd_fr` | `0xa0a17122` | `2271a1a0` |
| `phoenix_boostbgn_sht_gnd_lf` | `0x40944dd5` | `d54d9440` |
| `phoenix_boostbgn_sht_gnd_rt` | `0x676c0342` | `42036c67` |
| `phoenix_boostloop_sht_gnd_fr` | `0xb9fdf89b` | `9bf8fdb9` |
| `phoenix_boostend_sht_gnd_fr` | `0xa8ce396b` | `6b39cea8` |
| `phoenix_guardbgn_sht_air_fr` | `0x1828a409` | `09a42818` |
| `phoenix_guardloop_sht_air_fr` | `0x9587d8e0` | `e0d88795` |
| `phoenix_guardend_sht_air_fr` | `0x1047ec40` | `40ec4710` |
| `phoenix_guardhitbk_sht_air_fr` | `0x39f03711` | `1137f039` |

## 凤凰地面待机补接（2026-10-24，已部署，待实机）

哈鲁特 `27006001` 的动作表把地面待机 `0`、`0x8`、`0x50` 和空中待机
`0x1` 都写成 `0xc70d4747`，它指向 body 的 `kamae_sht_air_fr`。目标中已有
逐字节一致的 `phoenix_kamae_sht_air_fr`，所以复用这条，不新增重复片段。

已将形态 4、两组表的六个地面槽从 AGE-2 `0x743eab00` 改接
`0xf2f0118e`。模式 1/2 的表和退出、重生时的原表恢复保持原样。编译后的
MSC 只变六个动作 ID（24 字节），已重打 `53B845B2` 并部署；动作包仍为
原先验证过的 710 个文件。落地浮空姿态及退出/受击/重生表现待实机验证。

生命周期与资源证据、验证结果和回滚位置：
[地面待机补接记录](../../../agent-sessions/2026-10-24-age2-phoenix-ground-idle.md)。

## 凤凰主机体 body_px（2026-10-24，已部署，待实机）

当前 shell 的第 28 条记录为主机体 `0x58505831`，模型与 helper 都指向第 17
号槽，实际对应 `body_px`。该 ID 是已登记的运行时键；无需推导文件夹名哈希。
px 保留全部 84 个原主机体挂点哈希，按各自骨架对读后对应同名骨。

凤凰入口只切换一次主机体并同步 `global20`。共用装配 `func_891` 的四个骨
偏移重置改为作用于当前 `global20`，`func_887` 的既有返回路径也接受形态 4
的 px。退出/飞行/重生函数和凤凰待机表保持原样。已编译并部署 MSC 包；现有
角色包和动作包未修改。实机需核对进入、动作、受击、退出和重生。

证据、审计与回滚：[px 主机体接入记录](../../../agent-sessions/2026-10-24-age2-phoenix-body-px.md)。

## 凤凰普通肩甲排除（2026-10-24，已部署，待实机）

`033gndage_002gnage2_001_wep_katanomal` 是模型序 5，实际装配 ID 为
`0x65e49167` 和 `0xfcedc0dd`；同模型还有两个未被当前 MSC 直接使用的
type-1 alias `0x8beaf04b` / `0x158e65e8`。模型资源和 shell 记录保留。

形态 4 已屏蔽全部 16 处直接挂载，以及 32 处依附特效、两处部件动作；包括
共用装配刷新和 `func_1173` 的攻击中重新挂载路径。所有新增条件只读
`global143 != 4`，原先三处卸载保留。进入凤凰时已有清理旧挂件的步骤，退出
和重生则按原形态重新装配。已编译打包并部署，实机外观待确认。

完整审计与回滚：[普通肩甲排除记录](../../../agent-sessions/2026-10-24-age2-phoenix-no-katanomal.md)。

当前 `2.c` 在 `global143 == 4` 时跳过 `0x65e49167` / `0xfcedc0dd` 的挂载。作者实机仍看到左右手接上 `wep_katanomal`。`phoenix_detach_katanomal` 每帧再卸掉这两个 type-3 和两个 type-1 别名 `0x8beaf04b` / `0x158e65e8`。
2026-10-24 又从 `body_px` 的 numshb / numdlb 删除了 `PHX_arm_shoulder_L` 和
`PHX_arm_shoulder_R`。主网格上仍有 `ATH_S_KATAL/R` 与 `ATH_S_KATA0_L/R` 的 364 个顶点，脚本卸壳卸不掉。已从 `033gndage_002gnage2_001_body_px` 删掉这些顶点，3154 减到 2790。手臂吊舱和胫甲还在。角色包 `0xDDD3E2A3` SHA-256 `2272B29062E664105C94D559C4A3EED18E36E71B591F28B42AAF467611ADFC6F`。

**2026-11-03 还原与凤凰近战（已部署，未实机）。** 作者：左右肩（SAKOTSU 下）的模型不见了，要还原；凤凰近战能出动作，但没有光剑也打不中。

- 肩甲：`ATH_S_KATAL/R`、`ATH_S_KATA0_L/R` 都挂在 `SAKOTSU_L/R` 下，是凤凰自己的肩甲。`wep_katanomal` 其实是一对光剑柄，待机挂在腰部 KOSHI 下的 `ATH_SABER_L/R`（`0x3848955a` / `0xc247a839`），近战时移到手上 `ATH_TE_R90/L90`。`body_px` 的 numshb / numdlb 已从 `tmp/exvs2-json/age2-shoulder-neck/backup/` 的删除前版本还原：主网格回到 3154 顶点，两块 `PHX_arm_shoulder` 也回来了，其余网格逐字节相同。还原前重打旧结构，得到的包与已装包逐字节相同。新角色包 SHA-256 `9C143AE42116D8E2E33531D039568D6346CA8023C8F2E839D522EFC532C8A2FF`。
- 没有命中：模式 1 的 49 行 hitgroupiddef（近战攻击球和被击球）全写在 `body_normal`（`0x6ABAC5E0`）上。攻击球按 interaction 键激活后挂到行模型的骨上，被击球按模型索引（`docs/hitbox-research/02-hitbox-volume-engine.md` §6），所以 `body_px` 当主机体时两种球都没有。`body_px` 的 jnttbl 键 0x00–0x1B 与 `body_normal` 同名，每行已复制一份改 `modelHash = 0x58505831`。新行 id 为 CRC32(`033GNDAGE_002GNAGE2_001_BODY_PX_HIT_<源 id>`)，与本机 71 份 hitgroupiddef 的 3861 个 id 都不重复。生成脚本是 `rev2/build_params.py` 的 `build_hitgroups`。
- 没有光剑：凤凰的近战输入本来就进模式 1 的 `ACTION_B_MELEE*`。近战装配 `func_896` 和 BD 格斗 `func_1173` 现在照原版挂剑柄、点光剑 `0xe5e9618e`，并置 `phoenix_saber_attached`。`func_891` 和 `phoenix_enter_form` 清除该标志。其余 15 处依附特效改为「非凤凰，或凤凰正握着剑柄」时执行。待机装配（`func_892` 等）仍不挂剑柄。`phoenix_detach_katanomal` 握剑期间保持满缩放，type-1 别名照旧卸掉。
- 模式 2 的格斗（`*_ALT_2`）是变形机体 `body_tr` 的动作和判定，`body_tr` 的骨键与 `body_px` 不同名，没有搬。

凤凰待机相对普通待机，`MUNE2` 大约多 11 度，`KUBI` 约 1.8 度，`ATAMA` 约 2.7 度。
整段 `to_anim_v12_compressed` 会删掉 `GBL_RT`、`BASE`、`CENTER_RT` 上显式的单位旋转，
动作因此变慢。头往下的主要来源是 `MUNE2`。用编码器重写 `KUBI`/`ATAMA`，或只重写 `MUNE2`，
都没有让头追敌人；把原字节装回去之后作者确认其他形态会追、凤凰形态仍然不追。

2026-10-24 曾把 24 个有 AGE-2 配对的 `phoenix_*.nuanmb` 里 `KUBI`/`ATAMA` 的原始
Rotate 缓冲换成 AGE-2 片段。作者实机：一移动头就自己上下晃，待机仍然不锁定敌人。
这是 E3-。29 个 `phoenix_*.nuanmb` 已从
`tmp/exvs2-json/age2-shoulder-neck/backup/motion` 还原。动作包 `0xF315CA20`
SHA-256 `BEE66D5132A317D4E0811F602A1D4A11AC021F7251CD6DDE2C16F346630BC758`。
不要再跑 `nuanmb_splice_neck_rotate`，也不要再压颈部曲线。
肩甲网格的删除还在角色包里。

## 动作包加载失败与修复（2026-10-24）

01:24:41 进入战斗时，加载 `F315CA20` 后在动画读取链访问 `0x4` 崩溃。
原 `SubFileStructure` 的 `EndMark(2)` 提前关掉动作组，28 个 `phoenix_*`
落到根层；`SubFileParseStructure` 却仍把它们放在正确组里。根/动作组声明
3/418，按实际 EndMark 解析却是 31/390。已核对到真实游戏 mod 包。

已把结束标记拆为新增条目前后各关一层，保留全部片段、哈希及 MSC。
重打包后全部 710 个 payload 及其引用逐项一致，目录计数为 3/418，修复包
已部署。这里只证明静态结构与资源完整性；进入战斗及凤凰模式播放仍待复测。

预防命令：`python tools/check_fhm2d_structure.py --motion <structure.json 或 .fhm2d>`。
必须检查源 JSON 与最终包，不能只看 parsed tree，也不能只把计数改为 31/390。
详细证据、包指纹、备份见
[修复记录](../../../agent-sessions/2026-10-24-age2-motion-load-crash.md)。

## 凤凰腿部喷气与地面烟尘（2026-10-24，已部署，待实机）

vernier 表从 19 行增至 23 行，旧行字节保留。新四行仅绑定 px
`0x58505831`，对应左右 `ATH_V_ASHI_L` / `ATH_V_ASHI_R` 的喷焰与喷口光，
沿用 AGE-2/common 已注册的特效。`hitgroupRef` 在此是模型 ID；
`isWorldSpace` / `isEnabled` / `lifetimeType` 实际参与原生桶 0/1/8 的选择，
不能按名字当作世界坐标、总开关和寿命。

2026-10-24 实机后作者确认移动喷口和踩地尘的处理可以保留，并要求去掉凤凰小腿喷气。
四条 px 喷口行已从 vernier 表删除，剩下的 19 行与加行前的备份逐字节一致。
浮空待机脚下连续扬尘是 common 的 dust 模式 9，不是哈鲁特效果包独有。
凤凰待机、跑步和 step 现在只调用 `sys_4A(0x5, 0x9)`。`func_349` / `func_350`
在凤凰形态仍然直接返回。作者已确认这包改好了。

角色与 MSC 包已经部署，所有资源、语义目录树、原行保留和编译后调用均已
静态校验；原生 ABI 为 E2，画面结果未达到 E3。检查入口为
`tools/check_vernier_bindings.py`，详情和回滚见
[喷气与烟尘记录](../../../agent-sessions/2026-10-24-age2-phoenix-vernier-dust.md)。

## 凤凰浮游炮挂接（2026-10-24，已部署，待实机）

这次用户已授权原先暂缓的模型挂接阶段。现有 `0x4c4e4631` 保留为第一门，
追加十三条 SHLL alias 到 `0x4c4e463e`，共用模型/helper 18，不复制十四份
模型。SHLL 共 43 条，原 30 条记录保持原字节。

`func_891` 尾部新增 form 4 且 px 激活时的挂接；编译后 helper 为
`func_1218`。十四门对应 `PHX_funnel01_L/R` 至 `07_L/R`，parent JNTT key
为 `0xf0000055`–`0xf0000062`。原始四个 body 恢复函数负责清除部件，
没有新增 tick/global、发射、浮游部署或弹药逻辑。

挂点原父骨为胸骨 `MUNE1`，实际手柄网格绑定 `ATH_IP_KARM_L/R`；只对十四
根挂点重算局部矩阵并改父骨，保持原世界 bind pose、前 85 根骨和所有骨索引。
这是转换后 px nusktb 的派生修改；以后从原 FBX 重导出时必须保留或重做。

新增静态挂接动作 `phoenix_funnel_mount`，ID `0x281d90ff`，Item unk1
`ff901d28`。其 `PX_GBL_RT`/`stick` identity 轨道消除导入根骨的 100 倍
scale/轴转换，逆 bind 后顶点范围与所给浮游炮 FBX 一致。浮游炮模型及 helper
文件、两个原 FBX 保留。动作包变为 711 个文件、首动作组 419 项；角色包
183 个文件，MSC 包 3 个文件，三包均已部署。

证据为 E1 编译/引用及矩阵验证、E2 native；外观、手柄随动、动作重组、受击、
退出和重生仍待 E3 实机。详见
[完整记录和回滚](../../../agent-sessions/2026-10-24-age2-phoenix-funnels.md)。

挂接深度的后续分析已追加到同一记录：可在每条挂接后，用 `sys_47(0x11)`
对浮游炮实例自身根骨沿局部 +Y 做小幅平移。重导入后的当前根骨键为 `0`，
不要与 body_px 的 PHX 父挂点键混用。示例值 `25/50` 对应 `0.25/0.5`
游戏单位。**仅记录，未实施或实机验证；用户要求保持当前实现。**

## 不要做的事

- 不要用 `body_tr` 的 `ATH_S_DB_*` 哈希去改 `body_db`。`func_1186` 已经把这组哈希写在 `body_db` 的 id 上，而 db 的关节表里没有它们。
- 不要把 `0x8`、`0xE`、`0x19` 从 `body_normal` 抄到 `body_tr`。同号哈希不是同一根骨。
- 不要因为 `ATAMA` 存在就往 body 网格里找头。头的顶点在 `wep_head00`。
- 不要把本页的形态名当成已经实机确认的招式表。
- 不要给凤凰形态 4 再开飞行入口。连按变形已经在 `0.c` `func_72` 拒绝。共享的模式 1 特格仍会调用 `func_1185`。
- 形态 4 当前使用 `body_px` `0x58505831`。模式 1/2 和退出、重生的原模型恢复保持独立。
- 不要把凤凰 CRC 哈希写进形态 0 或形态 1 的 `func_1212`。形态 4 用函数开头的单独分支。
- 不要给新片段加 `001hito_033gndage_002gnage2_001_` 前缀。文件名就是 `phoenix_<原名>`。
- 不要把「凤凰模式武装大纲」写成当前 `2.c` 的行为。未另行要求时，不要按那份大纲改脚本、动作或浮游炮。
