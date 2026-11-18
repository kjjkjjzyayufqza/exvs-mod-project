# GVS Unit Model Modding Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** 补齐 GVS Unit Model Editor 的模型新增、替换、移除和纹理 / 图标 modding，完整参考本仓库 EXVS2 Unit Model Editor 的实际组件、交互、检查和失败处理。

**Architecture:** 复用现有 Model Manager、Texture Panel、Weapon Icon Panel、导入配置和确认对话框，增加显式 `type: "gvs"` adapter。GVS manifest、资源身份、版本归一化和多文件提交由独立 GVS native service 负责，禁止将 EXVS2 structure writer 直接用于 GVS。所有操作写回整个角色包，最终仍通过现有严格验证输出原名 PS4 `HASH.bin`。

**Tech Stack:** Tauri v2、React / TypeScript、现有 Zustand 导入配置、Rust GVS / PS4 / SSBH / NUTEXB codecs、Vitest、Rust integration tests。

---

## 1. 已核实的缺口与参考边界

当前 GVS 已有整包预览、文件树、参数 / 动画 / MSC、单成员编辑和严格 repack，但没有接入完整的 VS2 模型管理器及 Texture / Icon 写入工作流。单文件替换不能代替模型依赖闭包替换；普通文件树的 add/remove/replace 也不能当作多文件事务。

“百分百参考 VS2”指使用本仓库现有 VS2 实际实现作为唯一功能、交互和失败处理基准，不能用一份简化列表或假按钮替代。GVS 的二进制布局、资源归属和 native 树不能改成 EXVS2 格式。没有 GVS 对应语义的 Common pack / OB HUD 绑定不伪造。

| 能力 | 实际 VS2 参考 | 本轮交付 |
| --- | --- | --- |
| 模型管理入口 | `UnitModelHierarchyPanel.tsx` 上树下管理器 | GVS 同一共享管理器，完整模型列表、选择和操作 |
| 新增预备模型目录 | `UnitModelModelManagerPanel.tsx` / `UnitModelAddFolderModal` | 目录检查、模型名冲突、必需文件、纹理 copied/reused/missing 预览后提交 |
| 新增 FBX / DAE | 同一个 `DaeImportConfigModal`，unitModel workflow | 复用分析、配置、源纹理检查、进度、临时转换；不直接调用 OB 包导入 writer |
| 替换模型目录 | VS2 scope `full` | GVS `modelFolder`，目标 identity / 原 native 节点位置不变 |
| FBX / DAE 全模型替换 | VS2 scope `fullFbx` | 临时转换后同一替换预览、blocker / warning、确认提交 |
| NUMSHB 范围替换 | VS2 scope `numshb` | 按 VS2 真实语义替换 mesh、MODL entries、材质 profiles；保留目标 skeleton / joint / helper / textures |
| 替换兼容性报告 | `UnitModelReplacePreview` / `UnitModelNumshbReplacePreview` | 真实骨架、材质、网格对象、顶点 / 三角形、纹理差异；禁止填零或伪造通过 |
| 模型移除 | `UnitModelRemoveModelModal` | 同样确认，删除独占依赖并保留共享纹理和无关资源 |
| 模型右键、定位和导出 | 同一管理器行操作 | 选择、reveal、export、template、replace、remove |
| Copy info to AI | 同一 `UnitModelModelListRow` | 保留真实 GVS node / manifest path 信息，不伪造 OB structure |
| NUMATB 模板 | `unitModelNumatbTemplateService.ts` | 抽出共享 paths 入口，以 GVS manifest 的真实 Maya / Nust 路径创建模板 |
| 纹理批量新增 | `UnitModelTexturePanel.tsx` | NUTEXB / PNG / DDS / TGA，多选、分析、同批重复、同名 / 内部名冲突与显式替换 |
| 纹理替换和格式转换 | 同一 Replace / Preview modal | 格式选择、兼容 footer / mip 处理、stage 后一次提交 |
| 未登记纹理注册 | `registerUnitModelPoolOrphans` 的交互 | GVS 真实目录扫描 + manifest 登记，不调用 OB register writer |
| 纹理移除 | VS2 引用守卫 | 显示并阻止删除仍被材质引用的纹理 |
| 纹理导出 | VS2 单张 / 全量 PNG | 相同导出交互；批量范围不受搜索过滤影响，避免文件名互相覆盖 |
| 纹理浏览 | 同一搜索 / 虚拟列表 / 缩略图 / 右键 | 完整复用，引用材质可跳回真实成员编辑 |
| 图标管理 | `UnitModelWeaponIconPanel.tsx` | 多选新增、重复替换、单替换、移除、上下重排、预览 |
| Icons 范围 | VS2 当前没有 icon 行右键 / 导出 / 格式转换 | 按现有能力复用，不宣称存在未实现的 VS2 功能 |
| 不存在的模型入口 | VS2 当前没有 OBJ / clone / model reorder | 不伪造；现有 GVS 原始树结构操作独立保留 |
| 关闭 / 取消 / 失败 | 原有导入配置、scope、确认 modal 生命周期 | 取消不写；失败保留配置；busy 不关闭；临时文件清理 |
| 保存和 repack | GVS 严格整包路径 | 新增 / 替换后能继续编辑、验证、整包输出并 reopen/readback |

## 2. 所有权与协作

| 负责人 | 独占文件 / 责任 |
| --- | --- |
| Native worker `gvs_native_modding_v2` | 新 `src-tauri/src/gvs/unit_model_modding.rs`；必要 GVS codec / validation 修改；新 native integration test；对应 module / command / Cargo target 注册；`src/games/gvs/modelEditor/gvsUnitModelModdingTypes.ts` wire 合同 |
| Model worker `gvs_model_modding_v2` | `UnitModelModelManagerPanel.tsx`；共享模型 modal 的显式 GVS 提示；新 `unitModelManagerFormatAdapter.ts`；`GvsModelManagerAdapter.ts`；模板 paths service；对应 tests |
| Texture worker `gvs_texture_modding_v2` | `UnitModelTexturePanel.tsx`、`UnitModelWeaponIconPanel.tsx` 的 GVS adapter；新 texture adapter 接口及 GVS service；对应 tests |
| Root | `GvsSessionPanel.tsx` 集成；`gvs/api.ts`；计划 / 文档；最终验证与审查闭环 |
| 独立 reviewer | 先规格审查，再事务 / 格式 / EXVS2 回归审查；只读，不替代执行测试 |

所有 worker 都不是独自在代码库，不能回退其他人的修改。先共享合同，再实现；改合同必须同时通知两位前端 owner。不提交、推送或启动 dev server；不构建 release。所有 cargo 串行使用 `src-tauri/target/`。

## 3. 固定 wire 合同

唯一 TypeScript 合同文件为 `src/games/gvs/modelEditor/gvsUnitModelModdingTypes.ts`，由 native owner 同步 Rust serde 字段。

```ts
export type GvsUnitModelModdingRequest =
  | { kind: "modelAdd"; sourceDir: string; modelName?: string }
  | { kind: "modelReplace"; targetModelPath: string; sourceDir: string; scope: "modelFolder" | "numshbOnly" }
  | { kind: "modelRemove"; targetModelPath: string }
  | { kind: "textureBatch"; edits: GvsUnitModelTextureEdit[] };

export type GvsUnitModelTextureEdit =
  | { kind: "add"; source: string; name?: string; folder: "textures" | "weapon_icon"; format?: string; srgb?: boolean; mips?: number; conflict?: "error" | "replace" }
  | { kind: "replace"; path: string; source: string; format?: string; mips?: number }
  | { kind: "reencode"; path: string; format: string; mips?: number }
  | { kind: "remove"; path: string }
  | { kind: "reorder"; folderPath: number[]; orderedPaths: string[] };
```

注册三个 Tauri command，真实资源身份使用相对 manifest path，不能仅用可变 index 或显示名称：

```ts
unitModelInventory(packageDir: string): Promise<GvsUnitModelInventory>;
previewUnitModelModding(packageDir: string, request: GvsUnitModelModdingRequest): Promise<GvsUnitModelModdingPreview>;
applyUnitModelModding(packageDir: string, request: GvsUnitModelModdingRequest, expectedFingerprint: string): Promise<GvsUnitModelModdingResult>;
```

对应 native 名称：`gvs_unit_model_inventory`、`gvs_unit_model_preview_modding`、`gvs_unit_model_apply_modding`。参数分别为 `{package}`、`{package, request}`、`{package, request, expectedFingerprint}`。

Inventory 必须包含包 fingerprint、模型真实依赖闭包、原 native folder path、真实纹理 member index / path / footer 属性 / referencedBy、内部纹理名、总文件数。Preview 必须包含 fingerprint、真实 `source` / `fullPreview` / `numshbPreview`、changedPaths / removedPaths、warnings / blockers。Apply 返回新 inventory 与选中模型 / 纹理路径。以上模型预览 DTO 复用共享 UI 的形状，不代表构造 OB structure。

未登记纹理可以扩充 inventory 的显式字段，或以包内 source==finalPath 的 add 批次登记；必须同步合同，且禁止覆盖未登记原文件。

## 4. Native 写入与版本规则

1. 根据 canonical package 路径串行化新操作，读取 manifest / 全体成员 / 原始来源 fingerprint。
2. 预览阶段解析源目录、实际 NUMDLB 依赖和纹理，构建 staged edit；不改 live package。
3. FBX / DAE 只使用现有 `unit_model_stage_static_mesh` 生成临时 SSBH。禁止调用会直接提交 OB 包的 `unit_model_import_static_mesh`。
4. 将产物真正编码为 GVS 支持的版本：本样本 MESH 1.8、MATL 1.5、MODL 1.7、SKEL 1.0。使用现有 GVS mesh / material writer，不只替换 header。
5. MATL V1.6 特有属性、不能表达的通道 / rigging / 语义须在 preview 形成明确 blocker，不能静默丢弃。readback 核对编码结果。
6. JNTTBL 可以复用已确认适用的共享 codec，但数据从归一化 GVS SKEL 的实际骨骼、索引和变换生成；不复制 OB 默认骨骼或临时 identity 表。source 有真实兼容 joint 时可复用。
7. 保留 GVS 独立 helper，验证约束骨名 / 索引；新增不生成 OB empty helper。full replace 不允许让保留的 helper / joint 指向不存在骨骼。
8. GVS 模型原生树包含 SKEL、材质与纹理 link 节点、MESH、MODL、JNTTBL。基于真实 GVS 模型结构构建依赖闭包，保留 native kind/link/raw words，禁止 flat append 假模型文件夹。
9. 新文件插入正确 type group，并重映射所有受影响树索引。共享纹理可以有多个逻辑引用，不能随移除模型误删。
10. 同名同字节纹理可复用；同名不同字节必须 blocker 或用户显式替换，不能静默覆盖。引用中的纹理不能删除。
11. Apply 重新计算包和源 fingerprint，与 preview 匹配后才提交。源、manifest 或成员变化时返回冲突并保持 live package 不变。
12. 多文件提交使用唯一临时路径、备份、manifest 最后提交和失败回滚；测试必须注入中途失败，不能仅测试成功路径。
13. staged package 执行严格 preflight。已有 opaque / 不支持 stock 成员继续依靠原始 SHA / 字节证明保留；新增 / 改动成员不得获得该豁免。
14. 版本 gate 保护新增 / 替换输入；未改动且有原始证明的 stock 不因无证据的全局版本假设失效。
15. 原游戏 archive、用户提供的源模型 / 图像、其他 effect / sound 包均只读。临时转换及测试持久产物在仓库 `tmp/`；运行时使用独立受控临时目录。

原始树写操作扩展为同一 wire 的 `treeEdit` 请求，包含 addFiles/addFolder/removeNode/replaceFile/renameNode/moveNode/reorderChildren/setFolderFields/setTypeId。只在 stage 调用旧 generic mutator，再统一 preflight/commit，不能绕回 live generic writer。UI facade 在操作前比较原 manifest snapshot，拒绝过期节点索引。

实包原 `textures/26.nutexb` 是 SSBH TEX 1.0，不是 footer NUTEXB。Inventory 保留其真实信息和 `unsupportedReason`，经原始字节证明继续保留；前端跳过自动解码并禁用需要未实现 codec 的操作。合法删除仍执行引用守卫，不以一个特殊成员为由让其余库存和 modding 失效。

## 5. Task 1 — 固定现有行为与 API seam

**Files:** `gvsUnitModelModdingTypes.ts`、`src/games/gvs/api.ts`、`src-tauri/src/gvs/mod.rs`、`src-tauri/src/lib.rs`、`src-tauri/Cargo.toml`。

- [x] 审计 VS2 共享 panel / native 路径并记录上述能力矩阵。
- [x] 定义唯一 wire 合同；worker 接口对齐。
- [x] 写 API routing 测试，验证 GVS 三个 command 的名称和参数，EXVS2 原命令不变。
- [x] 注册 native module / commands 和独立 native integration target。

```ts
expect(invoke).toHaveBeenCalledWith("gvs_unit_model_preview_modding", {
  package: packageDir,
  request: { kind: "modelReplace", targetModelPath, sourceDir, scope: "numshbOnly" },
});
```

## 6. Task 2 — 原子 staged mutation 与 inventory

**Files:** 新 `src-tauri/src/gvs/unit_model_modding.rs`、必要 GVS crate module、native integration test。

- [x] 先增加未实现命令 / inventory / preview / stale fingerprint / rollback 的失败测试，保存 RED。
- [x] 实现真实 manifest 模型依赖和纹理 inventory；模型 identity 为 NUMDLB 相对路径。
- [x] Preview 只输出计划和真实兼容性；Apply 复算 fingerprint，再 stage / strict validate / atomic commit。
- [x] 增加路径逃逸、绝对路径、symlink / junction、source overwrite、duplicate logical member、type 重映射和中途 IO 失败测试。
- [x] 失败前后比较整个包和 sidecar digest；不得留下半套新增资源。

执行 native focused integration test 时由 root 分配 cargo slot；测试日志写 `tmp/gvs-unit-model-editor/modding-v2/`。首次 RED 可以来自显式未实现 API；GREEN 必须验证真实二进制和 manifest，不只测 DTO 序列化。

## 7. Task 3 — 模型依赖闭包与 GVS 规范化

**Files:** native modding module、`src-tauri/src/gvs/model_preview.rs` 必要 writer 可见性、GVS validator、native test。

- [x] 先测试 prepared source 新增 / 三种 UI 替换范围 / remove / 名称冲突 / 源变化 / 不兼容 bones 和材质，再实现。
- [x] 复用 GVS MESH 1.8 / MATL 1.5 编码，MODL / SKEL / JNTTBL 按上面的格式规则生成并 readback。
- [x] add 生成真实 GVS native group 与共享纹理引用；replace 保持目标 native identity / metadata；remove 只删除独占依赖。
- [x] full 与 numshb preview 填入实际骨架差异、材料差异、网格对象差异和顶点 / 三角形统计。
- [x] 测试 imported EXVS2 暂存版本经规范化后是 GVS 版本；不支持的属性明确 blocker，不能升版写入。
- [x] 测试 untouched Param、406 motions、MSC、unsupported stock 和图标 digest 不变。

## 8. Task 4 — 共享模型管理器接入 GVS

**Files:** `src/page/UnitModelEdit/components/UnitModelModelManagerPanel.tsx`；同目录 model add / replace modal；新 `utils/unitModelManagerFormatAdapter.ts`；新 `src/games/gvs/modelEditor/GvsModelManagerAdapter.ts`；`unitModelNumatbTemplateService.ts`；对应测试。

- [x] 先写 adapter routing / cancel / blocker / busy / draft / failed conversion 的失败测试。
- [x] Panel 增加可选 `formatAdapter`，无 adapter 保留现有 EXVS2 行为。GVS 不要求 `structureJson` / OB structure path 才允许操作。
- [x] 同一模型列表与按钮、Add dropdown、目录预览、替换 scope、remove、右键和导出均通过 adapter。
- [x] 继续使用 `DaeImportConfigModal`、相同 ImportConfig 和进度阶段；临时 stage 后 native preview，确认才 apply。
- [x] adapter 用 inventory 将显示 label 映射为稳定 modelPath；缓存并携带 preview fingerprint，确认时不得重新无提示接受变化后的源。
- [x] 暴露 `disabled`、`beforeMutate`、`onBusyChange`、`onDirtyChange`，配置 / 待确认期间有草稿，写入期间不可关闭 / 换包 / repack。
- [x] 模板服务抽出 `createNumatbTemplateFromPaths`，两种 editor 共用实际模板存储逻辑。
- [x] GVS helper 文案表达真实保留 / 生成策略，不照抄 OB empty helper 提示。

最终定向验证包括 shared manager 的 EXVS2 default 分支和 GVS adapter 分支，不仅测试新 service。

## 9. Task 5 — 共享纹理 / 图标管理器接入 GVS

**Files:** `UnitModelTexturePanel.tsx`、`UnitModelWeaponIconPanel.tsx`；新 `unitModelTextureFormatAdapter.ts`；新 GVS texture adapter / tests。

- [x] 先写完整 batch add、duplicate replace、single replace、remove、register、reencode、icon reorder 的失败测试。
- [x] 两个共享 panel 接收显式 GVS adapter，inventory 只作为 UI 投影，使用真实 member index / path。
- [x] 截住所有既有直接写入路径：register、batch replace / add、single replace、remove、preview format；GVS 不调用 OB writer 或把成员路径交给 inplace converter。
- [x] 批量导入的所有选择组成一个 `textureBatch`，只提交一次；任一项失败不得部分成功。
- [x] PNG / DDS / TGA 转换在受控暂存区，NUTEXB footer / mip / 内部名保持 GVS 兼容；取消无写入。
- [x] registerOrphans 登记实际未追踪 NUTEXB；source==finalPath 的情况不覆盖现有文件。
- [x] 删除引用守卫和重复内部名判定使用真实 inventory；全量导出不受搜索过滤影响。
- [x] 图标顺序取 GVS weapon_icon 原生节点；不是 OB HUD 绑定规则。
- [x] 保留同一个虚拟列表、缩略图、预览 / Replace modal、右键与引用材质跳转，并接入 host busy / draft guard。

## 10. Task 6 — 编辑器集成与用户流程

**Files:** `src/games/gvs/modelEditor/GvsSessionPanel.tsx`、`GvsSessionTree.tsx` 必要入口、GVS locales、页面 integration tests。

- [x] 先写真实共享管理器在 GVS Hierarchy / Textures / Icons 中存在的集成测试。
- [x] Hierarchy 采用 VS2 同样的“资源树 + 模型管理器”分区；Textures / Icons 替换简化列表为真实共享 panel。
- [x] 开包、操作成功、树改变后刷新 native inventory、manifest、状态、validation 和整包预览；失败 / 取消保持已有集合与草稿。
- [x] 文件树与 texture 引用跳转能选择对应真实成员；左键模型选择仍不得替换整个加载集合。
- [x] 模型导出使用目标模型实例 identity，不能误导出全部或另一个活动实例。
- [x] 新管理器的 busy / dirty 纳入既有打开、关闭、换包、导航、验证、repack 守卫。
- [x] 保留 deferred 默认、Maya 优先、15 模型集合显隐、406 动画目录和真实 clip 写入目标。

## 11. Task 7 — 实包副本完整闭环

**Read-only source:** `E:\XB\gvs_mod\002chara\001gundam_001gundam_001`。

**Writable sandbox:** `E:\TAURI_PROJECT\tmp\gvs-unit-model-editor\modding-v2\`。创建副本和输出前检查绝对路径边界，不移动 / 删除源目录。

- [x] 记录原始 archive、sidecar、560 个成员的 SHA。
- [x] 在新副本新增纹理、替换纹理、格式转换、图标新增 / 重排 / 删除。
- [x] 从真实 prepared GVS 模型新增一个有效模型，核对模型数 / native group / 必需 joint / shared texture。
- [x] 分别执行 full 与 numshb 范围替换，核对允许改变和必须保留的成员 digest。
- [x] 验证至少一条共享 FBX / DAE stage → GVS normalize → preview → apply 的端到端路径，而不是仅使用 prepared source 绕过导入。
- [x] 删除新增模型，确认原有和共享资源仍在，所有 index / type group 正确。
- [x] 执行严格 `gvs_validate_unit_model` 与 `gvs_repack_unit_model`，输出 `7C45E54C.bin`，重新打开并逐成员核对。
- [x] 与操作日志声明的 changedPaths / removedPaths 比较，其他原始成员字节不变；再次确认真实源目录和原始包 SHA 未变。

文件与容器验证不冒充游戏内测试。若某个输入本身超出 GVS 格式表达能力，必须在提交前给具体 blocker；不能把“无错误提示”当作成功。

## 12. Task 8 — 验收、审查与文档

- [x] 各实现任务都提交 RED / GREEN 证据、文件清单、命令和局限，不能只报告编译通过。
- [x] 独立 spec review 核对第 1 节每个功能都在共享 UI 中可达，所有按钮走真实写入并有反馈。
- [x] 独立 correctness review 检查事务 / 路径 / 依赖 / 版本 / EXVS2 默认分支与失败回滚。
- [x] Root 运行受影响前端定向测试、TypeScript、native focused integration；Rust 修改后按项目要求运行一次 debug `cargo check --lib --bins`。
- [x] 不主动运行不相关 full suite、不构建 release、不运行 dev server、不改用户原始资源。
- [x] 更新 `docs/mbon-gvs/gvs-unit-model-editor.md` 与流程对照文档，明确实际操作步骤、支持范围和证据。
- [x] 所有勾选项完成且无未解决阻塞后，才能将本轮完整 modding 标记完成。

## 执行记录

- 计划定版：2026-11-08。用户已明确选择 subagent 开发，无需再次确认执行方式。
- 最新官方 terms 与本地一致，SHA-256 `ae7161afdefc039685d59bc5c905da8a2f84e96521b49758f00c7485c8b8ae42` 已校验。
- 已完成三个领域的只读审计和 wire 合同，各任务的 RED / GREEN、独立审查和实包闭环已完成。

### 最终验收

| Gate | 结果 | 本地证据 |
| --- | --- | --- |
| 主前端定向回归 | 28 文件，148 项通过 | `tmp/gvs-unit-model-editor/modding-v2-frontend-final.log` |
| 最后生命周期回归 | 4 文件，43 项通过；覆盖 busy 导航、KeepAlive discard、受控 temp 清理及 EXVS2 分支 | `tmp/gvs-unit-model-editor/modding-lifecycle-scoped-final.log` |
| 最终 TypeScript | `pnpm exec tsc --noEmit --pretty false`，退出 0 | `tmp/gvs-unit-model-editor/modding-lifecycle-typecheck-final.log` |
| Native 定向 TDD | 14 项通过，实包用例单独调用 | `tmp/gvs-unit-model-editor/modding-v2/native-final-green.log` |
| 真实包闭环 | 1 项通过，227.75 秒；完整修改、PS4 repack 和逐成员读回 | `tmp/gvs-unit-model-editor/modding-v2/native-real.log` |
| Rust 项目检查 | `cargo check --lib --bins`，退出 0，本 crate 无 rustc warning | `tmp/gvs-unit-model-editor/modding-v2-cargo-check.log` |
| 独立审查 | 规格与正确性两阶段通过，无本轮未解决阻塞 | subagent 最终审查结论 |

实包细节、mutation 日志、native 节点字段和 SHA 证据在 `tmp/gvs-unit-model-editor/modding-v2/NATIVE_ACCEPTANCE.md` 及 `real-acceptance.json`。148 与 43 的回归集合有重叠，不能相加当作不同用例总数。

最后两项父级生命周期修复也遵循 RED/GREEN：全局导航对 busy 不允许 Discard，确认离开会清理 KeepAlive 草稿；模型转换目录仅由所有者清理，转换 / 提交仍在读取时延后到 finally。

扩展检查曾额外运行不属于本轮模型 modding 的 `MissionNodeEditor/page.test.tsx`：该文件出现 Tauri store mock 错误和 `.fhm2d` 打包摘要断言失败。没有修改其业务或最终测试文件；该失败保留在 `modding-lifecycle-final-green.log` / `modding-mission-navigation-recheck.log`，不冒充全项目测试通过。最终 GVS 生命周期范围已单独运行通过。

未运行 release、dev server 或游戏；没有提交 / 推送。桌面 GUI 实开与游戏内行为未实测。早期 TEX 1.0 图片仍为明确的 codec 限制，已验证原始字节保留；未知自制骨的游戏 hash 绑定仍需要真实来源，不生成假映射。
