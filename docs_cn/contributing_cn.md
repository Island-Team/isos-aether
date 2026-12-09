# 贡献指南

[文档][doc:docs] · [共享规范][doc:conventions] · [English][doc:contributing:en]

## 变更流程

修改行为前，从文档地图确认公开归属，并阅读 Core 实现说明。从已确认目标创建 fix/、test/、docs/ 或 refactor/ 专项分支，保留无关工作，并行任务使用独立工作树。按所属首次使用指南准备环境。

公开契约、实现、调用方、示例和两种语言文档同步修改。编辑编写的模式并重新生成消费者；[契约地图][doc:contracts]标明源码。提交前运行相关检查。发布时遵循[发布流程][doc:conventions.change-and-release-workflow]。

<a id="documentation-ownership"></a><a id="doc-contributing-documentation-ownership"></a>

## 文档归属

**从根 README 开始：** 仓库根 README 是唯一顶层阅读入口；中英文版本是同一入口的语言镜像。文档目录 README 是从属的详细地图，不再另设起点。按读者任务从概念介绍逐步进入操作、设计、接口、SDK 与 CLI 细节。每个详细页面有一个主要阅读父级，开头交代背景，并链接进一步细节；概览先解释主题与选择，再给出链接。生成目录导航放在阅读引导之后。相关阅读、排障快捷路径和直接查阅参考仍可跨级链接。

**名称首次出现：** 项目专用名称或命名空间在每个页面首次出现时应予以介绍。适用时给出全称、简称和职责，并链接权威参考。图中的专用标签在图前说明。

**稳定主题引用：** `docs/topics.toml` 集中维护页面与主题身份、英文／中文目标以及主要阅读父级。正文使用 `[CLI 指南][doc:isos.cli]` 这样的引用；格式器在标记块中生成 GitHub 可直接使用的相对 Markdown 链接定义，不手改生成块。新增主题时先登记双语目标和父级，再从父级概览链接该主题；所有主要阅读路径最终回到根 README。目标路径或章节变化时，只修改登记表中的对应语言目标并重新生成引用；ID 保持稳定。保留已有锚点，必要时添加稳定显式锚点。源码、资源和外部 URL 继续使用普通链接；生成目录及节点表遵循其现有生成机制。

| 归属 | 内容 |
| --- | --- |
| architecture.md | 全系统职责及跨核心数据流 |
| start/ | 安装、配置、GUI／CLI／TUI 操作与恢复 |
| api/node/ 与 api/type/ | 平台通用的节点声明、注册、端口与共享数据类型契约 |
| api/package/ | 外部软件包声明、构建与验证接口 |
| api/server/ | 各核心服务器的传输、请求、响应及错误 |
| specs/node/ | 按核心、层与组组织的内置节点及其行为 |
| specs/core/ | 按执行归属方分目录、按职责命名的核心模块 |
| 根目录 roadmap.md 与 roadmap_cn.md | IsOS、EI、EOS 唯一的双语交付计划、依赖与验收 |
| contributing.md | 仓库流程与验证入口 |
| release.md 和 changelog.md | 分别记录产品发布与历史变更 |

**唯一归属：** 每项功能说明、定义、流程与示例仅保留一处。上层页面可以简述用途来引导读者，再链接详细归属。服务器契约不解释 UI 渲染，节点参考链接共享载荷，首次使用链接算法和编写契约。根目录的统一路线图仅记录剩余工作与验收，不再维护第二份架构。独立规划文档可链接到所属指南，不纳入主题注册表与文档格式化范围。其他指南不添加指向规划文档的链接。

**局部变更：** 新增或修改一项功能，通常只需更新所属页面及其中文镜像。只有其他页面自身的契约、操作步骤或导航发生变化时，才需要同步修改。字段清单、默认值、可用性与流程由所属页面维护，其他位置使用稳定链接，避免局部功能变化牵动无关指南。生成引用通过其来源更新。审查时明确变更事实及其归属，并检查入站引用是否复制细节。如果修改一个默认值、端口或受支持实现就需要改动无关概览，应将这些副本替换为链接；仅当另一契约或流程确实变化时，才保留对应修改。

**节点开发：** 普通节点改动应集中在声明及实现文件，必要时增加一个相邻辅助文件。复用 SDK 的声明、编解码器、注册和生命周期机制。简单节点若需要超过两个手写实现文件、重复基础设施代码或 Core 特例，先识别缺失通用机制，通过聚焦前置改动补齐。Schema、生成产物、文档和必要边界测试不计入这个设计信号，不能为了文件数压缩无关逻辑。任务通过声明输入、输出和生命周期契约协作，使用小型同位置测试或契约 fake 独立开发；真实边界交付和 Stop 检查仍需执行。Core 保持可复用，节点特有策略留在节点旁。公开接口与文档遵守同一归属边界。

**配置来源归属：** 操作默认值归类型化实现与具名所有者预设。`config/isos.toml` 和 `config/ei.toml` 保存注释式操作默认值、单位、边界及示例参考；注释不提供运行时值。`config/prompt.toml` 拥有生效提示数据；`config/eos.toml` 是唯一共享资源映射。不要保留第二份生效默认文件，也不要求复制示例。只有有意取消注释的设置覆盖内置值；源码开发的可选覆盖可用被忽略的 `.env`。提示模板和资源声明仍是作者定义的生效数据。私有路径、端点和凭据不进入源码；工厂资源不链接到私有覆盖。构建指纹排除设置说明，保留实现／数据输入。安装测试须证明注释参考无需激活即可使用，且私有覆盖被排除。参见[配置设置][doc:isos.first-use]。

**显式配置：** 声明节点设置、默认值、单位、限制和覆盖来源，或链接归属依赖的权威契约。执行前解析运行配置；节点不能自行补充端点、隐藏环境覆盖或未声明策略。版本化协议及安全不变量与可配置设置保持区分。记录节点使用的非 SDK Core 服务，并让其支持能力和配置来源可供检查，同时脱敏机密信息。检查结果必须区分编写值、声明默认值和归属方报告的有效状态。载荷注册遵守[数据类型注册契约][doc:sdk.node.unified-datatype-registration]，不新增节点私有目录。

**分组：** 在所属功能页集中说明相关内置节点。先说明节点做什么，再介绍端口与交付方式、设置与默认值、所需服务或资源、可用条件，以及 Stop 如何处理待办工作。共同字段链接到[类型声明与已保存实例][doc:sdk.node]。链接文字说明目标页的功能或任务；标识确切类型、路径或托管规则时使用归属方名称。简短设置、时序、可用性和 Stop 说明使用粗体提示或表格。标题用于可导航主题，不为每个短段落建立章节。概览先解释主题再给出阅读路径，不创建仅重定向或重复目录的页面。

**行文：** 遵循[共享写作规范][doc:conventions.documentation-structure-and-writing]（v2.0.2），按读者任务选择合适的呈现形式。保留契约、边界、可用性和 Stop 行为；明确标记未实现的工作。移除实现日记、复制的签名和重复警告。

**翻译与移动：** 对齐中英文路径、示例与含义。移动前查找 Markdown 链接、源码／配置字面路径、夹具预期及生成标记。调整移动正文中的相对链接，更新入站引用后删除旧文件。保留资源路径。主文档树之外面向读者的 Markdown 也保留同目录中文镜像，包括示例及夹具指南。AGENTS.md 是代理操作输入。docs 范围检查这些指南的镜像是否存在及标题结构。格式器拥有导航和标记 EI 表格；修改生成来源，不手改生成块。

**软件包：** 包所属节点保留在包文档中。其 README 说明用途、平台、精确发行版、配置与 Run／Stop、声明、迁移及资格验证，并链接共享 SDK／类型。直接调用库属于 SDK；节点参考只包含仓库提供的图类型。

<a id="version-changes"></a><a id="doc-contributing-version-and-contract-changes"></a>

## 版本与契约变更

[变更记录][doc:versions.current-version-identities]拥有当前独立版本身份。产品版本变化同步更新工作区／EI／UI 清单、独立 `isos-foundation` Python 包及平台 wheel 元数据、contract/version-support.toml、锁文件与发行元数据。不兼容公开载荷、类型或 ABI 需要独立受支持身份；不得替换不可变软件包发行版，也不得仅改图版本字符串进行迁移。

Foundation C ABI 身份独立演进：不兼容变更同步更新规范头文件、原生导出、Python loader 接受的 ABI、一致性夹具及双语[基础契约][doc:sdk.foundation]。Foundation wheel 从匹配的工作区源码构建并包含原生库；安装／运行失败不得静默选择 Python 回退。

选择新的保存图格式版本前，先检查最近适用公开发行版的版本映射（`contract/version-support.toml`，旧版为 `config/version-support.toml`），再递增其中的图身份。产品标签和未发布的开发格式编号不能作为此基线。在变更记录中写明所选发行版与图版本。

引入新的软件包发行模式时，验证现有清单摘要与精确锁定，拒绝旧模式中的新必需字段，并用选定的依赖闭包验证构建、软件包安装与已安装图的准入。软件包模式版本独立于产品与图的版本。验证检查发布的依赖时，运行 `cargo test --locked -p isos --bin isos domain::packages::qualification::tests`，覆盖归档传递闭包的暂存、重复摘要校验与可变链接拒绝。

先定义兼容性与受影响读取器，再更新编写契约、实现、消费者、夹具和两种语言。检查生成差异。资格验证与发布要求分别由[软件包契约][doc:sdk.package]和[产品发行指南][doc:release]定义。

<a id="development-checks"></a><a id="doc-contributing-verify-the-changed-boundary"></a>

## 验证变更边界

对于同时提供引导式和高级入口的功能，先从干净安装开始完成常用流程，再通过显式 API 或 CLI 重复相同操作。比较解析后的配置和诊断信息。修改一个受支持的高级配置，确认引导式编辑器打开并保存后仍保留该项。对于包管理边界，应分别通过对应入口验证安装、草稿校验和归属核心准入。涉及运行时变更时，在隔离部署中使用兼容的预构建产品及包，记录运行就绪、故障处理和停止结果。在归属文档中记录所涉及的契约、准确的测试命令及结果。

修改 UUID 软件包存储或选择时，运行 `cargo test --locked -p isos --test package_index_cli`。确认签名 Center 可以提供名称和版本相同但 UUID 不同的软件包，并确认各精确选择在离线时保有独立的回执和配置。修改 UUID 的 Center 授权交接时，还须验证双签证明及批准、移除后恢复历史清单，并拒绝清单冲突及已退役授权方的新发布。验证证明分发时，使用隔离 Island-port 夹具导出的精确封装，对比批准前后的证明摘要及原回执。修改配置迁移时，验证预览只读、输入变化后旧批准被拒绝、批准复制保留源字节和已有不同内容的目标。即使 TOML 字节一致，也要确认槽位变化后须重新执行选择 Check。验证图切换时，先运行并停止使用具名槽位的生产夹具，再分别于切换前后注入故障。重启管理器，验证恢复后选中项的精确运行回执、归属方观测以及确认 Stop。使用已暂存的 MuJoCo 夹具及配套调试版启动器，在仅有环回接口的命名空间中运行 `python crates/isos/tests/uuid_cutover_product.py STAGE LAUNCHER`。脚本列出一次性暂存目录所需的文件。另建一次性暂存目录并加 `--named-profile`，验证多个已 Apply 的部署、共享选择及绑定写入被中断后的恢复，以及恢复期间对 Run 的隔离。

修改签名索引镜像时运行 `cargo test --locked -p isos --bin isos mirror_refresh_and_offline_import`。Island-port 的 MySQL 互操作夹具提供原始签名封装供 IsOS 导入。确认安装回执保留原始来源，且篡改的封装或归档会被拒绝。验证索引密钥轮换时，使用 Island-port 的轮换夹具推进两种索引，再向持有旧缓存和已安装软件包的 IsOS 部署导入继任封装。确认必须使用新的签名修订，且安装回执和按 UUID 记录的授权保持一致。

修改软件包中心来源设置时，运行 `cargo test --locked -p isos --test package_index_cli package_center_sources` 和 `cargo test --locked -p isos --bin isos package_catalog::source_tests`。验证离线导入和安装、移除及重新添加来源、索引回退拒绝和并发写入。检查回环来源准入及发现功能的已启用来源列表。运行 `npm --prefix ui test -- PackageDiscovery.test.tsx` 验证界面中的添加和移除流程。

修改软件包中心的批量刷新时，在仅有环回接口的网络命名空间中运行 `cargo test --locked -p isos --bin isos catalog_index::refresh::tests::batch_refresh` 和 `cargo test --locked -p isos --test package_index_cli package_index_batch`。确认批量操作逐来源报告结果，刷新失败保留原验证字节，已禁用来源不进入批量刷新。再运行软件包发现功能的界面测试，确认可读取已验证缓存的失败来源仍可浏览。

修改签名发现功能时，在仅有环回接口的网络命名空间中运行 `cargo test --locked -p isos --test package_index_cli signed_discovery`。用同一个离线签名夹具比较 CLI 和 HTTP 结果，包括筛选后的分页、精确发行身份以及已验证的历史包名。确认不兼容或无法读取的元数据仍能在未筛选的结果中显示。运行 `npm --prefix ui test -- PackageDiscovery.test.tsx` 验证界面筛选及发行详情。

修改签名软件包更新时，在仅有环回接口的网络命名空间中运行 `cargo test --locked -p isos --test package_index_cli signed_updates`。验证连续补丁候选、同来源授权、精确配置引用，以及索引缺失或过期时的行为。比较查看更新前已有图、具名配置和安装回执的字节。运行 `npm --prefix ui test -- IsosHome.package.test.tsx` 验证预览拒绝及显式下载批准。

修改软件包检查器时，运行 `cargo test --locked -p node-sdk package_check`、`cargo test --locked -p isos --bin isos domain::packages::package_check` 和 `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_package_check_sdk.py`。使用 `c++ -std=c++17 -Wall -Wextra -Werror -static -I eos/lib/node/include eos/lib/node/tests/package_check.cpp -o /tmp/isos-cpp-check-test` 构建并运行 C++ 协议夹具。在配备 bubblewrap、静态 C++17 工具链和 CPython 3.12 的 Linux 上，在仅有环回接口的网络命名空间中运行 `cargo test --locked -p isos --test package_check_files_cli -- --ignored`，验证原生链接、Python 归档安装、Check 和实时选择状态。仅改变文件字节，确认已保存的 TOML 修订保持不变且结果变为未检查。还应验证 Python 运行时字节变更会阻止安装，Run 会拒绝输入已变化的已应用版本。

修改检查器编写流程时，运行 `cargo test --locked -p isos --test package_checker_authoring_cli`。在具备相同工具和 Cargo 依赖缓存且仅有环回接口的 Linux 命名空间中，把 `ISOS_EI_TEST_PYTHON` 设置为 EI SDK 解释器的绝对路径，并用 `-- --ignored --test-threads=1` 运行同一目标。测试构建并验证每种脚手架，安装归档，移除检出目录，然后分别验证通过和拒绝的配置。Python 引导流程测试使用默认目标目录，确认再次准备到同一目录时会被拒绝，且目录原有字节保持不变。显式路径测试还会检查另行指定的输出目录。在使用 glibc 的 Linux 上验证某个特定的本地 CPython 3.12 安装时，将 `ISOS_TEST_CPYTHON` 设为该可信解释器的路径。CLI 步骤见[软件包编写流程][doc:sdk.package.scaffolds]。

验证套件导入时，检查摘要不符和不安全条目均被拒绝，并保留已存在的目标目录。将目标解释器准备的套件导入到 PATH 无 Python 的环境中，比对运行时文件，再移除套件和检出目录，对已安装的软件包检查可通过与应拒绝的设置。若仅将套件解释器替换为其他架构版本，导入时应失败。

验证经审查的旧发行版接纳时，使用 Island-port 的旧发行版互操作夹具。检查伪造证明、篡改归档和过期批准均被拒绝，并确认获批的接纳保留旧具名回执和精确归档。复制保存的配置并绑定节点图。删除 Center 配置及缓存后验证已安装 UUID 并执行 Sync。

验证继任来源恢复时，使用两个独立隔离数据库运行 Island-port 交接夹具。检查审查承诺被省略或修改，以及导入被篡改的归档元数据时的拒绝行为。移交 UUID 并从继任来源恢复已移除归档后，核对原保存图及具名回执字节，再删除 Center 配置并完成 Sync。

修改签名依赖处理时，使用配套的生产归属方产物，在仅启用环回接口的 Linux 网络命名空间中重跑原生 MuJoCo 资格验证测试。将 `ISOS_TEST_NATIVE_QUALIFICATION_FIXTURE` 设为夹具目录。其 `data/` 下应包含仅含原生服务的模式 `0.2.4` MuJoCo `0.2.8` 发行模板及对应归档，根目录应包含 `graph.nodes.json` 和 `package.toml`。模板命名为 `data/release-template.json`。测试要求托管运行确认 Stop，并在移除原始存储和索引后到达本地 GitHub 预检替身。暂存回执被篡改时，测试要求在预检前拒绝。

```sh
cargo test --locked -p isos --test package_index_cli -- \
  --ignored alias_qualification::qualifies_historical_dependencies_and_replays_checked_release_offline
```

要使用内置模拟图验证产品模式的完整进程边界，请先准备匹配的 IsOS、EOS 和 EI 构建。在仓库根目录运行 `python crates/isos/tests/mock_product_lifecycle.py --evidence data/test/mock-product`。测试使用一次性主目录和独立的归属方套接字，检查并 Apply 图，等待运行状态，然后要求确认 Stop。通过 `--bin-dir`、`--ei-bin-dir`、`--ei-python` 和 `--ei-defaults-dir` 选择已准备的产品构建。

验证发行包时，将精确归档重新安装到空前缀，并使用 `--product-prefix PREFIX` 运行同一生命周期。已安装的启动器选择配套归属方及配置。请一并保留安装发行身份、doctor 结果及相互匹配的 Run 回执和 Stop 证据。

为 `--product-prefix PREFIX` 添加 `--external-ei-package`，使用已安装的 CLI 和随包 EI SDK 准备 Python 检查器运行环境并构建回显夹具。使用受信任的本地 CPython 3.12 和可用的 Linux Bubblewrap。移除编写源码，再按获批的离线计划安装精确归档。检查器必须接受随包设置、拒绝符合 schema 的草稿，并接受精确的已保存图选择。已安装的归属方必须返回类型化结果、拒绝无效和过期请求，并在软件包 worker 退出后确认 Stop。随 Run 证据保存夹具归档、清单、回执、Check 结果和探测结果。

已安装 SDK 的资格验证在隐藏检出目录、仅开放环回接口且 Cargo 主目录为空的环境中执行 `installed_offline_sdk.py`，并传入工具链实际的 Cargo 程序。保留已安装 SDK 身份、规范描述符、各语言检查和经批准的归档安装证据。夹具构建默认 Rust 脚手架，检查完整的官方数据类型索引，并在 Rust、Python 和 C++ 中验证规范记录和对象映射。

使用[候选工作流][doc:release]在托管的 x86_64 和 aarch64 运行器上收集安装包证据。选择候选引用并输入完整 SHA。资格验证隐藏源码检出目录，并且只开放环回网络。证据记录已安装的提交与架构、网络接口和 Python 版本。

**为固定工作负载评分。** 使用 `python scripts/task_cost_report.py TRIALS.json --workload WORKLOAD.json`，将已评分试验与运行前固定的工作负载核对。两个输入文件及其来源证据均保留在本地。记录候选归档 SHA-256，并将独立评分器实现及测量证据与报告一同保存。

`isos.task-workload@v1` 文件声明 `scope`（`simulation` 或 `physical`）、`scorer`（`id` 和 `version`）、`product_version`、`manager_sha256` 和 `cases`。每个案例通过 `id`、`profile`、`scene`、精确 `graph_revision`、归属方回执中的 `package_inventory`、预定的 `trial_ids` 和 `minimum_successes` 固定唯一的设备配置与场景组合。软件包清单固定名称、版本、回执 SHA-256，以及适用时的 UUID。每种环境范围使用独立工作负载。

`isos.task-trials@v1` 文件以 `workload_sha256` 记录精确工作负载文件的 SHA-256，并包含统一 `currency`、声明的 `cost_categories` 和 `trials`。每次试验嵌入原始的 `running` 状态、`owner_run` 回执、`stop` 结果，以及 `id`、`score`、`interventions` 和 `cost`。独立评分包含固定的 `scorer`、匹配的 `run_id` 和实测 `outcome`，由工作负载的评估器根据观测证据给出。Stop 回执证明结算结果。报告单独保留评估结果，并将未确认 Stop 的试验计为不确定。

计划试验齐全时，报告按各案例门槛给出 `pass` 或 `fail`。缺少试验时返回 `incomplete`。自动化可使用 `--require-pass` 将未通过或未完成的门槛视为失败，并保留 JSON 报告。重复运行或不匹配的证据会被拒绝。价格缺失仍视为未知，此时不计算每次成功成本。集成测试可用带 `--observe-mock` 的已安装模拟生命周期夹具采集匹配的状态、归属方回执、Stop 和一条真实 EOS 模拟观测。静态样例验证证据采集，各实际任务须使用自身的独立评分流程。

对于任务基准测试，可用 `python scripts/task_cost_report.py <evidence.json>` 汇总固定试验集。JSON 输入包含统一的 `currency`、`cost_categories` 和 `trials`。每次试验记录唯一的 `id`、独立评分的 `outcome`（`success`、`failure` 或 `uncertain`）、`interventions` 次数，以及将类别映射到十进制字符串的 `cost`。测得的零值需显式填写。缺失值视为未知，此时不计算总体每次成功成本。失败和结果不确定的试验也计入总成本。将工作负载版本、输入证据和报告一同保存。报告读取操作者记录的证据。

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

**单请求任务通道验证：** `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_robot_tasks.py` 用确定性桩覆盖严格回答、关联追问、FIFO 准入、整份计划拒绝、已有 SDK Bridge／事件回执、新鲜证据、失败／未知命令及 Stop。`cd ui && npm test -- --run src/components/isos/RobotCommand.test.tsx` 检查网页目标／回答区分与重试身份。这些检查在桩／UI 边界通过，不授予完整 Apply、远程模型或实机资格。

构建本地 Web UI、IsOS 和 EOS 程序后，在仓库根目录运行首次部署回放。测试通过浏览器启动替身两次打开默认工作台，检查返回的页面，并验证 EI 和 EOS 均保持离线。另一个临时主目录用于验证模拟部署的修订拒绝、后台启动、重复启动与 Stop 回执。本分支已验证仅启动管理器、浏览器地址、手动启动所属服务及模拟部署。本地证据位于 `data/test/isos-server-launch/`。

```sh
ei/.venv/bin/python crates/isos/tests/first_deployment.py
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

修改生成器或使用绑定的 SDK 时，运行[软件包绑定检查][doc:sdk.package.generated-payload-bindings]。测试构建生成的 Rust 和 C++ 代码、加载 Python 绑定，并核对描述符身份、标量兼容性、嵌套校验行为和产物哈希。验证可空字段的缺失、显式 null 和具体值，覆盖嵌套字段与数组元素。比较已知和未知的字符串选项，并按原版锁文件格式验证旧的生成字符串绑定。确认不受支持的联合类型会被拒绝。

**图需求与 profile：** 使用隔离 `XDG_DATA_HOME`，从分别引用同一测试包不同版本的图创建两个 profile，逐个从图安装并检查其选中目录。验证同图版本冲突被拒绝、不兼容 IsOS 范围在下载前失败、手工汇总仅由 `pkg requirements` 显式刷新，且保存/迁移保留拓扑及已编写版本范围。检查 profile 选择、已应用快照和活动运行阻止卸载，再成功移除无引用版本。将精确命令、版本及完整输出保存到 `data/test/<run-id>/`；本地检查不代表软件包发布资格。

**确认卸载：** 在隔离存储中安装同名同版本的具名和 UUID 发行版。分别预览，确认批准无法跨槽位使用。确认前改变已验证回执或新增引用，检查发行版仍然保留。删除无引用发行版后，检查另一槽位及 UUID 授权记录仍然保留。

**软件包检查历史**在 CLI 和 Web 中使用相同的部署及安装槽位。先在管理器启动前执行离线检查，然后通过回环 API 执行通过和被拒绝的检查。比较 CLI 与 API 的历史记录，确认另一槽位使用独立记录。使用测试令牌及本地文件路径核对脱敏输出。

验证检查器失败时，在仅有环回接口的网络命名空间中运行检查器集成测试。覆盖无效或过大回复、异常退出及期限超时。对比 Check、历史记录与 Apply 的稳定诊断，确认失败后仍使用之前已应用的代次，且响应中没有子进程的标准错误输出。

验证 EI worker 发布时，使用已准备的 EI 和 Mock EOS 归属方，在仅有环回接口的命名空间中检查无未提交改动的脚手架。通过所选 EI 会话验证有效、无效及过期输入，并确认 Stop。更改已封存探测或重放文件，验证发布在预检前拒绝该变更。使用本地发布替身验证重新检查。

验证 EOS 软件发布时，使用 Mock 图及原生软件包已准入的软件调试输入。确认 EOS 归属方产生预期类型结果，拒绝无效与过期输入，并确认 Stop。以归档的精确探测文件和封存的归属方证据核对检查发布重放。

验证 Rust IsOS UI 发布时，在仅有环回接口的命名空间中运行 `cargo test --locked -p isos --test package_authoring_cli -- --ignored isos_worker_qualification`，并准备匹配的 EI 与 Mock EOS 归属方以及已缓存的 Rust 构建依赖。验证精确的工作台输入与读取、拒绝行为、确认 Stop 和进程清理。使用本地预检替身重新验证资格凭据。

验证 IsOS 端点发布时，使用相同的隔离归属方与工具链配置运行 `cargo test --locked -p isos --test package_authoring_cli -- --ignored isos_endpoint_qualification`。验证类型化服务结果、动作成功、确认取消、拒绝过期请求及确认 Stop。检查覆盖不足或未准入的端点会使资格检查失败，并验证修改端点凭据会在本地预检前阻止发布。

验证混合软件发布时，在仅有环回接口的命名空间中运行 `cargo test --locked -p isos --test package_mixed_qualification_cli -- --ignored --nocapture`，并准备匹配的 EI 与 EOS 归属方、EI Python 解释器和 C++17 工具链。三个归属方的夹具还需要已缓存的 Rust 构建依赖。分别验证共享图与独立图，确认每个已声明归属方的证据均为必需，并使用本地发布替身验证重新检查。

验证混合硬件与软件发布时，在仅有环回接口的 Linux 命名空间中使用双服务版离线原生夹具，并准备 EI 运行环境及 SDK 解释器。运行 `cargo test --locked -p isos --test package_index_cli -- --ignored mixed_native_services_and_python_worker_qualify_offline`。测试创建独立的 Mock 软件图，并将 EI worker 构建到同一个归档中。使用过滤条件 `shared_native_services_and_python_worker_qualify_offline` 在同一个图中验证两个归属方，并核对同一份 Run 回执、同时就绪及确认的 Stop。验证精确的服务预设设备、归属方结果、服务依赖、独立的图配置范围和确认 Stop。移除一种图角色或修改记录的组合证据，确认其在 GitHub 预检之前阻止发布资格检查。使用同一个原生夹具和带有 libcrypto 的 C++17 工具链运行 `cargo test --locked -p isos --test package_index_cli -- --ignored routed_native_camera_pool_qualifies_offline`。验证原生回调收到的两帧精确相机图像、过期和停止后的请求拒绝，以及检查发布拒绝修改后的路由证据。

验证 EOS Mock 机械臂状态路由时，准备 EOS 和 EI 归属方及 C++17 工具链。在仅有环回接口的 Linux 命名空间中运行 `cargo test --locked -p isos --test package_cpp_authoring_cli -- --ignored routed_mock_arm_status_pool_qualifies_offline`。确认原生回调收到来自产品自带 Mock 机械臂的两条精确观测，原始发布及池游标均递增，过期和停止后的请求均被拒绝，并已确认 Stop。夹具使用内置 Mock 图，并检查错误的生产节点、`latest` 绑定和被修改的重放证据均会被拒绝。

验证由服务支持的关节状态路由时，使用相同的双服务仿真器夹具，运行 `cargo test --locked -p isos --test package_index_cli -- --ignored routed_native_joint_pool_qualifies_offline`。将回调收到的类型化关节观测与归属方保留的样本对照，包括内嵌时钟和来源时间。核对 Check 与检查发布的独立 Run 身份及其已确认的 Stop 凭据。让生产者继续使用精确选中的服务预设，并验证替换来源或使用不推进游标的选择会被拒绝。

若要在提升发布草稿之前验证下载的归档，请在启用 `lo` 的仅环回网络命名空间中使用相应的路由夹具及产品归属方。辅助程序使用 Python 3、OpenSSL 和 `ip`。为测试管理器启用原生 TLS 根证书，以便发布命令使用临时夹具 CA。本地 TLS 端点处理精确目录查询、发布预检和提交。验证预检发送精确清单，并在刷新过期的合成凭据后重试一次。GitHub 夹具复用具备精确资产的草稿，拒绝用例只修改最后下载的归档。有效发行必须记录独立的下载重放 Run 和确认的 Stop，之后才能提升夹具草稿。随后 CLI 提交同一清单并报告开发者提交已获目录批准。

```sh
# 将 FIXTURE_RELEASE_PATH 设为离线夹具清单中精确软件包版本的目录查询路径。
# 路径格式：/api/packages/v2/packages/<id>/releases/<version>
bash crates/isos/tests/support/with_checked_release_catalog.sh \
  data/test/downloaded-release \
  "$FIXTURE_RELEASE_PATH" \
  cargo test --offline --locked -p isos --features reqwest/rustls-tls-native-roots \
  --test package_index_cli -- --ignored downloaded_routed_native_camera_pool_release_replays_offline
```

运行由服务支持的关节状态夹具时，使用相同的目录查询路径，将测试过滤条件改为 `downloaded_routed_native_joint_pool_release_replays_offline`。

运行 Mock 机械臂状态夹具时，查询路径使用 `/api/packages/v2/packages/test/counter/releases/0.2.1`，保留同一 TLS 功能，并使用 `--test package_cpp_authoring_cli -- --ignored downloaded_routed_mock_arm_status_pool_release_replays_offline`。确认预检被拒绝或接口不可用时，命令在执行任何 GitHub 写入前停止。

临时 CA 仅用于发布子进程。生产构建使用标准信任配置。在同一网络命名空间运行 `cargo test --locked -p isos --bin isos app::auth::tests`，确认凭据请求在收到 HTTP 307 或 308 响应后停止。

若要使用真实 Package Center 验证离线客户端，请在仅环回网络命名空间运行 `python3 crates/isos/tests/support/catalog_publication_interop.py prepare FIXTURE ISOS_BINARY`。在 Island-port 提交验收测试中将生成的 `bundle/release.json` 用作 `ISLAND_PORT_TEST_PUBLICATION_MANIFEST`，并将 `ISLAND_PORT_TEST_PUBLICATION_EXPORT` 设为临时目录。然后用同一脚本执行 `consume FIXTURE ISOS_BINARY --port-export EXPORT`，验证签名发现、对篡改归档的拒绝，以及精确的 UUID 安装。

验证运行服务依赖时，使用隔离的归属方投影及包含两个私有套接字服务的已验证软件包。确认提供方健康后才启动依赖方，并按逆序 Stop。覆盖依赖方失败以及提供方缺失或位于另一归属方的情况。验证失败保留原先生成选择并清理已启动的子进程。

验证检查复用时，比较同一已验证范围内重叠 CLI 和 HTTP 请求返回的检查器随机标识。配置被拒绝后重新发起检查，应获得新的标识。重新格式化已通过的 TOML，保存并再次 Apply，检查结果应相同。改变已声明输入文件的字节，应使先前检查变为未检查。

**源码软件包与依赖计划：** 运行 `cargo test -p isos domain::packages`、`cargo test -p isos --test package_profiles_cli` 和 `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_node_registry.py`，覆盖无 Git 的当前磁盘源码构建、依赖获取前批准、完整 profile 选择、归档大小边界、构建失败保留及不覆盖编辑的图导入。更广管理器检查使用新构建 EOS profile：先运行 `cargo build -p aether-runtime --bin aether-profile`，再运行 `ISOS_AETHER_BIN_DIR="$PWD/target/debug" cargo test -p isos`。这些检查不代表已发布版本或物理硬件资格。

软件包 profile CLI 测试覆盖原 ID 和不同 ID 下复制 UUID、显式移动检出目录、过期的移动确认，以及已登记检出在 Sync 时产出不同 UUID。管理器的软件包测试还会在发布候选后注入源码绑定写入失败，并验证旧回执和检出绑定得到保留。

**图软件包验证：** `cargo test -p isos --test graph_requirements_cli --test package_profiles_cli` 已通过，覆盖可移植需求、隔离选择、精确版本移除和旧主目录保护。全新 profile 还通过真实 EI 与 EOS mock 归属方的精确修订 Apply、自动 `run --no-ui` 及已确认部署 Stop；不兼容产品范围和过期 Apply 修订均被拒绝。这些检查证明 mock 运行时边界；完整命令与归属方回执保存在忽略的 `data/test/graph-package-profiles/` 下。

**演示迁移验收：** 构建当前归属方后，运行 `ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" cargo test --locked -p isos --bin isos -- --test-threads=1` 和 `ei/.venv/bin/python scripts/test_robot_graph.py`。这些检查将 CLI 与 API 草稿和标准演示节点映射比较，保留已有保存文件，并验证布局覆盖、相机路径与图组合。包准入使用隔离主目录和当前已验证 MuJoCo 候选，再按[首次使用流程][doc:isos.first-use.vision-model-robot-graph]验证并 Apply 初始化图的准确修订。该准入检查不启动模拟器或模型服务，也不代表物理执行合格。EOS profile 测试覆盖小数相机频率及声明数值边界。完整输出保存在忽略的 `data/test/<run-id>/` 下。

**演示磁盘加载验收：** 运行 `cargo test --locked -p isos domain::graph::starter::tests`、`cargo test --locked -p isos app::server::routes::graph_pool::tests` 及 `cd ui && npm test -- src/components/isos/NodeGraphManager.selected-catalog.test.tsx`。这些单元和客户端模拟检查已通过，覆盖磁盘图及设置、坐标与镜像重载，按准确修订保存至 `demo`，以及过期写入、文件缺失、Git 冲突标记的拒绝，且不会替换源文件。检查不启动硬件。完整日志保存在忽略的 `data/test/<run-id>/` 下。

**节点调试验收：** 使用 `cargo build --locked -p isos-foundation -p isos -p aether-runtime` 构建当前归属方可执行文件，再运行 `ei/.venv/bin/python crates/isos/tests/node_debug_cli.py`。该测试还会构建并链接 SDK 示例包，检查四种角色、请求去重、冲突拒绝和动作取消。此隔离的真实服务器/mock 运行时检查验证 EI 类型化发布与被动 echo、EOS 观测 echo、无效载荷/端口/允许列表拒绝、过期 run 和保存版本拒绝、Ctrl-C 分离及 Stop。归属方单元套件还覆盖 EOS 正常 worker 投递、worker 失败和被覆盖的 EI 样本。运行 `cargo test --locked -p aether-system --lib` 及 `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_node_debug.py`。本次交付的这些检查已通过，仅证明该 mock/运行时边界，不证明硬件或已发布软件包。将 ISOS_DEBUG_EVIDENCE 设置为被忽略的绝对目录，可保留集成环境及日志。

**服务器连接验收：** 同一真实服务器冒烟检查还覆盖包装图输入经过按钮 → EI → EOS mock 机械臂的完整链路、终态结果、重复事件去重、保留归属方身份的 manager 重启，以及每个控制 socket 存在未完成请求时的状态读取和 Stop。运行 `cargo test --locked -p isos-foundation`、`cargo test --locked -p aether-system --lib` 和 `cargo test --locked -p aether-server`，验证帧解析、有界连接积压、慢速对端、完整请求队列及关闭回归。构建当前归属方程序后，运行 `ISOS_AETHER_PROFILE_BIN="$PWD/target/debug/aether-profile" ei/.venv/bin/python -m pytest -q ei/tests/ei/test_cpu_bridge_owner.py ei/tests/ei/test_owner_transport.py ei/tests/ei/test_owner_bridge.py ei/tests/ei/test_owner_service.py ei/tests/ei/test_eos_link.py`。显式指定程序使缺少真实归属方可执行文件时失败而非跳过。这些检查覆盖内联/共享内存交换、并发通道复用、不重放的拒绝、Stop 取消及重新打开发现；不证明物理硬件延迟。完整日志保留在 `data/test/<run-id>/`。

**演示启动恢复验收：** 运行下列模拟/边界测试，覆盖缺包时保留图和精确修订、按需启动所属服务、EOS 源码槽及篡改库拒绝，以及 UI 自动恢复且不重放生命周期操作。开发构建必须显式选择当前调试所属程序。隔离 HTTP 冒烟验证了缺包时服务可用，以及恢复已验证包后无需重启即可恢复目录。现场源码演示已通过 Apply、RoboCasa/EOS/EI 就绪、被动观测与实时摄像头读取，以及确认 Stop；这不验证实际硬件或模型任务成功。完整命令和收据保留在忽略的 `data/test/demo-open-launch-20261127/`。

```sh
ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" \
  cargo test --locked -p isos --bin isos -- --test-threads=1
cargo test --locked -p aether-node-profile
(cd ui && npm test && npm run typecheck && npm run build:local && npm run build:tui)
```

**Proto 能力验证：** 在忽略的输出目录中构建并检查[类型化姿态示例][doc:examples.eos-capability]。以下模拟／契约检查覆盖类型生成、不可变身份、Apply 绑定拒绝、Context／Bridge 完成证据以及既有 owner／Dispatcher 通道，不构成实机驱动资格证明。

```sh
ei/.venv/bin/python -m pytest -q -c ei/pyproject.toml \
  ei/tests/ei/test_proto_capabilities.py ei/tests/ei/test_robot_tasks.py \
  ei/tests/ei/test_robot_control.py ei/tests/ei/test_explicit_robot_chain.py
cargo test -p node-sdk -p aether-node-profile
cargo test -p aether-system --lib profile::owner
cargo test -p aether-runtime --test dispatcher_worker
cargo test -p aether-runtime --test proto_capability
cargo test -p isos protobuf_capabilities_require_the_selected_owner_feature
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
  - [API 阅读入口](api_cn.md)
  - [系统架构](architecture_cn.md)
  - [仓库变更记录](changelog_cn.md)
  - [共享契约与源码资源](contract_cn.md)
  - [代码与文档规范](conventions.v2.0.2_cn.md)
  - [IsOS 统一发布](release_cn.md)
  - [运行时实现规格](specs_cn.md)
  - [IsOS 首次使用](start_cn.md)
  - [测试与基准结果](testing_cn.md)
- 下级目录：
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <contract_cn.md>
[doc:contributing:en]: <../docs/contributing.md>
[doc:conventions]: <conventions.v2.0.2_cn.md>
[doc:conventions.change-and-release-workflow]: <conventions.v2.0.2_cn.md#doc-conventions-change-and-release-workflow>
[doc:conventions.documentation-structure-and-writing]: <conventions.v2.0.2_cn.md#doc-conventions-documentation-structure-and-writing>
[doc:crates.isos.tests.fixtures.control-grants]: <../crates/isos/tests/fixtures/control_grants/README_cn.md>
[doc:crates.isos.tests.fixtures.dependent-stop]: <../crates/isos/tests/fixtures/dependent_stop/README_cn.md>
[doc:crates.isos.tests.fixtures.ei-stage-reader]: <../crates/isos/tests/fixtures/ei_stage_reader/README_cn.md>
[doc:crates.isos.tests.fixtures.generated-config-preflight]: <../crates/isos/tests/fixtures/generated_config_preflight/README_cn.md>
[doc:crates.isos.tests.fixtures.r04-skill-events]: <../crates/isos/tests/fixtures/r04_skill_events/README_cn.md>
[doc:crates.isos.tests.fixtures.skill-selection]: <../crates/isos/tests/fixtures/skill_selection/README_cn.md>
[doc:docs]: <README_cn.md>
[doc:ei.first-use]: <start/cli/ei_cn.md>
[doc:ei.tests.benchmarks]: <../ei/tests/benchmarks/README_cn.md>
[doc:examples.eos-capability]: <../examples/eos-capability/README_cn.md>
[doc:isos.first-use]: <start_cn.md>
[doc:isos.first-use.vision-model-robot-graph]: <start/cli/mujoco_cn.md#doc-isos-first-use-vision-model-robot-graph>
[doc:project]: <../README_cn.md>
[doc:release]: <release_cn.md>
[doc:sdk.foundation]: <api/node/foundation_cn.md>
[doc:sdk.node]: <api/node_cn.md>
[doc:sdk.node.unified-datatype-registration]: <api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package]: <api/package_cn.md>
[doc:sdk.package.generated-payload-bindings]: <api/package/bindings_cn.md#doc-sdk-package-generated-payload-bindings>
[doc:sdk.package.scaffolds]: <api/package/scaffolds_cn.md>
[doc:testing]: <testing_cn.md>
[doc:tests.fixtures.edge-contract]: <../tests/fixtures/edge_contract/README_cn.md>
[doc:tests.fixtures.ei-model-inference]: <../tests/fixtures/ei_model_inference/README_cn.md>
[doc:tests.fixtures.q01-vision-provenance]: <../tests/fixtures/q01_vision_provenance/README_cn.md>
[doc:tests.fixtures.r02-grpc-gateway]: <../tests/fixtures/r02_grpc_gateway/README_cn.md>
[doc:tests.fixtures.r03-admission-revision]: <../tests/fixtures/r03_admission_revision/README_cn.md>
[doc:ui.tests.fixtures.browser-results]: <../ui/tests/fixtures/browser_results/README_cn.md>
[doc:versions.current-version-identities]: <changelog_cn.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
