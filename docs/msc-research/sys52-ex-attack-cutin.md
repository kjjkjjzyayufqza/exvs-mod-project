# 觉醒技驾驶员切入（Burst Attack cut-in）：`sys_52(0x7, …)`

**Date:** 2026-11-22
**Status:** E2。OB v27 `vsac27_Release.exe` IDA 反编译整条链 + OB 全部 613 个 `2.c` 语料统计。AGE-2 凤凰后觉醒已按本文加上（未实机）。
**Kind:** MSC depiction syscall / 战斗 HUD
**Related:**

- syscall 槽位表、`sys_52` 子命令一览：[exvs-msc-syscall-handler-table](../exvs-msc-syscall-handler-table.md)（`sys_52` 小节）
- 驾驶员语音 `sys_58(0x9, situationId)`：[sys58-pilot-voice-vs-se](./sys58-pilot-voice-vs-se.md)
- 第一次使用：`docs/msc-research/units/33002001-age-2/phoenix-weapons/awakening-back.md`（2026-11-22 行）

---

## 结论

使用觉醒技时，画面上弹出驾驶员切入（竖版 / 横版两种），**只能由 `2.c` 调用 `sys_52(0x7, …)` 触发**。
下面这些都**不会**触发它，自制觉醒技光靠它们是出不来切入的：

- 动作 hash：OB 各机体的觉醒技 hash（如 AGE-2 `0x3B6F5341`、RX-78 `0xC4809D0D`）在 exe 里一个都没有，引擎不按 hash 认觉醒技。
- 0.c 的提交参数：`func_95(hash, 0x1, 0x2, 0xa)` 原版觉醒技和自制动作完全一样。
- 扣觉醒槽：`func_191`（`sys_52(0x4, …)` + `sys_52(0x3, 0)`）只改槽和标志。
- 觉醒技语音 `sys_58(0x9, 0x968B4FF4)`：只写语音请求，不碰 HUD。
- chrsysparam：旧式 MSC 的机体（如 AGE-2）这张表是空的。

## 用法

最常见的写法（OB 330 处调用里 250 处是这一组参数，AGE-2、RX-78 原版都是）：

```c
sys_52(0x7, 0x1, 0, 0x2ee, 0);
```

另一种常见参数（69 处）：`sys_52(0x7, 0, 0xfffffe7a, 0, 0)`。

| 参数 | 写到觉醒管理器 | 含义 |
|---|---|---|
| `0x7` | — | 子命令 |
| 第 1 个（`0x1` / `0`） | `+0x5D`（byte） | 竖版（tate）/ 横版（yoko）切换（推断：HUD 用 `attack_tate` / `attack_yoko` 两套） |
| 第 2、3 个（`0, 0x2ee` / `-390, 0`） | `+0x60`、`+0x64`（转成 float） | 切入的位置偏移（推断：HUD 把它用作 `/attack_mc` 的位置） |
| 第 4 个 | `+0x68`（int） | 原版几乎都是 0 |

**放在哪里**：原版放在觉醒技**终结段开始**的那一帧，不是按下按键的那一帧：

- RX-78：最后一发终结射击（动作 `0xF3B0CA2`，`func_1037`）开始阶段 `global240 == 0` 时。
- AGE-2：命中后自动接上的最后一段派生动作（`0xB0E8E084`，`func_1157`）第 6 帧（`func_309(global20, 0x258)`）。
- 语料里最常见的位置是某个阶段函数的第一帧（`if (global240 == 0)` 块里 40 处、`global916 == 0` 40 处）。

**同一个觉醒技只调用一次**。原版觉醒技开头另有语音 `sys_58(0x9, 0x968B4FF4)`（situation 的 cue 是 `*_sp_finish_*`）。要做得像原版，两样都加。

**只在本机画面上出现**：处理函数会比较调用的单位和 `qword_1421162E8` 当前对象，不一致就什么都不做。推断这是本机镜头跟随的单位，所以电脑操控的机体用觉醒技时，你的画面上可能看不到（未实机验证）。

## 引擎里的链（OB v27）

```text
2.c sys_52(0x7, flag, a, b, c)
 └ sub_1406827A0 (CDepictionScript 槽 86 = sys_52)，子命令 7
    ├ 只在 unit == qword_1421162E8 当前对象时继续
    ├ sub_1405FA700(觉醒管理器 = *(unit + 0x2A10))：+0x5B = 1，+0x5D = flag，+0x60 = (float)a，+0x64 = (float)b，+0x68 = c
    └ sub_1406821E0：投递演出请求消息 0x20000014，kind = 4
       └ sub_140DB5330 → sub_140DC71F0：压进 SEQ::CAcBattleRenditionManager 的优先队列
          └ sub_1408971F0 分派：kind 1 觉醒发动（CAcRenditionAwakening），2 复活，3 对战事件，
             kind 4 → sub_140897C80：发单位事件消息 0x20000018，事件号 67
             └ HUD 工厂 id 20500 = CInHudAwakePilot（sub_140A142F0 → 构造 sub_140A139E0）
                └ sub_140A156E0 播 /attack_mc/burst_attack_<tate|yoko>_<觉醒类型>_mc，
                   驾驶员 attack_tate / attack_yoko，狂暴版 attack_berserk_mc
```

对照：觉醒发动的演出 `CAcRenditionAwakening` 发的单位事件是 59（普通）、66（交叉觉醒），用的是同一个 HUD 类里的
`/burst_mc`、`/cross_mc`。

## 觉醒管理器速查（`*(unit + 0x2A10)`）

| 偏移 | 含义 | 脚本读法 |
|---|---|---|
| `+0x08` | 觉醒槽（float，100 满） | — |
| `+0x0C` | 状态：0 无、1 发动中、2 觉醒中、3 槽已空但仍在觉醒、4 结束 | `sys_0(0xc0000)` = 2 或 3，`sys_0(0xc0001)` = 3 |
| `+0x46` | 标志（`sys_52(0x3, v)` 写） | `sys_0(0xc0004)` |
| `+0x5B..+0x68` | 觉醒技切入请求（`sys_52(0x7, …)` 写） | — |

`sys_52` 其它子命令见 [exvs-msc-syscall-handler-table](../exvs-msc-syscall-handler-table.md)。

## 复查方法

- IDA：`sub_1406827A0` 的 case 7 → `sub_1406821E0`；`sub_1408971F0` 里 `if ((_DWORD)v7 == 4)`；`sub_140A14730` 里的 `burst_attack_*` 路径字符串。
- 语料：对每个机体从 `func_241(hash, ACTION_ABC_FINAL_ATTACK*)` 出发做可达函数集合，统计 syscall（觉醒技链里出现、其它动作里很少出现的调用）。
