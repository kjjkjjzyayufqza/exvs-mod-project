# RX-78-2 Beam Javelin：刺在敌人身上 + 鈍足

日期：2026-12-19。版本：OB v27。数据：Param `0xA3D57845`（解包在
`E:\XB\mod\041cpm\001gundam_001gundam_001`）、MSC `E:\XB\mod\040msc\001gundam_001gundam_001\2.c`、
IDA `vsac27_Release.exe.i64`、实机测试。上级页面：[README.md](README.md)。

## 结论

| 项目 | 结论 | 证据 |
|---|---|---|
| 刺在身上多久 | `homing_duration`（`0x67921CDD`）+ 12 帧；`lifetime` 300 不会让它提前掉 | Lv3 实测约 10.2 s = 600 + 12；同一机制在 ThrowSaber 103 上测过 120→132、400→412、540→552 帧 |
| 三段差别 | Lv1 `homing_duration` 30（约 0.7 s 就掉），Lv2 420（约 7.2 s），Lv3 600（约 10.2 s） | bulletparam |
| 鈍足强度 | CPU WALK 走速 29.4 → 约 23.8 单位/秒（约 -19%） | 实测两次 |
| 鈍足时长 | 与标枪刺在身上的时间一致（Lv3 约 10.2 s）；Lv1 没有可测的减速 | 实测 Lv3 ×2、Lv1 ×1 |
| 鈍足写在哪 | **BeamJavelin 类（exe）**：vtable 槽 91 在子弹参数块 `+80` 写入状态效果类型 1；标枪刺在单位上时这个类型挂到受击方的状态组件上，受击方通用 MSC `func_283` 经原生 `sys_0(0x100000)` 把移动倍率限到 0.8 | 下文"原生链路"（2026-12-19 定位） |

## 数据

子弹行（class `10010102` = `CUnitTaskAutomata_001GUNDAM_001GUNDAM_001_BeamJavelin`，
ctor `0x14092B270`，vtable `0x1413E5A30`）。三段不同的字段：

| 字段 | Lv1 `0x0B429C3D` | Lv2 `0x924BCD87` | Lv3 `0xE54CFD11` |
|---|---:|---:|---:|
| `homingDuration` | 30 | 420 | 600 |
| `hitId` | `0x8A82C657` | `0x138B97ED` | `0x648CA77B` |
| `maxRange` / `bulletSize` | 7 / 3.5 | 12 / 6 | 17 / 8.5 |
| `turnRate` / `trackingAngle` | 6 / 0.4 | 6.5 / 0.5 | 7.5 / 1.2 |
| `effectiveRange` / `durationFrame` | 110 / 50 | 130 / 50 | 150 / 55 |
| `homingStartDistance` / `aimOffsetVertical` / `offsetAngleVertical` | 30 / 16 / 1 | 30 / 17 / 2 | 20 / 18 / 3 |

三段相同：`lifetime` 300、`hitgroupHash` 1（STICK）、model `0x2D80F843`（`interactionHash` /
`secondaryEffectHash`）、depiction `0xEADEBB38`、`moveType` 255、`gravityRate` 0.06、
`accelerationValue` 1000、`homingStrength` 0.1、`turnAcceleration` 3。没有一个只在 Lv2/Lv3 出现的字段。

命中行（interactionid，OB 31 字段；VS2 同表只有 27 字段，OB 多 `2EBC0DC3` / `8029185D` /
`90E41A78` / `FA03CBDA`）：

| 字段 | Lv1 | Lv2 | Lv3 |
|---|---:|---:|---:|
| damage `00C57BA3` | 90 | 140 | 190 |
| interactId `6A0CCB8A` | 401 | 401 | 401 |
| `FA03CBDA`（受击状态时长，帧） | 10 | 30 | 40 |
| `22C412CA` / `3626F732` | 0 / 0 | 1 / 1 | 3 / 3 |
| down `2A6A7D8F` | 200 | 250 | 300 |
| `2EBC0DC3` / `8029185D` / `90E41A78` | 0 | 0 | 0 |

- `22C412CA` / `3626F732` 不是鈍足标记：在 `E:\XB\mod\041cpm` 全部 44 张命中表里，(0,0) 581 行、
  (1,1) 211 行、(2,2) 184 行、(5,5) 156 行、(3,3) 122 行、(10,10) 119 行……大多是普通格斗命中。
- 命中行里没有任何字段的值是几秒的帧数，所以 10 s 的鈍足时长不是命中行给的。
- interactId 401 = `0x191`：受击脚本 `func_633` 把它归入受击状态 `0x16`（interact stun），
  `func_730` 用 `global552 * 0x64`（最少 `0x1F4`）计时、播放 stun 动作，没有减速。

## 原生（IDA）

- BeamJavelin 与 ThrowSaber 103（vtable `0x1413E2790`）的 vtable 只在 79 / 81 / 82 / 84 / 89 / 91 槽不同：
  - 79 FillParamBlock `sub_140F3AC10`：`sub_140DDFFA0`（= Throw 的 `sub_140DDCAF0` + `+433 = 0`），`+104 = 130`、`+152 = 1`。
  - 81 manager `sub_140DDFF20` → `CCmdActionManager_ThrowMortar`（vtable `0x1415D4B68`），和
    `CCmdActionManager_Throw`（`0x1415D4048`）只差 slot 4：飞行步骤是 `CCmdAction_MoveTransAsMortar`
    （`sub_140DED400`）而不是 `StandardHomingMoveSet`。
  - 82 `CAutomataInitDataModifier_MortarAiming`；84 `sub_140F3B000`；89 `sub_140F3AB00`（depiction 设置）；
    91 `sub_140F3B150`（读两个字段写 flag）。
  - 挂到单位上的 slot 70（`sub_14066DAC0` → `sub_140674530` → `sub_14066FE00`，登记一个跟随目标的物理约束）两者相同。
- 飞行步骤 `CCmdAction_MoveTransAsMortar`（vtable `0x1415D7C20`）：start `sub_1406ACF90` 只算初速并调用
  `sub_1406ADEC0`；update `sub_1406AB580` 调用通用的逐帧运动 `sub_1406AA110`；IsEnd 是和 homing 共用的
  `sub_14069CCE0`。只是位移，没有对目标的处理。
- ThrowSaber 的 84（`sub_140F39070`）/ 91（`sub_140F390E0`，`homing_duration` `0x67921CDD` > 0 时写标志，
  高度用 `acceleration_value` `0x4C55EA3D` + 10）和 BeamJavelin 的 84（`sub_14066F920(a2, 3, ...)` 设尺寸档位）是碰撞
  形状和尺寸设置。**更正（同日）**：BeamJavelin 的 91（`sub_140F3B150`）除了读 `muzzle_offset_horizontal`
  `0xFAA5615C` / `aim_offset_vertical` `0x14AB0070` 之外，最后一句 `*(a2 + 64) = 1` 写的是参数块 `+80`（见下文），
  这就是鈍足的来源；之前把它整体当成尺寸设置是看漏了。
- exe 里没有鈍足 / debuff 相关的类名或字符串（只有 UI 的 `SlowPlay`，以及 Astray 的 `SwordThrowSlow` 类）。
- 命中行字段 `2EBC0DC3`、`90E41A78` 按 hash 在命中处理 `sub_140622010` 里读取；标枪这两项都是 0。

## 攻击方脚本

`func_971`（蓄力段）按 `global772` 只改演出（`func_351`、`sys_4A`）；`func_972` 按 `0x7D0` / `0x12C0`
发射对应子弹行，接着 `sys_4A(0x1, 0x7, 0, 0x1)`、`sys_4B(0x3, 0x2d80f843)`（藏起手上的标枪）、
`func_337(0x15, 0x2)`、`func_123(0xc00000)`。没有给目标施加状态的调用。

`func_971` 里唯一按 "Lv2 以上" 分支的调用是 `func_351(0, 0x4)` / `func_351(0x3, 0x4)`（Lv1 不调用）：
`func_351` = `sys_4A(0x3, arg0, arg1)` + `func_356(0x2)` + `global471 = 1`，是机体发光（蓄力演出），不是减速。
受击方 `func_730` 对 0x191 / 0x194 / 0x197 调用的 `func_364` 只是播放 stun 特效 `0x43221bff`。

## 实测（2026-12-19）

环境：自机 RX-78-2 1001001，CPU RX-78-2，CPU 等级 5 WALK，自动防御 OFF，stage GVS 教程。
工具：`E:\XB\xeq\tools\probe_cpu_speed.py`（按键后每 0.25 s 记 CPU 水平速度）。
Lv3 = 后格按住 2.5 s；Lv1 = 后格轻按 150 ms。

| 回合 | 命中前 | 命中后硬直 | 硬直之后 | 恢复正常 |
|---|---:|---|---:|---|
| Lv3 第 1 次 | 29.5 | 约 1.5 s 停住 | 22–24 | 约 14–16 s 起逐步回升（采样到命中后 10.4 s 为止，偏噪） |
| Lv3 第 2 次 | 29.4 | 7.75 → 9.5 s 停住 | 23.6–24.0 | 约 17.7 s 回到 29+（命中后约 10.2 s） |
| Lv1 | 29.4 | 约 1.2 s 停住 | 26–28 → 29（约 2 s 内） | 无持续减速 |

### 对照：ThrowSaber 刺在身上不会减速（2026-12-19）

XEQ（900000009）的小 ELS dart（ThrowSaber 103，`homing_duration` 540）6 发同时刺在 WALK 的 CPU RX-78-2 上
9.2 s（`E:\XB\xeq\tools\probe_els_dart.py`：6 发都从 age 1 挂到 age 552）。为了不让命中把 CPU 定住，测试期间把
dart 命中行 `0xFD914EF4` 的束缚时长 `FA03CBDA` 临时从 600 改成 10（倒地值本来就是 0），测完已改回并重新部署。

| 回合 | 命中前 | 命中后被打飞 | 之后（dart 还刺着） | dart 掉落后 |
|---|---:|---|---:|---:|
| 1 | 29.4 | 约 3 s 速度乱跳（击退） | 9–14 s：29–34，平均约 29.8 | 29–35 |
| 2 | 29.7 | 约 4 s 速度乱跳 | 9–13 s：23.5–30.7，平均约 26.6，没有平台 | 约 29.3 |

标枪那种 8 s 稳定在 23.6–24.0 的平台没有出现。结论：**单位身上刺着 Throw 系子弹本身不会减速**，
鈍足是标枪专有的（来自它的命中行或子弹行）。

## 原生链路（2026-12-19 定位）

内存对比（`E:\XB\xeq\tools\probe_slow_state.py`，只读）：CPU 单位任务 0x40000 字节里，命中前后相同、鈍足期间稳定
不同的只有一个字段 `task+0x5B8`：0.9 → 0.8（`0x3F666666` → `0x3F4CCCCC`）→ 0.9。沿着它往回追：

1. **写入点**：`task+0x460` 是 `CActorStatusDepot`；`+0x5B8` = 仓库 `+344`。MSC `sys_1` 处理器 `sub_140694730`：
   `case 0x80001: *(float*)(depot+344) = arg * 0.0099999998`（`case 0x80000` 写 `depot+340` = `task+0x5B4`）。
   80 × 0.0099999998 正好是 `0x3F4CCCCC`。
2. **受击方脚本**：每台机体 2.c 的通用函数 `func_283`（RX-78-2 `2.c:6826`）每帧算移动倍率：基准 100；离锁定敌人
   ≤ 50.00 时 ×90%（这就是平时的 0.9）；觉醒（`global47 & 0x2`，`func_11` 设）时再乘 `sys_0(0x60011)`；然后
   `var2 = sys_0(0x100000, var2)`，有变化就 `sys_1(0x80001, var2)`。
3. **原生限速**：`sys_0` 处理器 `sub_1406915E0`，`cmd == 0x100000`（`0x140693C95` 起）：取状态仓库 `+0x2A40` 的
   状态组件，倍率 = 参数 / 100；身上有类型 20 → 上限 0.9，类型 1 → 0.8，类型 7 → 0.7（取最小，常量
   `0x141B4E970` / `0x141B4E94C` / `0x141B4E91C`）；倍率 < 1 时取 min，≥ 1 时相乘；返回 ×100。
   实测 min(0.9, 0.8) = 0.8 → 鈍足 = **状态效果类型 1**。
4. **状态组件**：32 个 96 字节槽位。`sub_1405FB080(组件, &类型)` 统计"槽位 `+4` / `+8` 两个类型之一等于它、
   且来源实体 id（`+28`）有效"的槽位数。`sub_1405FB150` 按来源 id 查槽位。
5. **谁加进来**：目标单位处理类型 `0x20000008` 的挂载消息（`sub_140632080`）：来源是子弹实体时，为它找/分配
   槽位并用 `sub_140632190` 填写，槽位 `+4` 的 8 字节 = 消息 `+32`。这条消息由子弹挂到单位时的
   `sub_14066FE00` 登记（task slot 70 → `sub_140674530`），消息 `+32` = **子弹参数块 `+80`** 的 8 字节。
6. **标枪的参数块**：`sub_140674190` 建参数块：slot 78 分配 → slot 79 填写 → **slot 91 收到 `参数块+16`** →
   slot 80。BeamJavelin slot 91 `sub_140F3B150` 的 `*(a2 + 64) = 1` = **参数块 `+80` = 1（类型 1）**，
   三段都写。ThrowSaber 的 slot 91 不写这里，所以 dart / CS 钢钉刺着不减速（与对照实测一致）。
7. **结束**：挂载记录解除时 `sub_14063A850` 调 `sub_1405FB300(组件, id)` 删掉槽位；来源 id 失效时
   `sub_1405FB080` 也不再计数。标枪 `homing_duration` + 12 帧后被 Terminate，鈍足随之结束（Lv2 约 7 s、Lv3 约
   10 s，wiki 同）。Lv1 也写了类型 1，但只刺 42 帧、还在硬直中，所以看不到减速。

其他类型：20 = 上限 0.9，7 = 上限 0.7（未查是哪些武器）；`sub_1405F89C0` 里类型 3 会把另一项倍率设为 1.2。

## 未解决

- 状态效果类型 20 / 7（以及 3）分别是哪些武器、对应哪种 debuff，未统计。
- 有没有 HUD 的鈍足图标，没有截图确认。
- 已核对的 wiki 原文：`w.atwiki.jp/exvs2ob/pages/78.html`（CloakBrowser 抓取，2026-12-19）："2段階以上で…鈍足効果が
  追加"、"鈍足効果は2段階で約7秒、3段階で約10秒ほど持続"、Lv1 "弱スタン"、Lv2/3 "スタン・鈍足"。
- 命中行交换实验没有执行（用户：只做研究）；原生链路已经解释了 dart 不减速的原因，这个实验不再需要。XEQ 数据
  未改（交付 `20261219_005300` 与研究前 `20261219_002323` 逐字节一致）。
