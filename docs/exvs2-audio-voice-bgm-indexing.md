# EXVS2 音频索引：格式规格与编辑器落地

本文是给 TAURI_PROJECT 编辑器用的**格式规格**，只保留实现所需内容。

基线：`E:\OBHK0.3_v27`（`vsac27_Release.exe`，base `0x140000000`）。
对照：`E:\XB\解包\vs2\x64`（明文，有真名）。

## 为什么编辑器需要关心这个

现在 `character_list` 编辑器把三个字段标成了错的语义。这三个字段实际上
是"这台机体播哪个驾驶员的语音 / 哪首 BGM"的唯一开关：

| command hash | 现在的名字 | 实际语义 | 证据 |
|---|---|---|---|
| `0x3573AED2` | `pilotPresentationHash` | `pilotVoiceResourceKey` = `CRC32("VO_%04d_P%02d_%d")` | 687 行样本里 253 个非零值，253/253 命中 OB `pilotvoiceresourcetable.vrtbl` 的 344 个 key，0 孤儿 |
| `0xA84A15F4` | `pairedBgmMusicIdPrimary` | `defaultBgmCueHashPrimary` = `bgm_table.record_id` | 253/253 落在 OB `bgm_table` 的 135 个 record_id 内 |
| `0xB93FBD0C` | `pairedBgmMusicIdSecondary` | `defaultBgmCueHashSecondary` | 同上，distinct 73；218/253 与 Primary 同值 |

需要改的文件：

- `src/models/characterListEntry.ts`
- `src/models/characterListOB.ts`
- `src/page/UnitEdit/components/CharacterForm.tsx`（`UnkHash19` / `UnkHash22` 的 label）
- `src/page/TestEditor/components/character-list/CharacterForm.tsx`（`pilotPresentationHash` 的 label）

建议在 UI 上把这三个字段做成**可反解的下拉/提示**，而不是裸 u32：

```ts
// pilotVoiceResourceKey: 反解成 "VO_0001_P01_0" 展示
// Vanilla 空间是 work 0..199。自定义 stem（本次 VO_1000）要额外扫 900/1000。
function buildVoiceKeyNames(): Map<number, string> {
  const map = new Map<number, string>();
  for (let work = 0; work < 200; work++) {
    for (const kind of ["P", "N"] as const) {
      for (let slot = 0; slot < 80; slot++) {
        for (let variant = 0; variant < 10; variant++) {
          const stem = `VO_${pad4(work)}_${kind}${pad2(slot)}_${variant}`;
          map.set(crc32(stem), stem);
        }
      }
    }
  }
  return map;
}
```

## 索引链

```text
character_list.pilotVoiceResourceKey
  -> pilotvoiceresourcetable.vrtbl   (090sound 包 0x8C428AF2 子文件 3)
       votPackage / dummyPackage / bankPackage  = FHM2D 包 id
       streamPathId = CRC32("STREAMPATH_ST_" + voiceKeyName)
  -> raw_path_id (包 0x264D1CA7) 的 JSON: hash == streamPathId 那行的 "source"
  -> data/x64/091waveform/voice/pilot/vo_xxxx/VO_xxxx_Pyy_z_01_ST_01.nus3audio
```

BGM 侧：`cueHash -> bgm_table 行 -> (bank group, uppercase CRC32(cue label))
-> CSndBankData -> nus3::HBank`。group→文件：
`0→BGM_01`、`1→BGM_02`、`2→BGM_OUT`、`5→BGM_AC27_UPDATE_01`、`6→BGM_AC27_UPDATE_02`
（OB 命名；vs2 那份叫 `BGM_UPDATE_*`，不能混用）。

## 格式规格

### `pilotvoiceresourcetable.vrtbl`

```text
0x00  u32 version = 3
0x04  u32 0
0x08  u32 0
0x0C  u32 0
0x10  u32 recordCount
0x14      record[recordCount] x 20 B
```

不变量：`0x14 + recordCount * 20 == fileSize`（OB 344 行 / vs2 306 行都成立）。

```ts
interface PilotVoiceResourceRecord {
  voiceKey: number;      // +0x00 CRC32("VO_%04d_P%02d_%d")
  votPackage: number;    // +0x04 FHM2D pack -> 090sound/voicetable/<stem>.vot
  dummyPackage: number;  // +0x08 FHM2D pack -> 091waveform/voice/dummy（全表常量 0x147BC38E）
  bankPackage: number;   // +0x0C FHM2D pack -> 091waveform/voice/pilot/<stem>_st
  streamPathId: number;  // +0x10 CRC32("STREAMPATH_ST_VO_%04d_P%02d_%d")
}
```

记录**不按 voiceKey 排序**（OB 实测乱序），所以查表很可能是线性扫描。

OB 统计：344 行 / distinct votPackage 324 / distinct bankPackage 321 /
distinct streamPathId 321 / 106 行未被任何角色引用 /
73 行的 streamPathId 未在 `raw_path_id` 注册（游戏不崩，只是没声）。

### `raw_path_id_release.vgsht1`

```text
0x00  u32 magic = 0xCEABB8A9
0x04  u32 0
0x08  u32 fileSize
0x0C  u32 0
0x10  u32 count
0x14  u32 recordStride = 0x18
0x18  u32 0
0x1C  u32 0
0x20      u32 sortedIds[count]          必须升序（运行时二分查找）
          record[count] x 0x18:
            +0x00 u32 stringOffset      绝对偏移，指向混淆字符串
            +0x04 u32 kind              0 = stream
            +0x08 u32 param01.low32
            +0x0C u32 param01.high32
            +0x10 u32 param02.low32
            +0x14 u32 param02.high32
          混淆字符串块（每条约 51 B）
```

`stringOffset` 必须满足运行时的边界检查：

```text
count * (recordStride + 4) + 32  <=  stringOffset  <  fileSize
```

字符串块存的是 `SHA1(source).hex() + ext`，**运行时解密后立刻丢弃**，
真实路径来自同包 JSON 的 `"source"`。所以编辑器扩容时：

- 必须往 JSON 加行（`hash` = `CRC32(键名)`，`source` = 真实相对路径）
- 必须往 `.vgsht1` 的升序 id 数组插入同一个 id
- `count` 变化后**所有** `stringOffset` 要整体 `+0x1C`（`4 + 0x18`）
  → 结论：**以 JSON 为准整表重建，不要原地打补丁**

### `.vot`（vot 包的文件 0；文件 1 是 `KPKP` 口型表）

读取方：`VDK::FWK::CSndVoiceTable`（OB `0x1401C4A30` 选 situation、`0x1401C4E10` /
`0x1401C5150` 选对话、`0x1405BB9C0` 查延后 cue），条件判断 `0x1405DE080`，
听众判断 `0x1405FF080`，概率 `0x1405FEEE0`。250/250 个 OB 文件都是下面的规范布局，
Rust `format/voice_order_table.rs` 逐字节重建全部 250 个。

```text
header 0x20:
0x00  u32 version = 1
0x04  u32 selfId = CRC32(文件名去扩展名，小写)
0x08  u32 situation 表偏移（恒 0x20）
0x0C  u32 对话表偏移
0x10  u32 延后 cue 表偏移
0x14  12 字节 0
每张表 = u32 条数 + 12 字节 0 + 行 + 各行的列表（按行序紧挨，空列表指向当前位置）。
三张表首尾相接，文件在第三张表后结束。

situation 行 0x38:
  +0x00 situationId           sys_58(0x9, id) 请求的全局编号
  +0x04 条件 kind  +0x08 key  对说话的机体判断（见下）
  +0x0C 本地玩家机体触发时的概率 %   +0x10 其他机体的概率 %
  +0x14 param14（OB 100..950，读取方未追）  +0x18 flag18（0/1，未追）
  +0x1C 自己听得到  +0x20 队友听得到  +0x24 所有人  +0x28 被针对的一方
  +0x2C flag2C（0/1，与对战状态一起判断；菜单类台词为 0）
  +0x30 cue 数  +0x34 cue 列表偏移
  cue 8 B: { cueId, defer }   同 id 多行 = 条件通过的行里随机选一行，再随机选一条 cue
                              （重复 cue 权重更高）；defer 非 0 时排队播放并查延后 cue 表

对话行 0x28:
  +0x00 situationId  +0x04/+0x08 自己的条件  +0x0C/+0x10 对方条件  +0x14/+0x18 对方第二条件
  +0x1C flag1C（0/1）  +0x20 句数（1 或 2）  +0x24 句列表偏移
  句 16 B: { cueId, 0, speaker(1 自己 / 2 对方), 0 }  —— 两句时第二句是对方驾驶员的 cue
延后 cue 行 16 B: { cueId, value(OB 恒 3), 0, 0 }，查不到时取 1

条件 kind：0 无条件，1 单位 id 在 key 分组，2 语音 key 在 key 分组，3 二者成对在分组，
4 单位 id == key（如 10005001），5 语音 key == key（= CRC32("VO_0010_P04_0")，185/185 可反解）。
引擎在 0x1405BBA30 里另有 8 组「某 situation 无记录时改用另一 situation」的硬编码回退。
```

可读 JSON（`format/voice_order_json.rs`，格式名 `exvs2.vot`）保留全部字段，
`.vot → JSON → .vot` 逐字节不变；cue 显示为 bank 里的名字，语音 key 显示为 stem，
单位 id 显示为十进制，未知 id 显示为 `0x%08X`。Test Editor → VOT 页有导出 / 导入按钮。

**`cueId == CRC32(bank 内 cue 名的大写形式)`**，242/242 命中。例：
`0xCA143FC8 == CRC32("VO_01_P01_CHARA_SELECT_01")`。
注意 bank 里存的是小写 `vo_01_p01_chara_select_01`，哈希前要转大写。

`situationId` 是全局枚举（OB 无条件行合计 294 个 distinct）。
MSC 用 `sys_58(0x9, situationId)` 请求它，不传 cue 名 CRC。
源码里的英文名字仍然没有。**编辑器不要让用户自造 situationId**，
只从原版继承：新语音用内置模板（见下节）。
播放时长不在 `.vot` 里。口型是同 stem 的 `.kpkp`（约 20 口型/秒）。
完整记录：`docs/msc-research/sys58-pilot-voice-vs-se.md`。

### `voicecategorytable_*.vctbl`

```text
0x00  u32 version = 2
0x04  u32 idBase          character 30000 / pilot 31000 / condition 32000
0x10  u32 count
0x14      character & pilot: index[count] x 8 { u32 key, u32 payloadOffset }  key 升序
          condition:         record[count] x 0x20，首字段 u32 key 升序
```

不变量：character / pilot 的 `0x14 + count*8` 精确等于第一条 `payloadOffset`；
condition 的 `0x14 + count*0x20 == fileSize`。
pilot payload 形状实测为 `{ u32 valueCount = 1, u32 valueHash }`。

OB count：character 122 / pilot 366 / condition 65。
vs2 count：82 / 318 / 48。

### `090sound` 根包子文件归位

`fhm2d_tool extract -t sound -l flat` 会输出 `0.bin`..`6.bin`，按下表归位：

| 子文件 | OB 大小 | 判据 | 真名 |
|---|---|---|---|
| `0.bin` | 144 | magic `0xCEABB8A9` | `bgmstemstable.vgsht1` |
| `1.bin` | 11,408 | ver 2, base 30000 | `voicecategorytable_character.vctbl` |
| `2.bin` | 34,644 | magic `0xCDABB8A9` | `charaseparamtable.vgsht2` |
| `3.bin` | 6,900 | ver 3, count 344 | `pilotvoiceresourcetable.vrtbl` |
| `4.bin` | 72 | magic `0xCEABB8A9` | `stageambientseparamtable.vgsht1` |
| `5.bin` | 13,448 | ver 2, base 31000 | `voicecategorytable_pilot.vctbl` |
| `6.bin` | 2,100 | ver 2, base 32000 | `voicecategorytable_condition.vctbl` |

**重打包时 7 个子文件必须按原顺序、原类型全带上**，
否则会连带破坏 SE / 舞台环境音参数表。

### `.nus3audio` / `.nus3bank` 必须成对改

| 文件 | 位置 | 节 |
|---|---|---|
| `.nus3audio` | `091waveform/**` 散文件 | `AUDIINDX / TNID / NMOF / ADOF / TNNM / JUNK / PACK` |
| `.nus3bank` | FHM2D 包内 | `BANKTOC / PROP / BINF / GRP / DTON / TONE / JUNK / PACK` |

阿姆罗的一对：`.nus3audio` 16,588,056 B / 753 条；
`.nus3bank` 319,384 B，含 754 个 `vo_01_p01_*` cue 名（753 cue + 1 bank 名）。

`nus3::HBank` 是靠 bank 元数据枚举 cue 的，**只改 `.nus3audio` 运行时找不到新 cue**。
`CSndBankData_BuildSourceCrcToToneIdMap` 把每个 TONE 名字的大写 CRC32 映射到 tone 下标，
`.vot` 的 `cueId` 就是这个 CRC。

### 驾驶员语音 `.nus3bank` 生成（2026-10-17）

Test Editor → 语音槽位 → Add 选一个 `.nus3audio` 后，Rust（`format/pilot_voice_build.rs`）
按音频的每条 cue 生成新 bank，不再要求用户选模板。依据（OB 247 个驾驶员 bank 全量实测）：

- **PROP / GRP / DTON / PACK 在所有驾驶员 bank 里逐字节相同**。PACK 是一段静音 WAV，
  每条 TONE 的 pack 偏移/长度都指向它；波形从 `.nus3audio` 流式读取。
- **BINF** = `u32 0`、`u32 3`（掩码：名字 + id）、`u8 长度(含 NUL)` + 名字（宽度 `(len+4)&!3`）、`u32 id`。
  名字是 `{STEM}_01_ST_01`。id 被拷到 `HBank+0x10`，引擎在全局已加载 bank 链表里按它找 bank
  （`0x1411B7A40`），原版驾驶员 id 在 1000..2113 且互不相同，所以新 bank 用
  `CRC32(大写名字)`，小于 `0x10000` 时报错。
- **TONE 记录** = `u32 DTON 模板下标` + 掩码字（负数续接，第一个非负字结束）+ 名字（同 BINF 宽度规则）+ 字段。
  同一布局内只有音量（尾部 `+0x10`）和时钟 `n_samples` 会变；带 `0x1F` 时钟位的布局里，
  时钟是 `80 BB 00 00 01 00 00 00` 后接 `n_samples` 与三个 loop 字（原版恒 0），
  `n_samples` = BNSF `sfmt` 总采样（换算到 48000 Hz）。名字长度字节 `0xFF` 是已删除的空槽。
- 每条新 cue 复制底座 bank 里**同名**记录，没有则复制**同后缀**记录（`vo_<作品>_<驾驶员>_` 之后的部分；
  31 个 bank 混用多个前缀，所以按名字逐条拆），都没有则用该 bank 最常见的布局；然后写入新名字和时长。
- **JUNK** 全 0，长度 4..16，使 PACK 负载 16 字节对齐。
- **底座 bank**：语音表里第一行在 dplcache 有 bank 包、且最常见布局带时钟的那条（一般是
  `VO_0001_P01_0`），只读这一个包。

**`.vot` 来自内置模板** `format/pilot_voice_vot_template.json`（格式名 `exvs2.vot.template`），
不读任何原版 vot。模板由 `tests/voice_order_template_test.rs` 的 `regenerate_builtin_template`
从全部 251 组原版 vot+bank 推导：只取无条件的 situation 行；顺序取多数语音共有的顺序；
概率、param14 和各标志取多数值；某个 cue 后缀至少有一半使用它的语音放在某 situation 里，就列在那里。
生成时按后缀把音频 cue 放进去，没匹配上的 situation 保留为空（原版也大量存在空 situation），
不生成对话和延后 cue（它们绑定特定搭档和录音）。`VO_1001`（233 条）用上 46 个 situation、121 处引用；
`VO_1000`（323 条）71 个、166 处。

**vot 包有两个文件**：0 = `.vot`，1 = `KPKP` 口型表（250/250 原版包，结构 json 也完全相同：
Magic 0、UnkCount 1、一个 Folder 两个 Item）。KPKP = `KPKP`、条数、`0x10`、`0`，条目
`(cueId, 偏移, 长度, 0)` 按 cueId 升序，数据块以 `KPK\0` 开头、16 字节对齐，文件补齐到 16。
新语音的 KPKP 写成 0 条（原版就有 0 条的），所以没有口型动作。

## FHM2D 包 hash

**不可由路径推导。** 对 7 组已知 (hash, path) 测
`crc32 / fnv1a / fnv1 / djb2 / sdbm / joaat` × 32 种路径拼法，命中 `0/7`。

**但可以自选。** 包文件名是 exe 用 `"0x%08X" + ".fhm2d"` 拼的
（`sub_14011E5F0`），表里写什么 id 就去开那个文件。
`*_structure.json` 的 `"HashName"` 就是这个 id，编辑器已经在写它。

先例：`E:\XB\mod\090sound\wing_gundam_zero_rebellion_sound_structure.json`
的 `"HashName": "0xDFA2BBCE"` 在 `dplcache_release` 里不存在，
只以 `data/x64/mod/0xDFA2BBCE.fhm2d` 存在，游戏正常加载。

## 相关 FHM2D 包 id（OB v27）

| 包 hash | 资源路径 |
|---|---|
| `0x8C428AF2` | `x64/090sound`（上面 7 个文件） |
| `0x264D1CA7` | `x64/800etcetera/raw_path_id`（`.vgsht1` + `.json`） |
| `0x5E92AAEC` | `x64/090sound/bgm_table/bgm_table` |
| `0xC91627E8` | `x64/012list/bgm_list/bgm_list` |
| `0xDFD38C70` | `x64/012list/character_list/character_list` |
| `0x147BC38E` | `x64/091waveform/voice/dummy`（vrtbl 全表常量） |
| `0x48B99707` | `x64/090sound/voicetable` → `vo_0001_p01_0_01.vot` |
| `0x87D4809B` | `x64/091waveform/voice/pilot` → `VO_0001_P01_0_01_ST_01.nus3bank` |

## Test Editor 落地（2026-08-23）

索引链已经能在 Test Editor 里改，不要再做第二套前端解包/改表。

| 包 | Test Editor | 备注 |
|---|---|---|
| `0x264D1CA7` | Raw Path ID | JSON 为准整表重建 `.vgsht1` |
| `0x8C428AF2` | Pilot Voice Table | Add 选 `.nus3audio`：stem 填 `voiceKey`/`streamPathId`，Save 生成新 vot 包（vot + KPKP）和新 bank 包，见上节 |
| `0xDFD38C70` | Character List | `pilotPresentationHash` 走 DualValueProperty；高位 hash 按 int32 位型写回 u32 |
| `0x5E92AAEC` | BGM Table | 独立 `.vgsht2`，**不是** 090sound 根包的 `bgmstemstable`。cue 名派生 CRC；`record_id` 升序插入；route 抄同组行 |
| `0xC91627E8` | BGM List | HUD 曲名。`musicId` + kind-7 title / titleWithNotePrefix + `cueHash`（= `bgm_table.record_id`）。extract autorename `bgm_list.bin`。**开战 jingle 必填**：`BgmList_GetTitleWithNoteByCueHash` 找不到行就返回 NULL，`sub_1401CA440` 写 `BGM_Name` 空指针（`rva=0x1CA4A1`）。不是“没曲名而已”。Owner：`E:\research\EXVS2-Audio-Editor\docs\ob-bgm-jingle-resolve-tone-av.md` |
| `0x0C568109` | Sound → BGM bank | group 6 `BGM_AC27_UPDATE_02.nus3bank`。Workspace 只 Init / 打开文件夹 / Repack |

BGM bank TONE 追加（OB `BGM_AC27_UPDATE_02`）：**不要用 Audio Editor Add+Save**。该路径会把名字长度从 `0x19` 收成 `0x0C` 并改 `flags1`，`nus3_decode_tone_descriptor` 在启动 `FinalizeLoad` 空指针（`rva=0x11CE4ED`）。正确做法是克隆一条 336 B donor 记录到 **TONE index 3**（对齐 audio TNID 3），**保留 donor 的 `0x19` 名字槽**（`COLORS_Flow\0` 后面补零），DTON/GRP/PACK 不动。脚本：`tmp/fhm2d-extract/bgm-colors-flow-bank/append_colors_flow_tone.py`。`.nus3audio` 加曲仍用 Audio Editor。Character List 的 Primary/Secondary BGM 字段从工作区 BGM Table 选 `cueHash`。HUD `bgm_list`（`0xC91627E8`）走 Test Editor → BGM List：kind-7 曲名在 Rust 编解码，`cueHash` 绑 `bgm_table.record_id`。

Sound FHM2D 解包在 Rust 里按 magic 命名（`apply_raw_path_id_names` → `apply_090sound_root_names`），前端只渲染。vrtbl stem 反查在 0..199 之外包含 work `900` 和 `1000..=2113`，以及 GVS 移植 stem `GVS_SS_Pnn_d`（流文件在 `091waveform/voice/pilot/gvs_SS/`，见 `docs/mbon-gvs/pilot-voice-port.md`）。

闭环先例：机体 `900000004` ← `VO_1000_P01_0`（`voiceKey=0x80B7036E`），cue 复用 work 16 的 vot/bank。完整值表与约束见 `docs/agent-sessions/2026-08-23-custom-pilot-voice-vo-1000.md`。2026-08-23 游戏实测通过。

## 参考解析器

解析 `raw_path_id`（双文件）+ `vrtbl` + `.vot`，与 `character_list.json`
交叉 join，把上面每条不变量都当断言。可作为 Rust 侧实现的对照。

OB 基线输出：

```text
streams registered : 307
voice routes       : 344
  voiceKey named   : 344/344
  stream resolved  : 271/344
character rows with a voice key: 253 (253 routed)
vo_0001_p01_0_01.vot: selfId=0x7e80801e situations=103 cues=242
```
