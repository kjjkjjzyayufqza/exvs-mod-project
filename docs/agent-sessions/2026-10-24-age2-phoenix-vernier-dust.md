# AGE-2 凤凰：腿部喷气与地面烟尘

状态：已编译、重打包并部署。原生 ABI 为 E2；源脚本与资源接线已验证，
画面效果尚未实机验证，不能记为 E3。

范围为 `33002001`、OB27、`global143 == 4`、`body_px` shell ID
`0x58505831`。浮游炮模型、14 根 PHX 占位骨骼及其发射逻辑不在本次范围。
沿用现有已展开资产，不重新生成模型解包目录。

## 实施前 H / P / F

H：px 需要独立 vernier 表项，同时补上 AGE-2 待机回调原本没有的原生
vernier/DustController 启动。仅换待机动作、仅添加表行均不足以闭合调用链。

P：进入凤凰、地面待机及再次落地待机时，px 左右腿挂点都有喷焰和喷口光；
近地烟尘由原生高度/地表检测决定，升高后停止。跳跃、step、BD 和攻击的
原有状态切换与缩放继续生效。退出凤凰后恢复原机喷气；受击、倒地、死亡、
复活、结果画面不遗留凤凰效果。

F：任一侧喷口缺失/错位、离地后烟尘持续跟随机体、待机每帧重新爆发、
进入普通模式后仍有 px 喷气、或原动作喷气状态被固定，均否定对应预测。
静态通过不能替代以上实机观察。

## 已核实的证据与字段陷阱

- 原 AGE-2 vernier 表共 19 行，没有任何 `hitgroupRef == 0x58505831`。
- 哈鲁特当前注册角色包为 `0x59C3328C`，原包 root 第 7 个子节点指向
  fileIndex 114。仅在内存中读取该参数成员，未展开资源目录；其 SHA-256 为
  `21f8af4e8cb437217cce16e939c5fa6a243f7e681860d1f96ef41ca882f77848`。
  14 行与现有 VS2 哈鲁特表逐字段相同，因此旧表可用作本次交叉参照。
- OB27 `sub_140678CD0` 将 `0xEDD1C108` / `0xD32D39ED` 分别装入
  runtime row 的 model/bone。`sub_14064E7E0` 用它们解析可见模型及 joint map。
  **`hitgroupRef` 在此是 shell/model ID，不是 hitgroup 表 ID。**
- `0x49672094` 与 `0x0FDBD536` 是两条特效资源引用。前者为主喷焰/光，
  后者为辅助喷口效果；原生分别维护两个通道，不是模型文件哈希。
- loader 的 `0x141FB0890` 映射把其余 27 个布尔字段装进状态桶。
  `isWorldSpace` 对应桶 0，`isEnabled` 对应桶 1，`lifetimeType` 对应桶 8。
  **这些历史命名不能按字面当作世界坐标、总开关、生命周期使用。**
  `sub_14064ECA0` 根据请求桶选择行；相同桶请求不会每帧重建。
- 哈鲁特 normal 的腿部相关表项包含桶 0/1/2/3/7/8。凤凰保留 AGE-2
  原腿喷口模板的桶 1/2/3/5/7，并增加桶 0 和 8，兼容原有动作回调。
- px joints `0x763BC299` / `0x8C34FFFA` 分别解析到 `ATH_V_ASHI_L` /
  `ATH_V_ASHI_R`，skeleton index 21 / 36。不复制哈鲁特专用骨骼哈希。
- 使用 AGE-2 已注册效果：common `vernier_012` `0xD97C7D84`、common
  `vlight_001` `0x3AA86061`、本机 `nozzle_003` `0x2B03C324`。当前 common
  mod 包和 AGE-2 原生 effect 包的 metadata `Item.unk3` 均能解析这些引用。
  这里保留本机喷气资源，借鉴哈鲁特的腿部状态接线；没有借用未加载的 GN 效果。
- `sys_4A(3, state, scale)` → `sub_14064EE50`；`sys_4A(5, 9)` →
  DustController。两机 `func_351` / `func_494` 都把喷气启动与 dust 9 配对。
  AGE-2 原待机仅播放 motion，不走这条配对启动。
- Dust 原生链：`sub_14064B2B0` → `sub_14064C740` → `sub_14064B350` →
  `sub_14064A810`。模式 9 按平面速度选地面效果，原生计算接触点/地表，
  以高度差与默认阈值 5 筛除远地情况；不把烟尘作为普通跟骨骼特效强挂。

原始 IDA 返回、骨架检查、参数 inspect、请求及校验报告均只留在忽略目录
`tmp/exvs2-json/age2-phoenix-vernier/`，不将游戏二进制或完整反编译清单加入 git。

## 生命周期与所有权

| 阶段 | 接线与清理 |
|---|---|
| ENTER | 原凤凰 selector/handler 不变；选好 px、form 4、motion 后一次启动原生桶 0 / scale 2 与 dust 9 |
| ACTIVE | `func_45` 的默认 idle、`func_48`/`func_50` 的待机动画切换及 `func_850`/`func_853`/`func_879` 的 phase ENTER 补一次启动；不添加每帧效果生成、不改 tick 形状 |
| 原动作 | 沿用 `func_351` 的桶选择/缩放、`global471` 的原生脚本侧标记及 `func_352`/`func_353` 停止；新表行只匹配 px |
| EXIT | `func_1182`/`func_1183`/`func_1184`/`func_1185` 在覆盖 form/body 前，仅当旧 form 为 4 时 `func_353()` 成对停止喷气/烟尘 |
| INTERRUPT | 继承 `func_73` action/phase reset 的 `func_352`，不改受击/取消/倒地 dispatcher；半进入前无新全局或永久组槽 |
| RESPAWN / RESULT | `func_880` / `func_878` → `func_1182` 清理旧凤凰，再按原逻辑重建普通机；复活不恢复凤凰 |

| 状态 | writer / reader | 策略 |
|---|---|---|
| form、body、动作 registry、motion | 原 `global143` / `global20` 与既有回调 | 保留；helper 双重检查 form 4 与 px ID |
| 喷气状态/缩放 | `func_351` → native controller | 待机补原生一次启动；动作继续接管；form EXIT 停止 |
| `global471` | 原 `func_351`/`func_352`/`func_353` | 沿用其原写入，不额外分配 latch |
| dust 状态/高度/地表 | 原 DustController | 与原生喷气生命周期配对；地面位置与远地剔除交给 native |
| 原 19 行 / 非凤凰形态 | 原 vernier 表 | 保留所有原行字节；新增 4 行仅指向 px |
| HUD/ammo/速度/浮游炮 | 原 owner | 不写入 |

实施前 MSC：`2.c` SHA-256
`4db4b77df6c7f6bc454205ff01c16f9b1bf462e384a6a871df15c5d7523a8f82`；
`2.dscex` 为 `adf09fb5d88ee5858a073c9f0b0a1777ffc26fbb8c3fed203ed027049a602012`。
已检索 falsified registry；同编号 Rebellion `func_351` 的 analog 结论属于另一机脚本，
不套用到 AGE-2 这个原生 vernier wrapper。

## 验证与部署

已完成：

- vernier 19 → 23 行、3420 → 4012 字节，原 19 行每行 144 字节完全一致。
  新行分别为左右腿喷焰/喷口光，均只绑定 px；无新模型或浮游炮文件。
- `exvs2-json` 的编辑后 byte-identical roundtrip 通过。原表 schema、未知
  字段与旧行都保留，ID 按 unsigned 排序。
- 7 个启动入口、4 个退出入口在编译后反编译结果中存在；helper 同时检查
  form/body，退出 stop 在 form/body 覆盖前执行。移除新增调用与 helper 后，
  每个原函数的 token stream 与备份一致；没有增加或重排全局变量。
- AI 注释块、opaque func pointer、action shape 三项静态门禁通过。
  使用 legacy `tools/msclang.py -i` 编译，未使用 modern compiler。
- 当前 common/own effect 包存在三种喷口资源和 dust 9 使用的五种地表资源。
- 角色包 176 个 payload / 495 个 Item 引用、MSC 3 个 payload / 3 个 Item
  引用均逐个比对源与新包。与安装前相比，分别仅 vernier 和 `2.dscex`
  改变；语义目录树及其他资源全部不变。相邻 EndMark 的合并已正规化，
  不把 `EndMark(1)+EndMark(1)` 与 `EndMark(2)` 误报成模型树变化。
- 新增仓库工具 `tools/check_vernier_bindings.py`，11 个合成回归用例通过，
  对当前安装 px 检查也通过：23 总行 / 4 个 px 行，无缺失 shell/joint/effect。
  首次工具验证发现 SHLL count 应读 `+0xC`、不是保留字段 `+8`；已修正，
  并添加真实布局的合成回归。这是校验器开发错误，不是游戏崩溃或 E3-。

源 `vernier_table_033gndage_002gnage2_001.bin` 与编译 `2.dscex` 已同步；
游戏 `data/x64/mod` 两包采用逐文件原子替换，安装后 SHA-256 与候选包一致：

| 文件 | SHA-256 |
|---|---|
| `0xDDD3E2A3.fhm2d` | `901b15e9bef2bd3235020c7773085b0b275ae5a119edc5b24bb144cde293821c` |
| `0x53B845B2.fhm2d` | `17c733f29c66d47300eb52f2df620ea6eb27c76bb45633a6daacb4e902d2fffb` |
| `2.dscex` | `05c0f692688ebd4963c9443e4189bde0faeb75f1f7b46ad3d2a39960dc3087a0` |
| vernier 源表 | `0054ce72fe638d2d12d30ded4de8c47e1a2f32d78d42a663eaf3829c8fbdd6e0` |

备份与部署记录：`tmp/exvs2-json/age2-phoenix-vernier/before/`、
`verification.json`、`installed.json`。回滚时同时恢复备份的 vernier、
`2.c`、`2.dscex` 和两包，保留本次以前的动作/px/肩甲修改。

可复用检查：

```text
python tools/check_vernier_bindings.py <vernier.bin> --model-id 0x58505831 --shell <shell.shl> --jnttbl <body_px.jnttbl> --effect-pack <loaded-common.fhm2d> --effect-pack <own-effect.fhm2d> --json
```

该检查只证明依赖，仍要实机观察 H/P/F：进入凤凰后地面待机、跳跃/BD、
落地、受击/倒地、退出普通模式、死亡/复活。当前没有观察结果，未把候选
视觉行为登记为成功或失败。

## 2026-10-24 实机回馈后的跟进（未复测）

玩家看到：待机有喷口，但喷口乱、不跟着动；移动是浮空片段，喷口消失，
脚下却是一下一下的踩地尘。

原因（E1，对照当前 `2.c` 和已安装的 23 行表）：

- 待机调用 `func_351(0, 2)`，请求组 0，并经 `func_356(2)` 启动地面尘模式 9。
  组 0 不只有 4 条 px 腿行，还有 `body_db` 和左手零件 `wep_hand_goo00l`
  `0x9AAAB568` 的行。
- 四条 px 行同时在组 8。其余 19 行都不在组 8。
- 进入跑步时 `func_73` 调用 `func_352` 关掉喷口。跑步相位 `func_851` /
  `func_852` 不再请求。地面移动 tick 仍调用 `func_349` / `func_350`，
  按片段时间喷踩地尘。

H：凤凰待机、跑步、step 只请求组 8、缩放 2，不启动尘模式 9，也不发踩地尘。
P：待机和摇杆移动都只看到 px 左右脚踝喷口，没有一下一下的地面尘。
模式 1/2 的踩地尘仍在。
F：移动仍然没有喷口，浮空移动脚下仍一下一下，或模式 1 的踩地尘消失，则 H 不成立。
喷口是否跟着脚踝骨 `ATH_V_ASHI_L/R` 移动，这次没有改骨骼，仍要看。

## 2026-10-24 去掉小腿喷气，补回 common 扬尘（未复测）

作者确认上一包的移动喷口和踩地尘可以，仍缺浮空待机脚下不断扬起的尘，
并要求移除凤凰小腿喷气。

扬尘不在哈鲁特效果包。哈鲁特待机同样走 `func_494(0, 2)`，也就是喷口组加
dust 模式 9。`sub_14064A810` 的 case 9 按平面速度和地表从 `dword_141FB0640`
取效果。这五个 id 都在 `000common_001`：`911.efxbn`、`912.efxbn`、`913.efxbn`、
`914.efxbn`、`916.efxbn`。

已删除四条 `hitgroupRef == 0x58505831` 的行。剩下 19 行与
`tmp/exvs2-json/age2-phoenix-vernier/before/vernier.bin` 逐字节一致，文件回到 3420 字节。
凤凰待机、跑步、step 改为只 `sys_4A(0x5, 0x9)`。踩地的 `func_349` / `func_350` 仍跳过。

H：凤凰浮空待机脚下出现 common 的连续扬尘，小腿不再有喷气，摇杆移动不再一下一下踩地。
P：待机有扬尘、没有小腿喷气；移动仍是浮空，没有踩地尘；模式 1/2 踩地尘还在。
F：没有扬尘、小腿喷气还在，或踩地尘又出现，则 H 不成立。

**Status:** E3，作者 2026-10-24 确认这一包改好了。模式 1/2 的踩地尘没有单独复述。

## 技能归档

整个任务链的经验已分流到四个项目技能：FHM2D 负责提前闭合、计数与成包
语义树；body_px 负责 SHLL 运行时 key、骨骼映射和攻击重新挂件；MSC
research index 的两个 references 负责动作/地面 idle 遗漏与 vernier/dust
原生语义；in-game audit 负责跨状态观察、证据等级和区分静态失败/E3-。
四个技能通过格式检查，21 个技能引用链接可解析。

文档证据检查器原先把自动加载的 `AGENTS.md` / `CLAUDE.md` 误当研究笔记。
已修正其扫描豁免并通过两个边界回归：条款文件不要求研究等级，新无等级
研究笔记仍被拒绝。未修改条款，也未扩大 evidence baseline。实际目录检查
已通过；未趁本任务改写原有研究笔记的证据等级。
