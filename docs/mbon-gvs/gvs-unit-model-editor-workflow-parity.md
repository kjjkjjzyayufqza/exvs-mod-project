# GVS Unit Model Editor：EXVS2 流程对照与重设计

日期：2026-11-08。范围：本项目内的 GVS Unit Model Editor 与 EXVS2 Unit Model Editor。这里比较的是两个模型编辑器；侧栏里的 GVS Workspace / EXVS2 Workspace 是另外的页面。

GVS 使用共享编辑器组件，但会话、资源目录、写入和打包均由 `type: "gvs"` 的适配器处理。界面一致不代表将 GVS 包改写成 EXVS2 格式。

## 1. 本次发现的问题

| 操作 / 界面 | EXVS2 Unit Model Editor | 本次修改前的 GVS | 影响 |
| --- | --- | --- | --- |
| 打开模型包 | 以包根目录加载模型集合 | 选择首个模型成员，然后以该成员路径加载 | 场景通常只含一个模型，models shown 的总数不代表整个包 |
| 左键选模型文件 | 选择对应编辑目标；整个模型集合保留 | 修改 `groups.model`，触发预览重新加载 | 点击资源树会替换场景，显隐状态和观察上下文被打断 |
| 点击文件夹 | 展开 / 收起目录 | GVS 树本身负责展开，但子文件选择仍改变场景来源 | 形成“进入某个模型文件夹才能看见那个模型”的体验 |
| 控制模型显隐 | 使用共享模型集合与 models shown 控件 | 共享控件存在，但场景往往只有当前模型 | 用户无法直接控制包内全部模型 |
| 左侧主导航 | Hierarchy、Textures、Icons | Model、Param、Motion、MSC、Other 挤在一行 | 两种信息层级混在一起，窄面板中难以辨认 |
| 点击资源分类 | 左侧内容与所处页面一致 | 改变右侧编辑类别，未真正过滤左侧树 | 点 Motion 仍能看到无关资源，分类与内容不符 |
| 纹理管理 | 独立 Textures 页面 | 从普通文件树选 NUTEXB 后才能预览 | 缺少集中浏览和查找入口 |
| 图标管理 | 独立 Icons 页面，来源是明确的 weapon-icon 资源 | 没有页面 | 导航不完整，也没有解释 GVS 包的资源边界 |
| 点击动画 | 选中动画并播放 | 已支持单个 NUANMB 播放 | 此交互应保留 |
| Active clip | 工作区动画目录供当前模型选择 | 动画发现依赖当前加载模型附近的目录 | GVS 的独立 `motion/` 目录未完整进入列表 |
| 切换左侧类别 | 浏览页面与动画播放相互独立 | `motionPath` 随当前类别派生 | 仅切到 Motion 也可能把旧选中动画重新送入播放器 |
| 右侧动画与左侧编辑目标 | 同一个选中资源有一致的上下文 | 右侧切换 Active clip 与左侧 `groups.motion` 分离 | 容易预览 B，却仍对 A 做导入、裁剪或时长编辑 |

原因涉及三处状态的职责：包根目录决定场景集合；资源选择决定编辑目标；动画选择决定播放目标。修改前的 GVS 将这三者部分绑定到了同一个成员索引上。

## 2. 调整后的操作约定

### 打开与加载

1. 从侧栏进入 GVS Unit Model Editor，立即显示共享工具栏、左侧资源区、中央 Three.js 和右侧属性区。
2. File 中打开已解包的 GVS 模型包，或从原始 PS4 `.bin` 解包到新目录。
3. 以当前 GVS manifest 为边界列出全部 NUMDLB，构建一个模型集合。无需逐个点击文件夹加载。
4. 模型显隐、活动模型、相机和 meshes 操作使用现有共享预览控件。models shown 的分母代表已加载的模型集合。
5. 选文件、搜索、过滤资源、展开目录或切换左栏页面，都不替换模型集合。保存会改变模型数据时，允许按包根目录刷新预览。

全部加载意味着预览中可能同时出现身体、武器和其他部件。是否显示某个实例由模型显隐控件决定；这不等于 MSC 在游戏中对模型进行挂接、变形或调度。编辑器不在打开包时执行 MSC。

### 资源选择与编辑

| 用户动作 | 预期结果 | 场景集合 |
| --- | --- | --- |
| 单击目录 | 展开 / 收起；保留原有树操作 | 保留 |
| 单击 NUMDLB / NUMSHB / NUMATB / NUSKTB / NUHLPB / joint 数据 | 选择文件，打开支持的检查或编辑界面 | 保留 |
| 单击 Param | 选择表并进入参数编辑上下文 | 保留 |
| 单击 NUANMB | 选择该动画并播放，动画编辑也指向该成员 | 保留 |
| 在右侧 Active clip 中选择 NUANMB | 切换当前动画并同步编辑目标；播放控制沿用共享界面 | 保留 |
| 单击 MSC | 使用当前包成员打开脚本工作台 | 保留 |
| 单击 NUTEXB | 查看该纹理，提供现有导入 / 导出操作 | 保留 |
| 修改并保存成员 | 写回该 GVS 包的成员；更新状态与相关预览 | 按包刷新 |
| 右键目录 / 文件 | 操作右键目标：打开路径、复制路径及支持的结构操作 | 单纯查看操作保留 |

未保存草稿和正在进行的写入仍受守卫保护。换包、换编辑目标、关闭和重新打包不得丢弃草稿或越过正在执行的写入。

### Motion 与 Active clip

- 目录来源是当前 GVS 包的完整成员清单，不以当前 NUMDLB 所在目录为搜索边界。
- 每个活动模型都能选择同一包内的完整动画目录。
- 列出动画只需要成员路径，不批量解析全部动画帧。选中后才读取清单、轨道和采样。
- 左侧点击仍然播放所选动画；切换资源分类或返回 Motion 页面本身不自动播放第一条动画。
- Active clip 选择和导入、裁剪、时长编辑必须指向同一 GVS 成员。
- “目录中存在”与“当前解码器支持”是两件事。不支持的原始动画仍显示在目录中，播放时提供具体错误；不得静默丢掉该成员或改写其格式。
- GVS 动画写入保持原始版本及 v1.2 时间基准；不经由 EXVS2 默认写入路径。

## 3. 左栏信息架构

主页面与资源类别分成两层，保持原有三栏桌面编辑器布局。

| 主页面 | 内容 | 空态 |
| --- | --- | --- |
| Hierarchy | manifest 文件树；搜索、类别过滤、格式过滤、键盘导航、右键操作 | 无包时提示打开 / 解包；过滤无结果时明确提示 |
| Textures | 当前包内 NUTEXB 的集中浏览、搜索和选中；接入现有预览及导入 / 导出 | 明确没有纹理 |
| Icons | 当前 manifest 中明确属于 `weapon_icon/` 的 NUTEXB；使用 GVS 成员读写 | 当前角色包没有图标时解释资源归属 |

Hierarchy 的类别应真正约束下方文件树，同时保留命中成员的祖先目录与原始节点路径。筛选不得重建一份可写的假树，也不得改变真实 member index。

| 类别 | 包含 | 排除 |
| --- | --- | --- |
| All | 当前角色包的全部成员 | 无 |
| Models | NUMDLB、NUMSHB、NUMATB、NUSKTB、NUHLPB、joint 等模型支持数据 | NUTEXB、Param、Motion、MSC |
| Param | manifest / bundle 识别出的参数表 | 普通 `.bin` 与其他不明数据 |
| Motion | NUANMB | 其他模型文件 |
| MSC | 已识别的脚本成员 | 未识别为脚本的 Other |
| Other | 剩余成员，例如碰撞、SHL 或不透明数据 | 已归入其他类别的成员与纹理 |

分类以资源身份为依据，不能仅用 `.bin` 扩展名区分 Param。计数取真实成员目录；模型文件计数、NUMDLB 实例数和当前可见模型数必须有不同含义。

当前指定目录的 Models 分类有 105 个模型支持文件，其中 15 个是 NUMDLB 模型入口。Textures 为 27，Icons 为 2，Motion 为 406，MSC 为 3，All 为 560。Models 的 105 不能当作视口的模型实例总数。

视觉上沿用项目现有主题、图标库、紧凑树行和组件，不引入新框架。主导航有足够的点击区域和选中反馈；分类使用有文字的控件，长标签不连成一串；数字使用等宽数字；搜索、加载、错误、空结果及键盘焦点都应有明确状态。

资源列表复用已解码纹理的缩略图缓存。没有缓存时显示文件图标，选择成员后使用现有完整预览；列表不会为了打开一个页面而额外批量解码全部纹理。

## 4. Textures 与 Icons 的真实边界

用户提供的角色包：`E:\XB\gvs_mod\002chara\001gundam_001gundam_001`。

该包共有 560 个成员，包括 15 个 NUMDLB、29 个 NUTEXB、406 个 NUANMB、10 类参数表，以及 MSC、helper、碰撞和其他数据。本轮重新盘点发现，29 个 NUTEXB 实际分为 27 张 `textures/` 模型纹理和 2 张 `weapon_icon/` 图标。两种资源应分别显示，不能重复计数或将模型纹理冒充图标。

当前目录的两个图标成员是 `weapon_icon/001_001_001_BEAMRIFLE.nutexb` 和 `weapon_icon/001_001_001_BAZOOKA.nutexb`。Icons 页从实际 manifest 识别、选择和预览这些成员，导入 / 导出沿用 GVS 成员接口；不创建一套 OB 图标结构。没有此类成员的旧包显示准确空态。独立 GUI 包中的其他图标仍归属 GUI 包；本次不将其他包静默合并进 `002chara`，也不要求设置额外的 GVS workspace / mod 目录。

这使界面层级与 EXVS2 对齐，同时保留当前包实际的资源组织。旧快照未发现图标，不能据此推断当前目录也没有图标。本轮只读盘点覆盖全部 560 个成员，并检查原始来源、sidecar 和成员文件的前后 SHA；均未改变。完整的跨 GUI 包图标编辑仍需要独立的资源定位、归属和输出设计，不能由模型包的一次 repack 代替。

## 5. 继续保留的格式差异与能力边界

| 项目 | EXVS2 | GVS |
| --- | --- | --- |
| 会话身份 | EXVS2 默认类型 | 显式 `type: "gvs"` |
| 包结构 | EXVS2 FHM2D 结构与模型分组 | GVS PS4 包 manifest、原始节点和类型顺序 |
| 编辑器入口 | 直接进入三栏模型编辑器 | 同样直接进入，不增加列表或 workspace 设置页 |
| 模型目录解析 | EXVS2 模型发现与依赖解析 | GVS manifest 解析与旧 / 新解包目录别名 |
| 预览集合 | 现有 EXVS2 集合服务 | GVS 会话本地集合，避免污染另一种类型 |
| Param | EXVS2 默认 schema / codec | GVS 原生 descriptor、行来源与空表模板 |
| 动画编辑 | EXVS2 默认 adapter | GVS 成员 adapter，保留原始版本与时间基准 |
| 纹理 / 图标目录 | EXVS2 专用 inventory | GVS manifest；模型纹理与独立 GUI 图标分开 |
| 模型管理写操作 | EXVS2 模型分组与导入流程 | GVS 实际节点与成员操作；不调用 OB 结构写入器 |
| 导出 | 现有模型导出流程 | 共享几何导出界面；受当前加载集合约束 |
| 保存 | 对应 EXVS2 成员格式 | 写入当前 GVS 包成员 |
| 打包 | EXVS2 原有路径 | 整个 GVS 包输出原名 `HASH.bin`，PS4 格式 |

模型分组新增 / 替换 / 移除现通过共享模型管理器和独立 GVS staged writer 实现，不能直接调用 EXVS2 分组 writer。SHL folder index、Common pack、OB 图标绑定和 FHM2D motion bundle 调度仍不能套用到 GVS；“模型一起加载”也不等于增加跨游戏格式转换。

已知原始 `motion/509.nuanmb` 使用当前解码器不支持的 ANIM 1.2 轨道类型。此前实包检查中其余 405 条可解码 / 采样。这不是隐藏该动画的理由：完整目录仍应包含 406 条；修改不支持的成员会被严格 repack 校验拦截。

## 6. 保存与重新打包

Model、Param、Motion、MSC、Other、Textures 是同一角色包的不同编辑视图，不是六个输出包。

1. 保存具体成员后标记验证过期，重新获取实际包信息。
2. Repack 前执行 GVS unit preflight，核对原始来源、manifest、路径、类型、成员数据和依赖。
3. 用户选择输出原名 `HASH.bin`，保护原始游戏包、当前解包目录、sidecar 和其他引用包。
4. 写入临时输出，重新打开并核对完整容器、树、类型顺序、成员数量及每个 payload。
5. 检查输入在打包过程中是否变化，通过后才替换目标。

导航和分类重设计不得缩小这个范围。即便当前仅查看 Motion，repack 仍须带上模型、纹理、参数、脚本和全部其他成员。未改动的不支持数据必须有原始来源及字节一致性证明，不能只凭文件名放行。

## 7. TDD 与验收条件

| 范围 | 必须验证的行为 |
| --- | --- |
| 整包加载 | 打开包按根目录发现全部模型；同包选文件不重复加载；换包 / 保存刷新有正确生命周期 |
| 模型集合 | 多个模型同时存在；models shown 显隐操作保留其他实例；切换活动模型不清空集合 |
| 动画目录 | 读取全部 manifest NUANMB；不同活动模型都能看到完整列表；不预先解析 406 条动画 |
| 动画交互 | 文件点击仍播放；Active clip 同步编辑目标；单纯切类别不会覆盖当前 clip 或自动播第一条 |
| 树分类 | Models / Param / Motion / MSC / Other 无交叉误分；保留祖先、原始节点路径和 member index |
| Textures | 集中列出 NUTEXB；搜索和选中有效；预览 / 导入 / 导出仍限定当前成员 |
| Icons | 页面显示真实 `weapon_icon/` 成员；无图标时显示准确空态；模型纹理不冒充图标，不调用 OB 图标写入 API |
| 编辑守卫 | 草稿、忙碌、取消打开、失败打开和切换目标均保留既有保护 |
| 类型回归 | EXVS2 默认 adapter、集合服务、资源结构与写入路径不变 |
| 真实目录 | 指定角色包列出 15 个模型、406 个动画、27 个模型纹理和 2 个图标；源文件保持只读 |

前端测试先确认上述差异会失败，再修改实现；最终记录具体测试和实包验收结果。测试通过不等于已完成游戏内运行验证，也不代表全部动画与每个模型骨架兼容。

## 8. 实现定位

- EXVS2 参考：`src/page/UnitModelEdit/page.tsx`、`components/UnitModelHierarchyPanel.tsx`、`components/UnitModelTexturePanel.tsx`。
- GVS 页面与选中目标：`src/games/gvs/modelEditor/GvsSessionPanel.tsx`。
- GVS 资源树：`src/games/gvs/modelEditor/GvsSessionTree.tsx`。
- GVS 预览接入：`src/games/gvs/modelEditor/GvsModelViewport.tsx`。
- 共享集合与 Motion 状态：`src/components/ssbh-model-preview/SsbhModelPreviewContext.tsx`。
- 类型分流：`src/components/ssbh-model-preview/previewAssetSource.ts`。
- GVS 原生解析与整包验证：`src-tauri/src/gvs/model_preview.rs`、`src-tauri/crates/gvs/src/model_validation.rs`。

更详细的二进制和重新打包约定见 [GVS character model editor](gvs-unit-model-editor.md)。

## 9. 本轮实现与验证结果

上述整包加载、资源导航、分类过滤、全包动画目录和编辑目标同步已落地。共享 EXVS2 默认分支保持独立；本轮没有修改 Rust codec 或重新打包规则。

TDD 中先记录了以下失败，再修复：只加载 1 个而非 15 个模型、缺少 406 条全包动画目录、动画选择缺少前置守卫、旧动画覆盖模型文件选择、显式清空选择回退到旧模型，以及嵌套空目录丢失祖先。

| 验证 | 结果 |
| --- | --- |
| 导航、资源分类、资源列表、树操作 | 首批 4 个文件 38 项通过；后续新增空目录回归通过 |
| 真实 Provider、类型分流、Motion 面板 | 3 个文件 14 项通过；最终文件夹选择修复后 Provider 6 项再次通过 |
| 统一回归 | 覆盖 17 个文件；首轮 83 项中 81 项通过，其余为 EXVS2 用例超时和当时正在修复的空选择边界 |
| 最终定向复验 | EXVS2 隔离与完整资源分类文件共 9 项通过；空选择由最新 Provider 6 项通过覆盖。最终 84 个不同用例分批通过 |
| TypeScript | `pnpm exec tsc --noEmit --pretty false`，退出码 0 |
| 最终源码审查 | 无剩余阻塞；确认 GVS 守卫、类型隔离、原始节点索引和完整动画目录 |
| 指定实包只读盘点 | 15 个模型入口、406 个动画、27 个模型纹理、2 个图标；560 个成员无缺失，成员 / sidecar / 原始 archive 前后 SHA 未变 |

本地测试日志位于 `tmp/gvs-unit-model-editor/`：`workflow-parity-final-tests.log`、`workflow-parity-recheck.log`、`package-preview-final-green.log`、`package-preview-package-final-green.log`；实包快照为 `whole-unit-inventory-readonly.json`。前两个统一回归结果分别保留首轮失败和最终定向复验，不覆盖失败证据。

Provider 回归验证了 15 个模型实例及 draw 同时存在、隐藏一个后为 14 个可见、选择与属性面板重挂载不重建几何、目录登记不读取 406 个动画轨道、显式文件点击开始播放，以及拒绝切换时播放和写入目标保持不变。已有原生实包验收覆盖 15 个模型逐个加载；本轮重新做了完整目录与 SHA 盘点，没有再次改写源包。

本轮没有进行桌面 GUI 实开或游戏内测试。`motion/509.nuanmb` 的已知解码限制仍保留；这不影响完整列出它，也不放宽严格 repack 对不支持成员的原始字节证明要求。

## 10. 模型与贴图管理后续阶段

后续 modding 阶段改用同一个 VS2 模型管理器、Texture Panel、Icon Panel 和导入 / 确认对话框，而非简化列表。完整的源码参考矩阵、所有权、TDD 和实包闭环要求见 [完整开发计划](../superpowers/plans/2026-11-08-gvs-unit-model-modding-parity.md)。

模型新增、三种替换和移除均通过 GVS native 依赖闭包 / 版本归一化；批量纹理修改与图标顺序通过单次 GVS 事务。原始树写入也统一经由 staged proxy。界面的 busy / draft、取消、外部编辑守卫和引用材质直开编辑器一并接入。

特殊原始 `textures/26.nutexb` 为 SSBH TEX 1.0，不能冒充可编辑的 NUTEXB footer 图像。它保留真实库存和原始证明，显示能力限制并跳过自动解码；其他受支持纹理仍可正常编辑。该限制与完整管理工作流分别记录，不能以库存读取失败隐藏整个模型包。
