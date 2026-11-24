# AGE-2 换装语音：原版 id 与凤凰专用语音

**Date:** 2026-11-22
**Status:** 原版部分 E2（2.c 调用点 + 游戏 dplcache 里阿瑟姆的 vot / bank 实际解包对照 + IDA）。凤凰部分已实现（音频暂用模式 2 的台词），没有实机测试。
**Related:** [sys58-pilot-voice-vs-se](../../sys58-pilot-voice-vs-se.md)（`sys_58(0x9, situationId)` = 驾驶员语音）、
[exvs2-audio-voice-bgm-indexing](../../../exvs2-audio-voice-bgm-indexing.md)（vrtbl / vot / bank 格式）、
[pilot-voice-port](../../../mbon-gvs/pilot-voice-port.md)（加语音的工具链）。

## 1. 原版模式 1 ↔ 2 换装时的语音

驾驶员：阿瑟姆·阿斯诺（`VO_0033_P02_0`）。MSC 只传 situation id，播哪一句由驾驶员的 vot 决定（同一 situation 下随机挑一句）。

| 换装方式 | 2.c 位置 | situation id | 本机 / 他机播放概率 | 阿瑟姆的语音（bank cue 名） |
|---|---|---|---|---|
| N / 后特射 模式 1 → 2 | `func_924` 第 0 帧 | `0xA398B282` | 80 % / 40 % | `vo_33_p02_atk_ex_62`、`_73`、`_75`、`_72` |
| N / 后特射 模式 2 → 1 | `func_1044` 第 0 帧 | `0xFF874512` | 80 % / 40 % | `vo_33_p02_atk_ex_82`、`_83`、`_79` |
| 前特射（斩击换装，两个方向共用） | `func_976` / `func_1096` 第 0 帧 | `0xD3C7D2C8` | 60 % / 30 % | `vo_33_p02_atk_ex_56`、`_59`、`_57` |

三行的「听得到」都是自己 / 队友 / 所有人 / 被针对方全开，`param14 = 100`，`flag2C = 1`。

数据位置（OB）：

- `090sound/pilotvoiceresourcetable.vrtbl` 行：`voiceKey 0xD254CB77`（= CRC32(`VO_0033_P02_0`)）、vot 包 `0x6D093B52`、bank 包 `0x9C574409`、stream path `0x3A814FB5`。
- vot 包：文件 0 = `.vot`，文件 1 = `.kpkp` 口型。bank 包：`VO_0033_P02_0_01_ST_01.nus3bank`。
- 波形：`data\x64\091waveform\voice\pilot\vo_0033\VO_0033_P02_0_01_ST_01.nus3audio`（原版 508 条）。
- cue id = CRC32(cue 名大写)。

## 2. 凤凰变形语音（已实现）

| 项 | 值 |
|---|---|
| situation | `0x77E26028` = CRC32(`PHOENIX_MODE_CHANGE`)，vot 里插在 `0xA398B282` 后面，概率 / 听得到 / 各标志照抄它 |
| cue | `vo_33_p02_phoenix_change_01`..`_04`（`0x2EB3A54E`、`0xB7BAF4F4`、`0xC0BDC462`、`0x5ED951C1`） |
| 现在的内容 | 依次是模式 2 台词 `vo_33_p02_atk_ex_62`、`_73`、`_75`、`_72` 的拷贝 |
| 播放点 | 2.c `phoenix_mode_change_n`（N 特射 模式 2 → 凤凰）第 0 帧、`special_shot_transform_phoenix_mode`（模式 1 / 2 左右特射进入）开头：`sys_58(0x9, 0x77e26028);` |
| 凤凰 → 模式 1 | 原版 `func_1044`，照常播 `0xFF874512` |

nus3audio 从 508 条变 512 条（新 cue 追加在末尾，id 接着编），bank 由 `rebuild_pilot_voice_bank` 按音频重建，vot 加一行。生成前先验证三个写入器都能逐字节重现原版文件。口型（`.kpkp`）不加：新 cue 没有口型动作，换音频时也不会有口型长度对不上的问题。

### 换成自己的音频

1. 用 EXVS2-Audio-Editor 打开 `E:\XB\mod\091waveform\voice\pilot\vo_0033\VO_0033_P02_0_01_ST_01.nus3audio`，替换 `vo_33_p02_phoenix_change_01`..`_04`（BNSF / IS14，48000 Hz 单声道），保存。
2. 长度变了要同步 bank：Test Editor 的语音 bank 页用这个 `.nus3audio` 重建 `E:\XB\mod\090sound\vo_0033_p02_0_bank\0\0\VO_0033_P02_0_01_ST_01.nus3bank`（只改 `.nus3audio` 会用旧的 `n_samples`）。
3. 重打 bank 包 `0x9C574409`，连同 `.nus3audio` 一起放进游戏：更新 `rev3/packages-voice` 后运行 `rev3/deploy_voice.ps1`。它用改名替换整个文件（不在原文件上写），游戏开着也能换：当前这一局继续读旧文件，下一次进战斗读新的（vot、bank、波形每次进战斗都重新读）。

只想用 1–3 句：vot 里删掉多余的 cue（Test Editor VOT 页），MSC 不用改。

### 重新生成

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --example add_age2_phoenix_voice
```

只读 `tmp/exvs2-json/age2-phoenix-complete/rev3/voice` 里的原版拷贝；输出里已经有这些 cue 时会拒绝（避免盖掉换好的音频）。打包：`repack_fhm2d` + `tools/check_fhm2d_structure.py`；部署内容放在 `rev3/packages-voice`（两个包 + `game_data_x64` 散文件），用 `rev3/deploy_voice.ps1`（先备份、去掉原文件的只读属性、改名替换、核对哈希）。2026-11-22 12:10 已换进游戏，原版备份 `tmp/ai-game-test/backup/20261122-121035-voice`。

## 3. 凤凰各招式的语音（2026-11-22，复制模式 1 / 2 的 `sys_58(0x9, ...)` 行）

| 招式 | situation id | 来自 | 本机 / 他机概率 | 台词（`vo_33_p02_` 后） |
|---|---|---|---|---|
| 主射 | `0x4C9A9D5B` | 模式 1 主射 `func_906` | 50 / 25 | `atk_ex_12`、`atk_14`、`atk_serif_17`、`atk_serif_03`、`atk_ex_26`、`atk_ex_27`、`atk_serif_24`、`atk_ex_32` |
| N / 前副射 | `0x668E14A8` | 模式 2 主射 `func_1025` | 60 / 30 | `atk_ex_119`、`atk_ex_36`、`atk_serif_16`、`atk_ex_120`（先用过模式 2 N 副射 `0x1189243E`，台词喊武器名，作者要求换掉） |
| 左 / 右副射（第一门） | `0x88807584` | 模式 2 左右副射 `func_1040` | 100 / 100 | `atk_ex_07`、`_31`、`_34`、`_11` |
| 后副射 | `0xE69C7453` | 模式 1 方向 CS `func_915` | 100 / 50 | `atk_ex_121`、`_110`、`_09`、`_111` |
| 特格 | `0x2FC59B65` | 模式 1 CS `func_910` | 100 / 50 | `atk_ex_04`、`_10`、`_14`、`atk_serif_02`、`atk_ex_02` |
| 觉醒特格 | `0x01245954` | 模式 2 CS `func_1030` | 100 / 50 | `atk_ex_37`、`_114`、`_30`、`_48` |
| 后格（第一门） | `0x0FFFD166` | 模式 2 后特格 `func_1119` | 80 / 40 | `atk_ex_25`、`atk_15`、`atk_ex_01` |

近战、CS、前特射、N / 后觉醒技用的是原版动作或已带语音，不用加。

## 4. 自定义 situation id 能不能播（IDA，E2）

OB v27 的路径没有全局 id 白名单：

- `sys_58` case 9（`140685A90`）只把 id 写进机体的语音请求。
- `1405FE0F0`：按机体的替换表（`unit+11784`，+60..+1084）换 id；表里没有就用原 id（`+49` 置位的机体除外，AGE-2 没有用到）。
- `1405FE540`：优先级类别，未列出的 id 返回 119，和 `0xA398B282` 相同。
- `1401C4A30`：在驾驶员 vot 里线性找 situation id 相同且条件成立的行，再随机挑 cue。
- 概率 `1405FEEE0`、听得到 `1405FF080` 都读同一行。

所以新 id 只要 vot 里有行就会播。没有实机验证；如果不响，退路是把新 cue 追加到 `0xA398B282` 那一行（代价：模式 1 → 2 也可能播到）。
