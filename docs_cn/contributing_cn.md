# 贡献指南

[文档][doc:docs] · [共享规范][doc:conventions] · [English][doc:contributing:en]

## 变更流程

修改行为前，从文档地图确认公开归属，并阅读 Core 实现说明。从已确认目标创建 fix/、test/、docs/ 或 refactor/ 专项分支，保留无关工作，并行任务使用独立工作树。按所属首次使用指南准备环境。

公开契约、实现、调用方、示例和两种语言文档同步修改。编辑编写的模式并重新生成消费者；[契约地图][doc:contracts]标明源码。提交前运行相关检查。发布时遵循[发布流程][doc:conventions.change-and-release-workflow]。

<a id="documentation-ownership"></a><a id="doc-contributing-documentation-ownership"></a>

## 文档归属

**从根 README 开始：** 仓库根 README 是唯一顶层阅读入口；中英文版本是同一入口的语言镜像。文档目录 README 是从属的详细地图，不再另设起点。按读者任务从概念介绍逐步进入操作、设计、接口、SDK 与 CLI 细节。每个详细页面有一个主要阅读父级，开头交代背景，并链接进一步细节；概览先解释主题与选择，再给出链接。生成目录导航放在阅读引导之后。相关阅读、排障快捷路径和直接查阅参考仍可跨级链接。

**稳定主题引用：** `docs/topics.toml` 集中维护页面与主题身份、英文／中文目标以及主要阅读父级。正文使用 `[CLI 指南][doc:isos.cli]` 这样的引用；格式器在标记块中生成 GitHub 可直接使用的相对 Markdown 链接定义，不手改生成块。新增主题时先登记双语目标和父级，再从父级概览链接该主题；所有主要阅读路径最终回到根 README。目标路径或章节变化时，只修改登记表中的对应语言目标并重新生成引用；ID 保持稳定。保留已有锚点，必要时添加稳定显式锚点。源码、资源和外部 URL 继续使用普通链接；生成目录及节点表遵循其现有生成机制。

| 归属 | 内容 |
| --- | --- |
| architecture.md | 全系统职责及跨核心数据流 |
| start/{isos,ei,eos}.md | 安装、配置、运行及恢复 |
| package.md | 软件包管理操作 |
| api/sdk/ | 编写、注册、worker／ABI 协议与兼容性 |
| api/server/ | 请求、响应、准入、错误及连接生命周期 |
| api/type/ | 复用载荷字段、验证、单位与示例 |
| node/ | 具体内置节点的可用性、端口、设置及特殊行为 |
| core/ | 算法、状态、并发、存储及实现限制 |
| contributing.md | 仓库流程与验证入口 |
| changelog.md | 仓库历史与当前版本身份 |

**唯一归属：** 每项功能说明、定义、流程与示例仅保留一处。上层页面可以简述用途来引导读者，再链接详细归属。服务器契约不解释 UI 渲染，节点参考链接共享载荷，首次使用链接算法和编写契约。

**局部变更：** 新增或修改一项功能，通常只需更新所属页面及其中文镜像。只有其他页面自身的契约、操作步骤或导航发生变化时，才需要同步修改。字段清单、默认值、可用性与流程由所属页面维护，其他位置使用稳定链接，避免局部功能变化牵动无关指南。生成引用通过其来源更新。审查时明确变更事实及其归属，并检查入站引用是否复制细节。如果修改一个默认值、端口或受支持实现就需要改动无关概览，应将这些副本替换为链接；仅当另一契约或流程确实变化时，才保留对应修改。

**节点开发：** 普通节点改动应集中在声明及实现文件，必要时增加一个相邻辅助文件。复用 SDK 的声明、编解码器、注册和生命周期机制。简单节点若需要超过两个手写实现文件、重复基础设施代码或 Core 特例，先识别缺失通用机制，通过聚焦前置改动补齐。Schema、生成产物、文档和必要边界测试不计入这个设计信号，不能为了文件数压缩无关逻辑。任务通过声明输入、输出和生命周期契约协作，使用小型同位置测试或契约 fake 独立开发；真实边界交付和 Stop 检查仍需执行。Core 保持可复用，节点特有策略留在节点旁。公开接口与文档遵守同一归属边界。

**配置来源归属：** 操作默认值归类型化实现与具名所有者预设。`config/isos.toml` 和 `config/ei.toml` 保存注释式操作默认值、单位、边界及示例参考；注释不提供运行时值。`config/prompt.toml` 拥有生效提示数据；`config/eos.toml` 是唯一共享资源映射。不要保留第二份生效默认文件，也不要求复制示例。只有有意取消注释的设置覆盖内置值；源码开发差异放入被忽略的 `.env`。提示模板和资源声明仍是作者定义的生效数据。私有路径、端点和凭据不进入源码；工厂资源不链接到私有覆盖。构建指纹排除设置说明，保留实现／数据输入。安装测试须证明注释参考无需激活即可使用，且私有覆盖被排除。参见[配置设置][doc:isos.first-use]。

**显式配置：** 声明节点设置、默认值、单位、限制和覆盖来源，或链接归属依赖的权威契约。执行前解析运行配置；节点不能自行补充端点、隐藏环境覆盖或未声明策略。版本化协议及安全不变量与可配置设置保持区分。记录节点使用的非 SDK Core 服务，并让其支持能力和配置来源可供检查，同时脱敏机密信息。检查结果必须区分编写值、声明默认值和归属方报告的有效状态。载荷注册遵守[数据类型注册契约][doc:sdk.node.unified-datatype-registration]，不新增节点私有目录。

**分组：** 相关内置节点可以合并为层或功能页面，每个具体类型保留简洁声明。简短设置、时序、可用性和 Stop 说明使用粗体提示或表格。标题用于可导航主题，不为每个短段落建立章节。概览先解释主题再给出阅读路径，不创建仅重定向或重复目录的页面。

**行文：** 遵循[共享写作规范][doc:conventions.documentation-structure-and-writing]（v2.0.1），按读者任务选择合适的呈现形式。保留契约、边界、可用性和 Stop 行为；明确标记未实现的工作。移除实现日记、复制的签名和重复警告。

**翻译与移动：** 对齐中英文路径、示例与含义。移动前查找 Markdown 链接、源码／配置字面路径、夹具预期及生成标记。调整移动正文中的相对链接，更新入站引用后删除旧文件。保留资源路径。主文档树之外面向读者的 Markdown 也保留同目录中文镜像，包括示例及夹具指南。AGENTS.md 是代理操作输入。docs 范围检查这些指南的镜像是否存在及标题结构。格式器拥有导航和标记 EI 表格；修改生成来源，不手改生成块。

**软件包：** 包所属节点保留在包文档中。其 README 说明用途、平台、精确发行版、配置与 Run／Stop、声明、迁移及资格验证，并链接共享 SDK／类型。直接调用库属于 SDK；节点参考只包含仓库提供的图类型。

<a id="version-changes"></a><a id="doc-contributing-version-and-contract-changes"></a>

## 版本与契约变更

[变更记录][doc:versions.current-version-identities]拥有当前独立版本身份。产品版本变化同步更新工作区／EI／UI 清单、独立 `isos-foundation` Python 包及平台 wheel 元数据、contract/version-support.toml、锁文件与发行元数据。不兼容公开载荷、类型或 ABI 需要独立受支持身份；不得替换不可变软件包发行版，也不得仅改图版本字符串进行迁移。

Foundation C ABI 身份独立演进：不兼容变更同步更新规范头文件、原生导出、Python loader 接受的 ABI、一致性夹具及双语[基础契约][doc:sdk.foundation]。Foundation wheel 从匹配的工作区源码构建并包含原生库；安装／运行失败不得静默选择 Python 回退。

选择新的保存图格式版本前，先检查最近适用公开发行版的版本映射（`contract/version-support.toml`，旧版为 `config/version-support.toml`），再递增其中的图身份。产品标签和未发布的开发格式编号不能作为此基线。在变更记录中写明所选发行版与图版本。

先定义兼容性与受影响读取器，再更新编写契约、实现、消费者、夹具和两种语言。检查生成差异。软件包资格验证与发布要求由[软件包契约][doc:sdk.package]定义。

<a id="development-checks"></a><a id="doc-contributing-verify-the-changed-boundary"></a>

## 验证变更边界

先运行专项检查，再根据变更行为运行有依据的广泛检查。把精确命令、选定源码／二进制／软件包身份、环境及完整输出保存在被忽略的 `data/test/<run-id>/`。在所属指南或审查说明中记录简短结果，仅包含边界结果、重要限制和可复现命令。完整日志、临时套件数量和源码／资产摘要保存在忽略的证据目录。debug 仅用于实际日志级别或命令，不作为普通操作的标签；检查应直接说明其作用。区分已有失败、未运行的门槛及新增回归；过去通过的数量不能作为当前源码资格证明。

从仓库根目录使用统一入口。重复 scope 参数可组合检查，省略时运行全部范围。--list 只预览命令；--format 在检查前格式化选定的 docs、EI 或 Rust 文件。

```sh
python3 scripts/check.py --scope docs
python3 scripts/check.py --scope ei --scope ui
python3 scripts/check.py --scope rust
python3 scripts/check.py --suite camera-control
python3 scripts/check.py --scope docs --format
python3 scripts/check.py --scope all --list
```

| 范围 | 内容 |
| --- | --- |
| docs | Markdown 格式、标题／围栏／表格结构、生成参考、双语镜像、JSON 示例、链接及文档夹具 |
| contracts | 清单、传输契约、EOS 模式、EI 绑定、北向模式、OpenAPI 及 UI 绑定 |
| ei | 格式、Ruff、Pyright、导入规则及 EI 套件 |
| rust | 格式、严格 Clippy、工作区构建及串行所有者套件 |
| ui | UI 套件、类型检查、两种浏览器构建及 TUI 构建 |
| installer | 产品安装器检查 |

使用 --suite model-monitor、--suite camera-control 或 --suite robot-motion 运行定向边界检查。这些源码检查不启动实际部署，也不代表真实浏览器交互、硬件或软件包发行资格。专门故障探针、基准及软件包资格验证保留所属命令。

入口选用准备好的 EI 解释器，EI_PYTHON 可覆盖。运行前先安装依赖。命令、工作目录、退出状态与完整输出写入新建的忽略目录 data/test；--output 可指定其他新目录，已有证据不会被覆盖。首个失败会停止后续步骤。Rust 范围调用已有工作区入口，构建所有者程序、遵循 CARGO_TARGET_DIR 并选用开发所有者；详细日志位于该范围输出中标明的目录。检查可能产生构建产物和工具缓存；仅 --format 会格式化源码。

Rust 范围在目录检查前构建所有者程序。运行 EI 目录探测前，按 [EI 首次使用][doc:ei.first-use]准备其环境。缺少 `aether-profile` 或 EI 启动器属于环境准备失败；保留输出，修正二进制选择后重跑。

仅在更新编写输入时，不带 `--check` 运行生成器。EOS 绑定生成器先暂存完整软件包，仅在 protoc 成功后切换。检查生成差异及分发内容；私有程序与测试夹具不得意外进入公开 wheel 或产品归档。

运行时工作须按适用情况在真实所有者边界验证成功、畸形／拒绝输入、依赖失败、重复／过时身份、取消和 Stop。模拟测试不能证明真实控制器延迟或物理 Stop。EOS 工作应验证持久预留、不确定结果、预留 Stop 容量与工作进程回收；EI 工作应验证完整发现、证据边界与操作核对；客户端应协调运行变化并保留命令不确定性。本地计数或日志消息不能替代所有者健康或终态证据。

**结果记录与清理：** [测试与基准结果][doc:testing]保存精选的带日期结果、测量限制及证据退役流程。原始本地日志属于临时评审材料。

**配置验收：** 运行 `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_standard_config.py ei/tests/ei/test_backends_config.py tests/test_product_release.py crates/isos/tests/test_product_installer.py tests/test_rust_build_cache.py tests/test_public_snapshot_policy.py`，再运行 `cargo test -p isos app::config::tests`、`cargo test -p isos app::isosui::tests` 和 `cargo test -p isos app::cli::product::tests`。验证合并默认值保持有效值、部分覆盖继承默认值、畸形来源被拒绝、旧本地覆盖保留优先级，以及带标记的私有文件不会进入软件包。带日期的结果保存在[测试结果][doc:testing]中；旧原始运行已在摘要后退役。

**数据类型注册验收：** 运行 `cargo test --locked -p node-sdk -p eos-node-sdk -p aether-node-profile -p isos-node -p aether-node`、`cargo test --locked -p isos --test edge_admission` 和 `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_datatype_registry.py ei/tests/ei/test_sdk_definition.py ei/tests/ei/test_sdk_export.py ei/tests/ei/test_node_registry.py ei/tests/ei/test_node_payload_contracts.py`。两个 SDK 使用同一一致性夹具；测试覆盖标准身份兼容性、贡献冲突、描述符完整性、载荷拒绝和归属语义。下述节点调试验收还在真实服务边界检查选定数据类型描述符及来源。日志保存在忽略的 `data/test/<run-id>/` 下。

**图需求与 profile：** 使用隔离 `XDG_DATA_HOME`，从分别引用同一测试包不同版本的图创建两个 profile，逐个从图安装并检查其选中目录。验证同图版本冲突被拒绝、不兼容 IsOS 范围在下载前失败、手工汇总仅由 `pkg requirements` 显式刷新，且保存/迁移保留拓扑及已编写版本范围。检查 profile 选择、已应用快照和活动运行阻止卸载，再成功移除无引用版本。将精确命令、版本及完整输出保存到 `data/test/<run-id>/`；本地检查不代表软件包发布资格。

**源码软件包与依赖计划：** 运行 `cargo test -p isos domain::packages`、`cargo test -p isos --test package_profiles_cli` 和 `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_node_registry.py`，覆盖无 Git 的当前磁盘源码构建、依赖获取前批准、完整 profile 选择、归档大小边界、构建失败保留及不覆盖编辑的图导入。更广管理器检查使用新构建 EOS profile：先运行 `cargo build -p aether-runtime --bin aether-profile`，再运行 `ISOS_AETHER_BIN_DIR="$PWD/target/debug" cargo test -p isos`。这些检查不代表已发布版本或物理硬件资格。

**图软件包验证：** `cargo test -p isos --test graph_requirements_cli --test package_profiles_cli` 已通过，覆盖可移植需求、隔离选择、精确版本移除和旧主目录保护。全新 profile 还通过真实 EI 与 EOS mock 归属方的精确修订 Apply、自动 `run --no-ui` 及已确认部署 Stop；不兼容产品范围和过期 Apply 修订均被拒绝。这些检查证明 mock 运行时边界；完整命令与归属方回执保存在忽略的 `data/test/graph-package-profiles/` 下。

**演示迁移验收：** 构建当前归属方后，运行 `ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" cargo test --locked -p isos --bin isos -- --test-threads=1` 和 `ei/.venv/bin/python scripts/test_robot_graph.py`。这些检查将 CLI 与 API 草稿和标准演示节点映射比较，保留已有保存文件，并验证布局覆盖、相机路径与图组合。包准入使用隔离主目录和当前已验证 MuJoCo 候选，再按[首次使用流程][doc:isos.first-use.vision-model-robot-graph]验证并 Apply 初始化图的准确修订。该准入检查不启动模拟器或模型服务，也不代表物理执行合格。EOS profile 测试覆盖小数相机频率及声明数值边界。完整输出保存在忽略的 `data/test/<run-id>/` 下。

**演示磁盘加载验收：** 运行 `cargo test --locked -p isos domain::graph::starter::tests`、`cargo test --locked -p isos app::server::routes::graph_pool::tests` 及 `cd ui && npm test -- src/components/isos/NodeGraphManager.selected-catalog.test.tsx`。这些单元和客户端模拟检查已通过，覆盖磁盘图及设置、坐标与镜像重载，按准确修订保存至 `demo`，以及过期写入、文件缺失、Git 冲突标记的拒绝，且不会替换源文件。检查不启动硬件。完整日志保存在忽略的 `data/test/<run-id>/` 下。

**节点调试验收：** 使用 `cargo build --locked -p isos -p aether-runtime` 构建当前归属方可执行文件，再运行 `ei/.venv/bin/python crates/isos/tests/node_debug_cli.py`。此隔离的真实服务器/mock 运行时检查验证 EI 类型化发布与被动 echo、EOS 观测 echo、无效载荷/端口/允许列表拒绝、过期 run 和保存版本拒绝、Ctrl-C 分离及 Stop。归属方单元套件还覆盖 EOS 正常 worker 投递、worker 失败和被覆盖的 EI 样本。运行 `cargo test --locked -p aether-system --lib` 及 `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_node_debug.py`。本次交付的这些检查已通过，仅证明该 mock/运行时边界，不证明硬件或已发布软件包。将 ISOS_DEBUG_EVIDENCE 设置为被忽略的绝对目录，可保留集成环境及日志。

**服务器连接验收：** 同一真实服务器冒烟检查还覆盖包装图输入经过按钮 → EI → EOS mock 机械臂的完整链路、终态结果、重复事件去重、保留归属方身份的 manager 重启，以及每个控制 socket 存在未完成请求时的状态读取和 Stop。运行 `cargo test --locked -p isos-foundation`、`cargo test --locked -p aether-system --lib` 和 `cargo test --locked -p aether-server`，验证帧解析、有界连接积压、慢速对端、完整请求队列及关闭回归。构建当前归属方程序后，运行 `ISOS_AETHER_PROFILE_BIN="$PWD/target/debug/aether-profile" ei/.venv/bin/python -m pytest -q ei/tests/ei/test_cpu_bridge_owner.py ei/tests/ei/test_owner_transport.py ei/tests/ei/test_owner_bridge.py ei/tests/ei/test_owner_service.py ei/tests/ei/test_eos_link.py`。显式指定程序使缺少真实归属方可执行文件时失败而非跳过。这些检查覆盖内联/共享内存交换、并发通道复用、不重放的拒绝、Stop 取消及重新打开发现；不证明物理硬件延迟。完整日志保留在 `data/test/<run-id>/`。

**演示启动恢复验收：** 运行下列模拟/边界测试，覆盖缺包时保留图和精确修订、初始所属设置重试、已连接所属进程故障不自动重启、EOS 源码槽及篡改库拒绝，以及 UI 自动恢复且不重放生命周期操作。开发构建必须显式选择当前调试所属程序。隔离 HTTP 冒烟验证了缺包时服务可用，以及恢复已验证包后无需重启即可恢复目录。现场源码演示已通过 Apply、RoboCasa/EOS/EI 就绪、被动观测与实时摄像头读取，以及确认 Stop；这不验证实际硬件或模型任务成功。完整命令和收据保留在忽略的 `data/test/demo-open-launch-20261127/`。

```sh
ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" \
  cargo test --locked -p isos --bin isos -- --test-threads=1
cargo test --locked -p aether-node-profile
(cd ui && npm test && npm run typecheck && npm run build:local && npm run build:tui)
```

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project]

**深入阅读：**

- [R03 IsOS 控制授权交接用例][doc:crates.isos.tests.fixtures.control-grants]
- [R06 IsOS 依赖停止用例][doc:crates.isos.tests.fixtures.dependent-stop]
- [EI 阶段图夹具][doc:crates.isos.tests.fixtures.ei-stage-reader]
- [P04 生成配置夹具][doc:crates.isos.tests.fixtures.generated-config-preflight]
- [R04 所选 EOS 技能事件——设计夹具][doc:crates.isos.tests.fixtures.r04-skill-events]
- [IsOS 技能选择用例][doc:crates.isos.tests.fixtures.skill-selection]
- [代码与文档规范][doc:conventions]
- [EI Q03 固定归属方基准][doc:ei.tests.benchmarks]
- [连线契约夹具][doc:tests.fixtures.edge-contract]
- [EI HTTP 推理回放][doc:tests.fixtures.ei-model-inference]
- [EOS Vision 来源 Q01 用例][doc:tests.fixtures.q01-vision-provenance]
- [R02 gRPC 网关用例][doc:tests.fixtures.r02-grpc-gateway]
- [R03 准入夹具][doc:tests.fixtures.r03-admission-revision]
- [R07 UI 浏览器结果设计用例][doc:ui.tests.fixtures.browser-results]
- [测试与基准结果][doc:testing]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：docs_cn</summary>

浏览本目录的文档及下级目录。

- [仓库](../README_cn.md)
- 同级文档：
  - [文档地图](README_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [共享契约与源码资源](contract_cn.md)
  - [代码与文档规范](conventions.v2.0.1_cn.md)
  - [IsOS 软件包管理器](package_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/README_cn.md)
  - [core/](core/README_cn.md)
  - [node/](node/README_cn.md)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <contract_cn.md>
[doc:contributing:en]: <../docs/contributing.md>
[doc:conventions]: <conventions.v2.0.1_cn.md>
[doc:conventions.change-and-release-workflow]: <conventions.v2.0.1_cn.md#doc-conventions-change-and-release-workflow>
[doc:conventions.documentation-structure-and-writing]: <conventions.v2.0.1_cn.md#doc-conventions-documentation-structure-and-writing>
[doc:crates.isos.tests.fixtures.control-grants]: <../crates/isos/tests/fixtures/control_grants/README_cn.md>
[doc:crates.isos.tests.fixtures.dependent-stop]: <../crates/isos/tests/fixtures/dependent_stop/README_cn.md>
[doc:crates.isos.tests.fixtures.ei-stage-reader]: <../crates/isos/tests/fixtures/ei_stage_reader/README_cn.md>
[doc:crates.isos.tests.fixtures.generated-config-preflight]: <../crates/isos/tests/fixtures/generated_config_preflight/README_cn.md>
[doc:crates.isos.tests.fixtures.r04-skill-events]: <../crates/isos/tests/fixtures/r04_skill_events/README_cn.md>
[doc:crates.isos.tests.fixtures.skill-selection]: <../crates/isos/tests/fixtures/skill_selection/README_cn.md>
[doc:docs]: <README_cn.md>
[doc:ei.first-use]: <start/ei_cn.md>
[doc:ei.tests.benchmarks]: <../ei/tests/benchmarks/README_cn.md>
[doc:isos.first-use]: <start/isos_cn.md>
[doc:isos.first-use.vision-model-robot-graph]: <start/isos_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:project]: <../README_cn.md>
[doc:sdk.foundation]: <api/sdk/foundation_cn.md>
[doc:sdk.node.unified-datatype-registration]: <api/sdk/node_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package]: <api/sdk/package_cn.md>
[doc:testing]: <testing_cn.md>
[doc:tests.fixtures.edge-contract]: <../tests/fixtures/edge_contract/README_cn.md>
[doc:tests.fixtures.ei-model-inference]: <../tests/fixtures/ei_model_inference/README_cn.md>
[doc:tests.fixtures.q01-vision-provenance]: <../tests/fixtures/q01_vision_provenance/README_cn.md>
[doc:tests.fixtures.r02-grpc-gateway]: <../tests/fixtures/r02_grpc_gateway/README_cn.md>
[doc:tests.fixtures.r03-admission-revision]: <../tests/fixtures/r03_admission_revision/README_cn.md>
[doc:ui.tests.fixtures.browser-results]: <../ui/tests/fixtures/browser_results/README_cn.md>
[doc:versions.current-version-identities]: <changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
