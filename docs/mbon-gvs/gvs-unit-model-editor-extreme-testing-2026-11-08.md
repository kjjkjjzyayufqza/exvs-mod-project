# GVS Unit Model Editor 实包压力与回归验收

本次按用户要求测试新增模型、替换模型、新增贴图、NUMATB、SHL、MSC、FBX UV 和解包目录。禁止 computer-use；验证使用真实包副本、原生命令和组件交互。没有运行游戏，不将文件或编译检查称为游戏内验证。

## 数据边界

- 用户包：`E:\XB\gvs_mod\002chara\001gundam_001gundam_001`。
- 原始包：`E:\shadps4\PKG\GundamV\archives\7C\7C45E54C.bin`。
- 源 BIN SHA-256：`b3b761cf8b3e4ceedb7d6466e98b302eef056ecb5db26a2c16d4c514a48f1a8c`。
- 所有编辑在 `tmp/gvs-unit-model-editor/` 下的独立副本执行，原始包、用户包和原 sidecar 保持只读。
- 真实包包含 560 个逻辑成员、15 个模型、406 个动画、3 个 MSC。原生树包含 693 个 item occurrence；共享成员的多个引用不等于多份 payload。

## 已复现并修复的缺陷

| 缺陷 | 可观察后果 | 修复与验证 |
| --- | --- | --- |
| GVS 视口几何直接导出 FBX，未转换 V 轴 | 导出模型 UV 上下颠倒 | `modelType: "gvs"` 转换 `V -> 1-V`；序列化成真实 FBX 再由 FBXLoader 读回；覆盖 15 个真实模型、17 个对象的全部三角形 UV 及重复导出 |
| Object3D.clone 共享 geometry/material | 不导出贴图时清掉视口 map，导出结束 dispose 活动资源 | 导出拥有独立资源；断言原 geometry、material、texture 不被修改或 dispose |
| 批量导出逐模型重建纹理命名表 | 不同源路径的同名纹理可能互相覆盖 PNG | 整次导出共享纹理注册表，host 交互回归覆盖两模型 |
| 解包布局截断完整路径为 basename | Motion、Ragdoll、HKT、Texture 等原生子目录被平铺 | 按真实 node_path 恢复层级；整包回包逐字节等于原 BIN；旧平铺副本仍兼容 |
| NUMATB 单文件写入未同步原生纹理链接 | 编辑器读回材质正确，包内 0x20 引用仍旧 | 原生材质事务统一更新文件与引用树；两份 profile 一起保存 |
| GVS 原始 unit script slot 顺序不同于通用编译器布局 | 未改逻辑重新编译也可能改变 offset table | 使用 GVS 专用入口保持 slot/layout 身份，并检查原始脚本与编辑来源 |
| SHL 没有可用的 GVS 编辑入口 | 只能看到成员，不能在共享表格编辑 | 启用共享表格，GVS 仅修改已证明的记录字段；保留结构与 opaque 字节 |
| 嵌套 orphan 注册只保留 basename | 文件复制到根纹理池，原路径反复显示未登记 | 新 `register { path }` 在原相对路径登记，禁止复制与重编码；覆盖图标重复根与非法路径 |
| 重复 `weapon_icon_2` 目录分类错误 | 后续图标根出现在 Textures，Icons 遗漏成员 | 前后端共享一致的角色判断，排除相似但非角色的目录名 |
| Motion 导入使用通用文件替换、取消仍刷新 | 版本/时间基准检查被绕过；取消会重新加载场景 | 使用 typed GVS 导入守卫；取消不通知保存或刷新 |
| 不同 GVS 写入口各自完成检查后交错提交 | 并行写入可能覆盖已成功的另一次修改 | 文档、Motion、MSC 与 staged modding 共用操作锁；材质批量入口避免递归加锁 |
| 主 MSC 的共享分支尾重复生成空 else | 原始主脚本无修改重新编译也多出 10 字节 | GVS 专用反编译模式修复两处共享尾结构，原生分支保留；默认 EXVS2 入口不变 |
| 应用预览未找到恢复后的嵌套纹理 | 新目录下身体贴图从 8 张变为 0 张，出现 28 条警告 | GVS 显式按 manifest 与内部纹理名解析所有材质 profiles；EXVS2 保留原来的文件系统解析 |
| 重复纹理根与大写扩展名判断不完整 | `textures_2/_3` 漏登记，`.NUTEXB` 登记后不可编辑或排序 | 统一 GVS 角色与扩展名检查，保留原路径、原生父节点字段及目标目录 |

## 目录检查

Motion 的 210 个成员恢复到 86 个原生子目录；其余 196 个本来就在根层，保持原位。Ragdoll 与 HKT 各 2 个成员恢复子目录，27 个模型纹理恢复原生层级。Models、Helper、MSC、Nudnbb、SHL、Unknown 也检查真实父目录；本样本没有丢失的额外层级。

目录验收中的独立 crate 没安装应用参数名称池，Param 的数字名与现有工作区名称差异属于该测试环境，不能算作 10 个参数层级缺陷。生产参数名称逻辑没有被此修复更改。

目录证据：`tmp/gvs-unit-model-editor/directory-layout/run-1794149286488/VERIFICATION.md`、`summary.json`、`all-category-path-differences.tsv`、`native-folder-identities.tsv`、`preview-reference-bindings.json`。旧平铺副本与新层级副本的 17 个 mesh、17 项解析后的纹理绑定逐项一致。用户现有目录未自动移动；新解包采用修复后的布局。

## 验证记录

以下记录各项实际执行与结果。RED 日志保留在 `tmp/gvs-unit-model-editor/`，修复不是只由成功 mock 推断。

已完成的 UV 验证：`fbx-uv-red.log` 为 3 个真实失败，`fbx-uv-real-green.log` 为 32 项通过（含 host 接线及实包 UV）。材质批量前端验证：`material-pair-frontend-red.log` 为 2 个失败，`material-pair-frontend-green.log` 为 9 项通过。

扩展前端回归：`extreme-frontend-final.log`，55 个文件、327 项通过，包含 GVS 全模块、UnitModelEdit 与本轮相关共享组件。SHL 原生定向 3 项通过；真实 592 字节、18 记录成员完成编辑、读回、整包验证、PS4 BIN 回包与解包逐成员比较，证据为 `tmp/gvs-unit-model-editor/extreme-shl/run-tZkd0u/evidence.json`。

嵌套贴图注册：前端适配器 10 项、最终原生 `gvs_texture_registration_test` 8 项通过，使用独立合成 PS4 容器及真实 NUTEXB，验证登记前后路径与 payload 不变、过期预览拒绝、批量失败回滚、`textures_2/_3` 的空/非空原生 owner，以及大写 `.NUTEXB` 的库存、重编码、替换、图标重排。它不冒充对用户原包的修改。重复图标目录分类已完成前端 8 项及原生 API 回归。

Motion 导入入口：`motion-import-guard-red.log`、`motion-import-cancel-red.log` 留下绕过与取消刷新的失败；修复后的 `motion-import-guard-green.log` 为 33 项通过。原生导入已有版本与 v1.2 时间基准失败不覆盖目标的独立验证。

最终前端补充回归：`extreme-final-regressions.log`，4 个文件、51 项通过；`extreme-typecheck-final.log` 的 `tsc --noEmit` 通过。这些与 327 项有重叠，不相加冒充独立用例数。

完整 UV 数据验证：`fbx-uv-full-data-green.log` 为 6 项通过；输入 `extreme-native/full-fbx-uv-fixture.json` 为全部 15 个模型、17 个对象的全部三角形坐标，不再限于每个对象前几个三角形。

该完整输入为 10,133,370 字节，49,425 个三角形顶点引用、91,344 组 UV，均逐项验证 `U` 保留、`V` 转为 `1-V`。

MSC 最终验收：后端 8 项、前端 40 项通过，覆盖 22 个真实失败保护案例。三个原始脚本注释编辑后完整 byte-faithful；真实 `return 0` 改为 `return (0 + 0)` 产生不同二进制，thinker 偏移 `24435 -> 24441`、17 个注册回调及函数表槽位保持身份。回包 560 成员逐项 type/payload 一致，仅目标 MSC 改变。证据 `extreme-msc/EVIDENCE.json` 与 `extreme-msc-main/evidence.md`；该后端 8 项包含 4 个共享尾结构 fixture。

真实连续编辑已完成：新增/删除模型、已有模型完整替换与 mesh-only 替换、新增/重编码贴图、双 MATL 1.5 绑定及原生纹理链接同步、同包 SHL 保存、同包 MSC 等价表达式编辑。共 8 个原始 payload 按预期改变，其余 552 个原始 payload 逐 SHA 保持；新增一张贴图，最终 561 个 payload 与输出 BIN 逐字节一致。输出 SHA-256 为 `65bd53ff1e6aff6ef6af2c067689df20e6b41bea319807f37c6a7c5d68ce7596`。证据：`extreme-native/acceptance.json`、`acceptance.md`。

原生全模块首轮：文档目标 17/17，通过；modding 目标 21/22，通过，唯一失败为新目录预览的纹理解析。该真实失败与后续修复的定向结果分别记录，不能将首轮说成全通过。首轮日志：`extreme-native/whole-native-initial-red.log`。

预览解析合成回归：`gvs_directory_role_test preview_` 的 4 项通过，覆盖内部名与大写物理别名不同、未使用的歧义不阻断、实际引用歧义报告、等字节 alias 与精确路径消歧，以及 GVS 不回退绑定未登记纹理。同一 fixture 确认默认 EXVS2 loader 仍可按原方式解析外部纹理。

目录预览最终回归：受影响的 `gvs_model_editor_native_test` 17/17，以及真实目录对照 `real_nested_directory_all_models_match_legacy_and_strict_repack` 1/1，通过。全部 15 模型的 mesh、MODL、骨架、材质 profile、纹理 payload SHA 与警告均与旧目录等价；身体恢复 8 张贴图；完整动画目录为 406。560 个回包成员逐字节等于新旧副本，未编辑 BIN 的整包 SHA 仍等于源 BIN。日志为 `extreme-native/native-doc-after-resolver-fix.log`、`nested-layout-after-resolver-fix.log`；结构化证据 `nested-layout-acceptance.json`。

最后重复纹理根与大小写修复后的前端回归：`directory-final-frontend.log`，2 个文件、18 项通过。

最终编译检查：`tsc --noEmit` 退出 0；`cargo check --lib --bins` 退出 0，项目 Rust warning 为 0。日志：`extreme-typecheck-final.log`、`extreme-cargo-check-final.log`。Cargo 仅保留既有依赖的 future-incompatibility 提示。

汇总原生记录：`extreme-native/verification.md` 与 `verification.json`。最终规格和质量只读复核均无剩余阻塞。

## 可重复执行的关键命令

在项目根目录执行前端命令，在 `src-tauri` 执行 Cargo 命令。真实资产测试需要上述本地原包；不将游戏数据放入 git。

```powershell
$env:GVS_FBX_UV_FIXTURE = 'E:/TAURI_PROJECT/tmp/gvs-unit-model-editor/extreme-native/full-fbx-uv-fixture.json'
pnpm exec vitest run src/games/gvs/modelEditor/gvsFbxUv.test.ts
pnpm exec tsc --noEmit

cargo test --test gvs_unit_model_modding_test --test gvs_model_editor_native_test -- --include-ignored --test-threads=1 --nocapture
cargo test --test gvs_msc_extreme_test -- --nocapture
cargo test --test gvs_shl_extreme_test -- --nocapture
cargo test --test gvs_texture_registration_test -- --nocapture
cargo test --test gvs_directory_role_test -- --nocapture
cargo test --test gvs_write_coordination_test -- --nocapture
cargo check --lib --bins
```

真实目录对照另需 `GVS_DIRECTORY_PREVIEW_INPUTS` 指向 `directory-layout/run-1794149286488/model-preview-inputs.json`；所有运行时环境变量、原始资产路径与失败/成功分轮证据以各验收 JSON 为准。

跨入口协调：`native-write-lock-target-red.log` 复现 writer 绕过事务锁；`native-write-lock-green.log` 的独立 `gvs_write_coordination_test` 通过，涵盖文档、Motion 导入、MSC 编译/反编译/比对五条实际命令的锁等待和释放。

额外尝试的 `cargo test --lib editor_write_lock_tests` 被现有 Effect 库单元测试的 9 处 `meta_parsed` 字段编译错误阻断，未进入测试执行（`native-write-lock-red.log`）。随后将本轮 GVS 协调测试放入独立目标，未修改无关 Effect 文件。此限制不应写成“全仓库测试通过”。

## 保留的边界

- `textures/26.nutexb` 是原始 SSBH TEX 1.0，保持原数据；当前不支持替换或重编码。
- 原始 `motion/509.nuanmb` 解码器尚不支持，目录保留、播放报告错误、未编辑 payload 可保留打包。
- SHL 不推测 GVS folder_index 与 EXVS2 模型文件夹的映射，不开放增删记录或结构版本变更。
- MSC 证据限于编译、原始身份与文件/包读回。未改变或声称验证任何游戏运行行为。
