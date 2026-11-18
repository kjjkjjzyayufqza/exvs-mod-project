# GVS RX-78-2：背包同步、导弹箱图集与 BD 骨骼旋转完整记录

**Date:** 2026-11-11（Asia/Shanghai）  
**Status:** E1 源码、编译和文件验证；E2 OB 原生旋转 ABI 与 GVS 源码互证；完整 GVS 实战矩阵尚未确认。  
**Scope:** InRepoWork，作者 kjjkjjzyayufqza 的 EXVS Mod Project；GVS CUSA08379，元祖 RX-78-2，机体包 `001gundam_001gundam_001`，归档 `7C45E54C`。

本文完整记录本次背包模型工作到 MSC 三次角度标定的操作、依据、命令、验证结果、备份和回滚方式。GVS 函数编号与 OB 的函数编号分别记录。文中“已验证”会注明是文件/编译验证还是游戏实测。

## 1. 最终交付状态

当前 `func_813` 在主动作 `global1 == 0x910F3FA7`（BD 持续）时向 `ATH_SHIELDBACK` 请求以下旋转量；其他主动作状态请求 `(0,0,0)`。

| 轴 | 用户最后要求 | MSC 写入整数 | 实际请求角度 | 32 位字面量 |
| --- | ---: | ---: | ---: | --- |
| X | 12.1947° | 1219 | 12.19° | `0x4c3` |
| Y | 2.31938° | 232 | 2.32° | `0xe8` |
| Z | -21.461° | -2146 | -21.46° | `0xfffff79e` |

MSC 接口读取整数百分之一度，不能原样保留五位小数。采用最接近的 0.01°，每轴取整误差不超过 0.005°。负数使用有符号 32 位二进制补码。

当前源代码、编译产物和游戏 mod 归档均已更新。本文整理时重新计算三者的 SHA-256，与 V3 部署记录一致。

| 文件 | 路径 | 字节数 |
| --- | --- | ---: |
| MSC 源代码 | `E:\XB\gvs_mod\002chara\001gundam_001gundam_001\msc\2.c` | 565110 |
| 游戏执行的脚本 | 同目录 `2.dscex` | 246432 |
| 游戏 mod 归档 | `E:\shadps4\PKG\GundamV\mod\7C\7C45E54C.bin` | 123272343 |
| 独立背包场景 | `D:\output\exvs2\TAUC_BACKPACK\TAUC_BACKPACK.blend` | 以场景文件为准 |
| GVS 完整场景 | `D:\output\gvs\gvs_gundam_body_replaced.blend` | 以场景文件为准 |

当前文件身份：

```text
2.c
51859325db8864a3cd690f5ac4f42924f1b02ca6403bbdde93866552084e2327

2.dscex
aeedee3bee78d8b4645422ed6d218cce14e756e1546c3d60eb8bb914b743cd14

7C45E54C.bin
6396cc0573640cd1f841230f9adea4a3dd063d6f215f4bfc1eaa0d30ade7c924
```

代理没有操作游戏进行战斗验证。用户反馈过“可以”，并两次提供新角度；这能记录为用户的标定反馈，不能扩大解释为退出、受击、死亡和重生等全部场景已经通过。

## 2. 文件与资料位置

| 用途 | 位置 |
| --- | --- |
| modding 机体包 | `E:\XB\gvs_mod\002chara\001gundam_001gundam_001` |
| 目标模型组 | 上述目录的 `models\001gundam_001gundam_001_body_normal` |
| 包结构与原归档身份 | `E:\XB\gvs_mod\002chara\001gundam_001gundam_001_structure.json` |
| FBX 输入 | `D:\output\gvs\gvs_gundam_body_replaced.fbx` |
| 用户指定材质模板 | `D:\output\gvs\gvs_gundam_body_replaced.numatb-template.json` |
| 本次补齐映射的模板 | `E:\TAURI_PROJECT\tmp\gvs-model-import-20261111-miss-ro-atlas\material-template.json` |
| 游戏源资源 | `E:\shadps4\PKG\GundamV` |
| mod 输出 | `E:\shadps4\PKG\GundamV\mod\7C\7C45E54C.bin` |
| MSC 原始版与 V1 | `E:\TAURI_PROJECT\tmp\gvs-bd-shieldback-20261111` |
| 第一组三轴角度 V2 | 上述目录的 `xyz-v2` |
| 当前三轴角度 V3 | 上述目录的 `xyz-v3` |
| 原生模型导入、图集转换 | `E:\TAURI_PROJECT\tmp\gvs-model-import-20261111-miss-ro-atlas` |

归档文件名继续使用 `7C45E54C.bin`，保留 PS4 HASH 身份。游戏原始 `archives\7C\7C45E54C.bin` 只作为验证来源读取；交付写入的是 `mod` 目录。

本记录已注册到 `tools/msc_research_catalog.py` 的 `unit-gvs-rx-78-2` cluster。定位命令：

```powershell
Set-Location E:\TAURI_PROJECT
python tools/msc_research_catalog.py --match 'GVS RX-78-2 ATH_SHIELDBACK BD rotation'
```

## 3. 前序：同步整个背包和骨骼权重

### 3.1 两个场景的结构

最初对比时，两边均有 59 个背包网格、32576 个顶点和 9 根背包骨骼。独立背包场景的根骨仍叫 `BACK_PACK_MAIN`，GVS 场景使用 `TAUC_BACKPACK_MAIN`；七根 Boost 骨骼的位置/朝向也需要同步。

处理方式是从当前 GVS 场景保存只读临时快照，后台打开目标独立 `.blend`，同步模型、骨骼、UV、法线和权重，再生成待验证副本。独立场景保留 9 根背包骨骼，根骨统一为 `TAUC_BACKPACK_MAIN`；不会把元祖本体的 58 根骨骼一并塞入独立背包。

背包骨骼为：

```text
TAUC_BACKPACK_MAIN
Boost_1
Boost_2
Boost_3
Boost_4
Boost_5
Boost_6
Boost_7
stick
```

重新打开副本后，核对全部网格、UV、法线、逐顶点权重，以及根骨/`stick` 旋转后的变形。通过后原子替换目标文件。最初独立场景备份：

```text
D:\output\exvs2\TAUC_BACKPACK\TAUC_BACKPACK.before-sync-20261111-221450.blend
```

### 3.2 镜像两个新增模型

当时选中的是 `SHAPE_ROOTShape`、`SHAPE_ROOTShape.001`，每个 3824 个顶点，都在世界 X 负侧。以背包中心、世界 `X=0` 为对称平面复制到右侧，保留原件。

为避免最终对象带负缩放，同时对对象矩阵和复制网格施加局部反射。设世界反射为 `R`，局部 X 反射为 `L`，原对象矩阵为 `M`：

```text
new_mesh_vertex = L * old_mesh_vertex
new_object_matrix = R * M * L
new_world_vertex = R * old_world_vertex
```

反转复制网格的面绕序，并按面/顶点对应关系重映射自定义法线。副本对象矩阵行列式为正，逐顶点世界镜像误差最大约 `2.24e-8`。最初副本命名带 `_R`；后来观察到用户已将四个模型命名为 `MISS_RO_L1/L2/R1/R2`。

按实际变换对应，`L1` 与 `R2` 是镜像对，`L2` 与 `R1` 是镜像对；不能仅按数字后缀推断对应关系。

### 3.3 四个 MISS_RO 绑定到 stick

四个新增网格原本没有顶点组和 Armature 修改器。对每个网格执行：

1. 保留世界矩阵。
2. 若 Mesh 数据被多个对象共用，先复制 Mesh 数据。
3. 创建 `stick` 顶点组，将所有顶点以 `1.0` 权重加入。
4. 将对象父级设置为 Armature 对象，保留世界位置。
5. 添加 Armature 修改器，指向当前骨架，启用 vertex groups，关闭 bone envelopes。

这里使用“骨架对象父级 + Armature 修改器”，没有再把对象直接 parent 到 `stick` 骨骼，以避免重复变换。

四个网格共 15296 个顶点。完成后独立背包为 63 个网格、47872 个顶点、9 根骨骼。

随后把更新后的背包同步到 GVS 场景，保留三块本体网格 `GVS_body_pbr1`、`GVS_body_emi`、`GVS_body_pbr3`，以及原有 58 根本体骨骼。GVS 总计 66 个网格、67 根骨骼；背包根继续接在 `ATH_SHIELDBACK` 下。

验证结果：

| 项目 | 结果 |
| --- | --- |
| 两边背包几何、UV、法线、权重 | 精确一致 |
| 绑定前后世界位置最大差异 | `6.365778852490731e-8` |
| 静止姿态两边最大变形差异 | `8.72068100476237e-8` |
| `stick` 旋转 20° 后两边最大差异 | `9.599401598218922e-8` |
| 四个导弹箱是否实际随 stick 移动 | 验证脚本中全部有明显位移 |

此处是 Blender 数据与离线变形验证，不是游戏战斗验证。

绑定前备份：

```text
D:\output\exvs2\TAUC_BACKPACK\TAUC_BACKPACK.before-stick-20261111-223454.blend
D:\output\gvs\gvs_gundam_body_replaced.before-stick-20261111-223557.blend
```

## 4. 前序：MISS_RO 贴图并入背包图集

### 4.1 原贴图与材质

四个模型引用：

```text
D:\output\exvs2\gp-03\013gndmsm_004gngp03_001_pbr4_basecolor.png
```

贴图为 1024×1024、RGBA、sRGB。`L1/R2` 使用 `pbr4Mtl`，`L2/R1` 使用 `pbr4Mtl.001`；两份图像数据块指向同一来源，打包内容的 SHA-256 相同。颜色接 Base Color，Alpha 接 Alpha，当时没有连接法线、金属度或粗糙度贴图。

原背包基础色图集为 4096×4096。两份 PNG 初始内容一致：

```text
D:\output\exvs2\TAUC_BACKPACK\TAUC_BACKPACK_BaseColorMap.png
D:\output\gvs\TAUC_BACKPACK_BaseColorMap.png
```

### 4.2 空闲格、原像素复制和 UV 公式

逐多边形检查原 59 个背包网格的活动 UV，确认右上格没有交叉引用。材质中的 Mapping 节点也是单位变换。

使用图像像素坐标左上为原点，将整张 GP-03 图原像素放入：

```text
x = 3072 .. 4095
y = 0 .. 1023
```

对应 Blender UV 的右上格 `U/V ∈ [0.75,1]`。没有缩小、重新采样或用 Alpha 蒙版混合，RGBA 像素直接复制。

原 MISS_RO 活动 UV 范围：

```text
U:  0.1283250004 .. 0.3052400053
V: -0.9341800213 .. -0.7551599741
```

原来的负 V 依靠纹理 Repeat 采样。先等价平移 V 一格，再映射到图集右上格：

```python
u_new = (u_old + 3) / 4
v_new = (v_old + 1 + 3) / 4
```

四个网格的活动层仍为 `UVMap`，保留原始数据到 `UV_ORIG`。新的 UV 范围约：

```text
U: 0.78208125 .. 0.82631000
V: 0.76645499 .. 0.81121001
```

两份场景中背包材质的所有相关图像节点都改为同一个 `TAUC_BACKPACK_BaseColorMap.png` 数据块，并内嵌更新后的 PNG。四个 MISS_RO 原有的 Principled 材质连接结构继续保留；“共用一张图集”不要求 Blender 里必须合并成一个材质。

### 4.3 图集验证与备份

- 新图集中插入区域的 RGBA 字节与原 1024×1024 图完全一致。
- 插入格以外的原图集像素完全一致。
- 检查 37968 个 UV 角点的原贴图与新图集双线性采样，RGBA 最大归一化误差约 `5.544137720964182e-5`，来自 UV 浮点存储取整。
- 重新打开两份场景后，背包模型、UV、法线和权重一致；每份场景的背包均共用一个已打包的图集数据块。

图集身份：

```text
原图集 SHA-256
d34197b51d794af1e6bf2170679f49ba61254e9de4a56367893d73e4623dee6d

合并后图集 SHA-256
14e1acd6bf1c0eb4f3957c840dfa199e25fdc9d5361af1bff7d3c462c36b2089

GP-03 原贴图 SHA-256
72fa4d9c1e4c997d6c9ad3d163d44df40ed43def5cd8f1a0bbd9180f00906d30
```

合并前备份均带 `before-atlas-20261111-224705`：两个 `.blend` 和两个 PNG 分别保存在各自的 `D:\output\gvs`、`D:\output\exvs2\TAUC_BACKPACK` 目录。

## 5. 前序：FBX 转为 GVS 原生模型并部署

### 5.1 输入与材质模板处理

实际使用用户新导出的 `gvs_gundam_body_replaced.fbx`，输入 SHA-256：

```text
7deb6a5c08c256db004c054de1a1b0155716fc6195c3af1f4678885e3331753c
```

用户指定的 `.numatb-template.json` 中有 Maya/Nust 两套 MATL 1.5 profile，以及原 62 个网格的 numdlb 材质映射。原模板没有四个新增 MISS_RO 的映射。

在仓库 `tmp` 中生成派生模板，保持两套材质 profile 的内容，用以下映射补齐四行：

```json
{"mesh_object_name":"MISS_RO_L1","mesh_object_subindex":0,"material_label":"bpk1Mtl"}
```

`L2/R1/R2` 同样映射到 `bpk1Mtl`，共 66 行。`bpk1Mtl` 已引用合并后的 `TAUC_BACKPACK_BaseColorMap`。用户原始模板没有被改写。

### 5.2 现有转换入口

先完整复制机体包和相邻 `_structure.json` 到：

```text
E:\TAURI_PROJECT\tmp\gvs-model-import-20261111-miss-ro-atlas\pkg\001gundam_001gundam_001
```

使用现有真实数据测试入口调用项目的分析、GVS staging、modelReplace preview/apply 代码。没有另写一套模型格式转换器。关键命令为：

```powershell
Set-Location E:\TAURI_PROJECT\src-tauri
$env:GVS_REPLACE_PACKAGE = 'E:\TAURI_PROJECT\tmp\gvs-model-import-20261111-miss-ro-atlas\pkg\001gundam_001gundam_001'
$env:GVS_REPLACE_FBX = 'D:\output\gvs\gvs_gundam_body_replaced.fbx'
$env:GVS_REPLACE_MATERIAL_TEMPLATE = 'E:\TAURI_PROJECT\tmp\gvs-model-import-20261111-miss-ro-atlas\material-template.json'
cargo test --test gvs_static_mesh_stage_test real_body_fbx_replacement_follows_gvs_game_rules -- --exact --nocapture
```

该入口把 `modelType` 固定为 GVS 路径，`flip_uv = true` 沿用此前 GVS 往返流程，并从模板给所有导入网格指定原生材质标签。它还检查 `colorSet1` 与第一套 UV 相同、逐骨 jnttbl 对应以及整个模型包的引用合法性。

合并后的 PNG 也必须更新到游戏实际读取的原生纹理，仅保存 `.blend` 或 PNG 不够：

```powershell
& 'E:\TAURI_PROJECT\src-tauri\target\debug\gvs_tool.exe' tex-import `
  '<staged-package>\textures\TAUC_BACKPACK_BaseColorMap.nutexb' `
  'D:\output\gvs\TAUC_BACKPACK_BaseColorMap.png' `
  --output '<task-tmp>\TAUC_BACKPACK_BaseColorMap.nutexb'
```

结果保留原生 **BC7 sRGB、4096×4096、1 mip**，再复制到 staging 包后执行上述真实数据入口。转换与单位模型校验通过：66 个网格、94393 个原生顶点、67 根骨骼。FBX 导入可能因法线、UV 接缝和焊接形成不同的顶点表示，不能直接拿它与 Blender 的顶点数做一对一比较。

### 5.3 写回范围与原有设置

只写回实际变化的文件：

```text
models/..._body_normal/..._body_normal.numdlb
models/..._body_normal/..._body_normal__maya__.numshb
models/..._body_normal/..._body_normal__maya__.nusktb
textures/TAUC_BACKPACK_BaseColorMap.nutexb
```

两份 numatb、jnttbl 和结构 sidecar 当次未产生字节变化，因此没有为“同步”重复改写。模型原文件、纹理和结构 sidecar 已备份到模型导入任务的 `backup` 目录。

打包前还核对了此前的喷气和镜头设置，当前包包含 30 行 vernier 表，以及以下镜头值：

| 字段 | 数值 |
| --- | ---: |
| targetRelativeCameraBackDistanceNormalElevation | 61.5 |
| targetRelativeCameraBackDistanceHighElevation | 22.5 |
| targetRelativeCameraHeightNear | 12.6 |
| targetRelativeCameraHeightFar | 7.8 |
| targetRelativeCameraHeightHighElevation | 6.0 |
| cameraVerticalHeightCorrection | 0 |

这些是原版基础上 1.5 倍的距离/高度设置。vernier 的七个 Boost 喷口改动与模型、图集一起打包。未加入 BD 旋转时的归档 SHA-256 为 `8e515699864c7fb6e64d3e8c2314a3c62c3e4262e6987be1622056cb21289ecc`。

## 6. MSC 研究入口与修改前检查

此次修改 MSC，不使用非 MSC 的单一验证/快速停止规则。加载了 `msc-research-index`、`msc-ingame-audit`，按 movement、runtime-2c、syscall、toolchain 路由读取已有说明，并查了被证伪做法登记。

对当前要使用的 `global1`、`global18`、`func_813`、BD action hash 和骨骼 key 进行了精确查询，没有找到对应的已证伪设计。角度标定不等于引擎行为失败，因此没有把数次角度调整写成 E3- 记录。

修改前记录了源文件和原始二进制身份，并备份 `2.c`、`2.dscex`、`0.bscex`、`1.cscex`。原始 `2.c` 为 564275 字节，SHA-256 `5ee9ec93ffc5d22e1f85556e5b29d52cd362dff624d317b2d9e17a95b18559c2`；原始 `2.dscex` 为 246320 字节，SHA-256 `55fb3b3c1ef80473f3bcc6a55c71b859f817dc606718b1f135df079b3a9318dd`。

## 7. BD 持续状态与正确写入位置

### 7.1 当前 GVS 的动作接线

在目标 `2.c` 的 `func_962` 中，动作注册为：

| 阶段 | action hash | 注册函数 | 表现路径 |
| --- | --- | --- | --- |
| BD 开始 | `0x86D45295` | `func_373` | `func_64(0x1d)` → `func_798` |
| BD 持续 | `0x910F3FA7` | `func_375` | `func_64(0x1e)` → `func_799` |
| BD 结束 | `0xB28C1647` | `func_377` | `func_64(0x1f)` → `func_800` |

持续 runtime 是 `func_376`，每帧通过 `func_67` 执行当前表现回调。

### 7.2 global1 与每帧收尾钩子

当前 GVS 主循环的关键顺序是：

```text
func_3
  -> original input/state maintenance
  -> func_44   commits secondary action global2
  -> func_37   commits primary action global1
  -> func_813  unit-specific post-commit hook, originally empty
  -> func_217
```

`func_37` 中的关键赋值是：

```c
global5 = global1;
global1 = global3;
```

所以 `global1` 是已提交的主动作，`global5` 是前一个主动作，不能把 `global5` 当成另一个当前活动通道。`global2` 属于另一动作通道；用它判断 BD 会与射击等并行动作混淆。

因此选择修改原本为空的 `func_813`。这个位置可以直接检查已经提交的 `global1`，每帧统一写入当前应有的角度；没有改 BD 的输入识别、速度、持续时间、取消窗或动作注册。

### 7.3 模型与骨骼 ID 的实际证明

`func_1 -> func_331` 中原有：

```c
global18 = sys_4B(0x1);
```

它提供本体模型对象，不需要另猜一个固定的模型 ID。骨骼则从当前目标模型读取，而不是只计算名字 CRC：

| 骨骼 | 当前 nusktb 索引 | 父级 | jnttbl key |
| --- | ---: | --- | --- |
| ATH_SHIELDBACK | 33 | 原本本体骨架 | `0x7AE7EC6C` |
| TAUC_BACKPACK_MAIN | 34 | 索引 33 | `0xF0200CC7` |
| stick | 36 | 索引 34 | `0x4FBB2AD2` |

当前 jnttbl 有 67 行，与 67 根骨骼对应。运行时调用传入的是 jnttbl key `0x7AE7EC6C`，不是数组索引 `33`。未来重新导入骨架时应重新核对索引与 key，不应把当前数组索引当成长期接口。

现有 `sys_47(0x10)` 写入在 GVS 原脚本中使用根部 key `0x1`，没有发现对 `0x7AE7EC6C` 的现有直接写入。本次使用专门的盾背骨 key，避免把整机根部旋转当成背包旋转。

## 8. 旋转 ABI、精度与证据边界

通过本机 IDA MCP 读取现有 OB v27 实例 `ida-63420` 的只读证据。对应文件为 `E:\OBHK0.3_v27\vsac27_Release.exe`，不是 GVS eboot 的直接原生追踪。

- syscall-47 handler：`sub_14067B5F0`。
- `case 16` 的短反汇编起点：`0x14067CE8A`。
- X/Y/Z 输入先由整数转浮点，乘 `dword_141B4E828`，再乘 pi、除 180。
- 最终调用 keyed rotation helper `sub_140334920`。

从对应 PE 文件实际读取的常数：

| 地址 | 浮点值 | 用途 |
| --- | ---: | --- |
| `0x141B4E828` | 0.009999999776482582 | 整数百分之一度转度 |
| `0x141B4EB1C` | 3.1415927410125732 | pi |
| `0x141B4EC08` | 180.0 | 度转弧度 |

```text
radians = input_integer * 0.01 * pi / 180
```

GVS 当前 `func_93` 又以 `0x8ca0 = 36000` 环绕角度、以 `0x4650 = 18000` 表示半圈，与百分之一度约定吻合。调用形状与 GVS 原有 `func_95..100` 一致：

```c
sys_47(0x10, modelObject, jointKey, x, y, z, 0);
```

末尾的 `0` 沿用现有 GVS 写法；本文不为它扩展未经确认的缓动/时长语义。传入小数浮点字面量不会给这个整数接口增加精度，应先明确换算为整数百分之一度。

这些构成 E2 的跨源 ABI 依据。GVS 的最终骨骼轴向、与绑定姿势/辅助骨系统组合后的画面，以及中断恢复效果，仍由实机确认。

## 9. 三次角度标定

| 版本 | 用户要求的角度 X/Y/Z（度） | 实际写入 X/Y/Z（度） | MSC 整数 |
| --- | --- | --- | --- |
| V1 | 0 / 25 / 0 | 0 / 25 / 0 | 0 / 2500 / 0 |
| V2 | 7.78955 / 0.928681 / -13.5771 | 7.79 / 0.93 / -13.58 | 779 / 93 / -1358 |
| V3，当前 | 12.1947 / 2.31938 / -21.461 | 12.19 / 2.32 / -21.46 | 1219 / 232 / -2146 |

V2、V3 只改变持续 BD 时的旋转向量，保留同一个判断和归零分支。百分之一度转换采用十进制定点四舍五入：

```python
from decimal import Decimal, ROUND_HALF_UP

values = ['12.1947', '2.31938', '-21.461']
centidegrees = [
    int((Decimal(value) * 100).quantize(Decimal('1'), rounding=ROUND_HALF_UP))
    for value in values
]
assert centidegrees == [1219, 232, -2146]
hex_values = [hex(value & 0xffffffff) for value in centidegrees]
assert hex_values == ['0x4c3', '0xe8', '0xfffff79e']
```

每版在候选文件写入前，均在本记录登记 H/P/F。当前版本的预注册为：

- **H**：既有 `func_813` 可在 `global1 == 0x910F3FA7` 时请求 `(1219,232,-2146)`，其他状态请求零向量。
- **P**：BD 起始阶段保持正常；持续阶段出现目标姿态；退出、取消、受击/倒地、死亡和重新初始化后请求恢复。若主移动仍是 BD 持续，副通道射击不改变这条判断。
- **F**：持续 BD 无旋转或姿态明显不符、普通上升/待机出现偏转、退出/中断/重生后残留偏转，或者新增加载/运行崩溃，分别否定对应预测。

请求的背包姿态本身就是可见的判别输出，因此没有额外加入音效/特效探针。

## 10. 当前完整修改块

仅修改 `func_813`，没有新增全局变量、函数指针槽位、运动参数或动画资源。下列代码直接取自当前已部署版本对应的 `2.c`：

```c
void func_813()
{
    // AI decision (2026-11-11): request calibrated shield-back local XYZ rotation only during BD sustain.
    // func_3 calls this hook after func_37 commits the primary action to global1.
    // global18 is the main model from func_331; 0x7ae7ec6c is its proven ATH_SHIELDBACK joint id.
    // sys_47(0x10) uses integer centidegrees: (1219,232,-2146) requests (12.19,2.32,-21.46) degrees.
    // Origin: AI-assisted MSC edit; author XYZ calibration rounded to 0.01 degree; E1 lifecycle and E2 ABI reference; runtime matrix pending.
    if (global1 == 0x910f3fa7)
    {
        sys_47(0x10, global18, 0x7ae7ec6c, 0x4c3, 0xe8, 0xfffff79e, 0);
    }
    else
    {
        sys_47(0x10, global18, 0x7ae7ec6c, 0, 0, 0, 0);
    }
    // End, origin is AI-assisted MSC edit; GVS BD-sustain shield-back rotation and off-state reset.
}
```

所有 AI 改动置于成对 `AI decision` / `Origin` / `End, origin is` 标记中。归零分支是对这条 MSC 旋转请求写零，没有改写 nusktb 绑定矩阵，也没有把 ATH 辅助骨写入自制 NUANMB 动画轨道。

## 11. 生命周期与状态所有权审计

| 阶段 | 原有路径 | 本次请求策略 |
| --- | --- | --- |
| ENTER | `0x86D45295` 起始，再由主动作提交到持续 | 起始写零；持续提交后写目标向量 |
| ACTIVE | `func_375/376`，每帧 `func_813` | 重复请求目标向量 |
| EXIT | 主动作切到 `0xB28C1647`、落地、step 或其他移动 | 收尾钩子写零 |
| INTERRUPT | `func_4/10` 经 `global3` 选取反应，`func_37` 替换主任务 | 已提交主动作不再是持续 BD 时写零 |
| RESPAWN/REINITIALIZE | `func_1` 清 `global1`，`func_331` 解析模型 | 第一次收尾更新写零，除非此时又是持续 BD |

| 状态 | 原写入者 | 新读取者/写入者 | 普通值/策略 | BD 持续策略 |
| --- | --- | --- | --- | --- |
| 主动作 `global1` | 原 `func_37` | `func_813` 读取 | 保持原调度 | 保持原调度 |
| 模型对象 `global18` | 原 `func_331` | `func_813` 读取 | 保留原初始化 | 保留原初始化 |
| 盾背旋转 key | 本次 `func_813` | 原生模型系统消费 | 请求 `(0,0,0)` | 请求 `(1219,232,-2146)` |
| 副动作、运动/时钟、弹药/HUD | 原有脚本 | 本次不写入 | 原有所有权 | 原有所有权 |

表格描述已审计的源码路径和实现策略，不代替受击、死亡等实际运行验证。

## 12. 编译基线与 16 字节差异

使用正式游戏回编译入口 `tools/msclang.py`（legacy `msclang_msc`），没有使用 `msclang_modern.py`，也没有对反编译代码启用 `--autocast`。

在修改前先编译原始、未改动的 `2.c`。原始二进制为 246320 字节，原样回编译为 246336 字节：body 长度差 10 字节，加上对齐后总差 16 字节。头中的 entry point、966 个 script、666 个 global 等关键字段保持一致。

没有因为文件大小不同就认定行为改变，也没有手工改头“凑相同”。将原始和回编译二进制分别用同一 `mscdec.py` 反编译，规范化空白后对比所有 966 个函数：函数名集合相同，函数体差异为零。

之后每版都采用以下门槛：

1. 三个静态检查器通过。
2. 编译候选 `2.c`，再反编译为 `roundtrip.c`。
3. 与上一版规范化反编译结果对比，只允许 `func_813` 不同，另 965 个函数一致。
4. 从反编译结果解析 `sys_47` 的 X/Y/Z，确认有符号整数与目标角度完全一致，并确认另一分支仍是零向量。
5. 再编译 `roundtrip.c`，与候选 `2.dscex` 做完整字节比较，必须完全相同。
6. 保留原 magic/version/flags、入口、script/global 数和其他关键头字段。

编译后的三版 `2.dscex` 均为 246432 字节。文件大小相同不表示版本相同，版本判断使用 SHA-256。

## 13. 可复现的检查、编译与打包命令

下面是本仓库工具的复现顺序。示例工作目录单独使用 `manual-rebuild`，不要把旧构建记录当作新结果覆盖。

### 13.1 备份与三个静态门槛

```powershell
Set-Location E:\TAURI_PROJECT
$package = 'E:\XB\gvs_mod\002chara\001gundam_001gundam_001'
$msc = Join-Path $package 'msc'
$work = 'E:\TAURI_PROJECT\tmp\gvs-bd-shieldback-20261111\manual-rebuild'
New-Item -ItemType Directory -Path "$work\backup","$work\out\7C" -Force | Out-Null
Copy-Item -LiteralPath "$msc\2.c" -Destination "$work\backup\2.c"
Copy-Item -LiteralPath "$msc\2.dscex" -Destination "$work\backup\2.dscex"

python tools/check_msc_ai_blocks.py "$msc\2.c"
python tools/check_msc_opaque_func_ptrs.py "$msc\2.c"
python tools/check_msc_action_shape.py "$msc\2.c"
```

每条命令都检查退出码，任一失败就停止后续部署。本次三个检查分别为通过、零函数指针警告、零 action-shape 错误/提示。

### 13.2 legacy 编译和稳定回环

```powershell
python tools/msclang.py "$msc\2.c" -o "$work\2.dscex" -i
python tools/mscdec.py "$work\2.dscex" -o "$work\roundtrip.c"
python tools/msclang.py "$work\roundtrip.c" -o "$work\roundtrip.dscex" -i

$firstHash = (Get-FileHash -LiteralPath "$work\2.dscex" -Algorithm SHA256).Hash
$roundtripHash = (Get-FileHash -LiteralPath "$work\roundtrip.dscex" -Algorithm SHA256).Hash
if ($firstHash -ne $roundtripHash) { throw 'MSC binary roundtrip mismatch' }
```

`-i` 固定使用 pushInt，避免 pushShort 的布局节省；`-a/--autocast` 不用于当前反编译源文件。除了二进制回环，还要按上节核对函数范围与解码后的实际角度。

### 13.3 当前资源再核对

```powershell
$model = Join-Path $package 'models\001gundam_001gundam_001_body_normal'
& 'E:\TAURI_PROJECT\src-tauri\target\debug\exvs2_json.exe' inspect `
  "$model\001gundam_001gundam_001_body_normal__maya__.nusktb" --pretty
& 'E:\TAURI_PROJECT\src-tauri\target\debug\exvs2_json.exe' inspect `
  "$model\001gundam_001gundam_001_body_normal.jnttbl" --pretty
```

核对 `ATH_SHIELDBACK` 名称、当前数组索引、jnttbl key、子骨关系与 67 行映射。需要保存 inspect JSON 时写到仓库 `tmp`，不写到源资产旁。

所有门槛通过并确认源文件自备份后没有被其他操作修改，再把候选 `2.dscex` 写回 `msc` 目录。整个过程中不回编译 `0.bscex` 或 `1.cscex`。

### 13.4 整包构建与回读

```powershell
& 'E:\TAURI_PROJECT\src-tauri\target\debug\gvs_tool.exe' repack-unit `
  $package "$work\out\7C\7C45E54C.bin" `
  --source-root 'E:\shadps4\PKG\GundamV'
```

`repack-unit` 完成单位包验证、暂存重建和重新打开回读，成功后报告输出长度、SHA-256、成员数。当前结果为 565 个成员、123272343 字节。这个过程不等于游戏 VM 已经运行过脚本。

### 13.5 实际采用的部署保护

先备份现有 mod，再复制新归档到同一 mod 目录下的临时文件。检查临时文件长度和 SHA-256 与 `repack-unit` 输出一致，同时确认现有 mod 的 hash 仍等于备份，最后用 `os.replace` 原子替换目标。

```python
from pathlib import Path
import hashlib
import os
import shutil

mod_root = Path(r'E:\shadps4\PKG\GundamV\mod').resolve()
target = (mod_root / '7C' / '7C45E54C.bin').resolve()
target.relative_to(mod_root)

def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

# source, backup, expected_length and expected_sha256 come from this build.
assert sha256(target) == sha256(backup)
temporary = target.with_name('7C45E54C.codex-stage.bin')
shutil.copy2(source, temporary)
assert temporary.stat().st_size == expected_length
assert sha256(temporary) == expected_sha256
os.replace(temporary, target)
```

每次写源脚本/二进制前也核对上一版 SHA，防止覆盖用户或其他操作的并发修改。代理没有启动、重启或关闭游戏。

## 14. 各版本身份与备份

### 14.1 归档与二进制

| 版本 | `2.dscex` SHA-256 |
| --- | --- |
| 原始脚本 | `55fb3b3c1ef80473f3bcc6a55c71b859f817dc606718b1f135df079b3a9318dd` |
| V1：Y=25° | `6d12f218662f7f0b227946e187442d685f11b0ca9ccfe6de5cfdff5c5298b4ce` |
| V2：第一组 XYZ | `619885be413f130e06e927fb59a34b916e660f74b18be2b584a5661fb75fbea9` |
| V3：当前 XYZ | `aeedee3bee78d8b4645422ed6d218cce14e756e1546c3d60eb8bb914b743cd14` |

| 已部署版本 | `7C45E54C.bin` SHA-256 |
| --- | --- |
| 已有新模型/图集，尚未加 BD 旋转 | `8e515699864c7fb6e64d3e8c2314a3c62c3e4262e6987be1622056cb21289ecc` |
| V1 | `c75ca1829b26246b92624e215d577fd171a4e3730f3eb2c4199b917462afbd83` |
| V2 | `11d2340ac42f3f5f403f0b24f723a267c2b187573b70e91dd49fd34896c87025` |
| V3 | `6396cc0573640cd1f841230f9adea4a3dd063d6f215f4bfc1eaa0d30ade7c924` |

未改的两个原生脚本：

```text
0.bscex
11287892b9121dd2ad4cbcb7ae281fdda6d6648d45e8f38747ae6dc9a1d052e9

1.cscex
3ba97a583cc93cec2e2bfbf85f02fda0729c17abe3e2959e4451fbcc04b1c151
```

### 14.2 回滚选择

| 想恢复到 | 源码/脚本备份目录 | 同目录归档备份文件 |
| --- | --- | --- |
| 本次 MSC 改动之前 | `tmp/gvs-bd-shieldback-20261111/backup` | `7C45E54C.before-bd-shieldback.bin` |
| V1 的 Y=25° | `tmp/gvs-bd-shieldback-20261111/xyz-v2/backup` | `7C45E54C.before-xyz.bin` |
| V2 的第一组 XYZ | `tmp/gvs-bd-shieldback-20261111/xyz-v3/backup` | `7C45E54C.before-xyz-v3.bin` |

例如恢复到 V2 时，在游戏关闭/相关资源卸载后，使用配套的三份备份：

```powershell
$backup = 'E:\TAURI_PROJECT\tmp\gvs-bd-shieldback-20261111\xyz-v3\backup'
$msc = 'E:\XB\gvs_mod\002chara\001gundam_001gundam_001\msc'
Copy-Item -LiteralPath "$backup\2.c" -Destination "$msc\2.c" -Force
Copy-Item -LiteralPath "$backup\2.dscex" -Destination "$msc\2.dscex" -Force
Copy-Item -LiteralPath "$backup\7C45E54C.before-xyz-v3.bin" `
  -Destination 'E:\shadps4\PKG\GundamV\mod\7C\7C45E54C.bin' -Force
```

不能只恢复 `2.c` 就认为游戏也已回滚；游戏执行的是归档里的 `2.dscex`。

## 15. 实机验证边界与后续观察

已经完成的静态/文件检查：三个 MSC 检查器、编译、反编译函数范围比较、实际整数参数解码、字节稳定回环、当前骨骼引用、归档重建回读、部署副本校验。

仍应由用户分别观察以下场景：

| 输入/场景 | 需要观察的判别现象 |
| --- | --- |
| 开始 BD 到持续 BD | 是否在持续阶段切到目标背包姿态 |
| 松开 BD/自然结束 | 是否恢复正常姿态 |
| step、落地、取消到其他动作 | 是否留下旋转残量 |
| BD 中受击/倒地 | 主动作切走后是否恢复 |
| BD 中死亡再重生 | 新机体是否以正常姿态出现 |
| 普通上升、待机 | 是否错误触发 BD 姿态 |
| BD 中射击 | 保持主移动为持续 BD 时，背包姿态是否符合预期 |

重新进战斗/加载机体，让游戏读取新版归档；没有依赖热替换当前已加载脚本。用户若明确报告某一项通过，再给该项记 E3；若明确出现失败，则按实际现象记录 E3- 和后续最小判别步骤，不能把构建工具错误当作游戏行为失败。

## 16. 操作中遇到的问题与处理

| 问题 | 处理与结论 |
| --- | --- |
| Blender MCP 协议 13，服务端预期 15 | 用 `uvx mcp-for-blender install-addon` 安装，备份旧 addon，在当前 Blender 会话重新加载插件和 MCP 服务。最终握手协议 15，场景对象保留；插件展示版本号仍为 1.8，不能把协议升级误写成插件版本号升级 |
| 重载后的第一次连接报 10053 | 旧 TCP 连接失效，重新握手后恢复；没有因此重启 Blender 或改模型 |
| Blender `StringProperty` 没有 `is_array` | 读取设置时改用 `getattr`；首次错误发生在重载动作之前 |
| 删除临时导入对象后 view layer 出现空项 | 先 `view_layer.update()` 再遍历选择对象 |
| Blender 5.1 的 Bone 没有旧式 `select` 属性 | 移除非必要骨骼选择操作，保留数据同步 |
| 批量对象最终命名产生后缀冲突 | 先全部改为临时唯一名，再统一恢复目标名 |
| `libraries.load` 修改了传入的名字列表 | 传 `list(original_names)` 副本，避免后续字典 key 变成 Object |
| Edit Mode 下 R1 的普通 Mesh UV API 返回空数据 | 提交/退出 Edit Mode 后再读取和备份 UV，没有把空数组当作真实无 UV |
| 材质模板缺四个 MISS_RO | 在仓库 tmp 的派生模板补 numdlb 映射，保留原模板和 MATL 1.5 profiles |
| CodeGraph 未返回目标 Rust 测试函数 | 直接读取已知、未被结果覆盖的具体测试文件，复用已记录的真实数据入口，没有以无关搜索结果推断实现 |
| 整个 syscall handler 反编译输出被截断，下载链接返回 404 | 改为读取 `case 16` 起点的短反汇编，并从对应 PE 节读取三个浮点常数 |
| 原脚本回编译比原生文件大 16 字节 | 比较两边规范化反编译的全部 966 个函数，确认源码结构无差异；不做手工 header 修补 |
| 更新 catalog 后 INDEX 陈旧 | 先 `--write-index`，再 `--check`，一致性通过 |

这些属于工具/制作流程的修正，没有作为 GVS 游戏内失败登记。

## 17. 关键记录与复查入口

- [原生模型转换结果](../../tmp/gvs-model-import-20261111-miss-ro-atlas/result.json)
- [原生模型转换使用的派生模板](../../tmp/gvs-model-import-20261111-miss-ro-atlas/material-template.json)
- [模型阶段首次归档部署](../../tmp/gvs-model-import-20261111-miss-ro-atlas/deploy/deployment.json)
- [未改源码回编译差异记录](../../tmp/gvs-bd-shieldback-20261111/baseline-compile.json)
- [未改源码的 966 函数比较](../../tmp/gvs-bd-shieldback-20261111/baseline-function-diff.json)
- [V1 编译验证](../../tmp/gvs-bd-shieldback-20261111/script-verification.json)
- [V1 部署记录](../../tmp/gvs-bd-shieldback-20261111/deployment.json)
- [V2 用户角度和编码值](../../tmp/gvs-bd-shieldback-20261111/xyz-v2/revision.json)
- [V2 编译验证](../../tmp/gvs-bd-shieldback-20261111/xyz-v2/script-verification.json)
- [V2 部署记录](../../tmp/gvs-bd-shieldback-20261111/xyz-v2/deployment.json)
- [V3 用户角度和编码值](../../tmp/gvs-bd-shieldback-20261111/xyz-v3/revision.json)
- [V3 编译验证](../../tmp/gvs-bd-shieldback-20261111/xyz-v3/script-verification.json)
- [V3 部署记录](../../tmp/gvs-bd-shieldback-20261111/xyz-v3/deployment.json)
- [本次文档整理的事实输入快照](../../tmp/gvs-bd-shieldback-20261111/documentation-inputs.json)
- [此前模型崩溃与改进审计](2026-11-11-gvs-model-ingame-audit.md)
- [七个喷口和镜头的前序记录](2026-11-11-gvs-rx78-backpack-vernier.md)
- [MSC 证据分级与实机审计](../msc-research/msc-evidence-grade-and-ingame-audit-protocol.md)
- [MSC AI 修改块规则](../msc-research/msc-ai-edit-block-rule.md)
- [legacy 回编译说明](../msc-research/msc-repack-runnable-guide.md)
- [syscall-47 参考](../exvs-msc-syscall-47-notes.md)

早期 Blender 操作脚本/JSON 曾写入 `%TEMP%\codex-tauc-sync-20261111`、`codex-tauc-stick-sync-20261111`、`codex-tauc-atlas-20261111`；它们不是长期保存承诺。本次已将关键尺寸、公式、验证结果和备份位置整理进本文，并把这些 JSON 的要点汇入仓库 tmp 的 `documentation-inputs.json`。

本文只整理已发生的工作与已保存证据，没有在文档整理过程中重新编译、重新部署或修改游戏/Blender 资产。
