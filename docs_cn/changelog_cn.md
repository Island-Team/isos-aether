# 仓库变更记录

<a id="version-identities"></a><a id="doc-versions-current-version-identities"></a>

## 当前版本身份

| 身份 | 当前源码值 | 权威与含义 |
| --- | --- | --- |
| 统一产品/源码 | `0.2.3` | 产品发布时 Rust 工作区、EI／foundation Python 分发和 UI 源码版本一同更新。 |
| 保存图目标 | `0.2.1` | 扁平节点、机器人/EOS 实例绑定和图需求；旧保存格式需显式转换。 |
| 归属方本地 profile | 当前读取器 `0.2.1` | IsOS 将选中归属方/实例投影为其接受的运行时表示。 |
| 节点类型后缀 | `@v0.2` | 完整注册类型身份；后缀相同不证明支持执行。 |
| IsOS HTTP schema | `0.1.0` | 本地客户端信封；不同于 schema-1 归属方套接字信封及 schema-3 配置操作。 |
| 软件包身份/模式 | 带 UUID 的依赖使用 `isos.package@v1`、`0.2.4` | 支持的旧精确引用 `0.2.3`/`0.2.2`/`0.2.1`/`0.2.0`/`0.1.0` 清单仍可读取。 |
| 外部包版本 | 精确 `{id,version}` 加摘要 | 独立不可变版本；安装不改变图引用。 |
| 原生插件 ABI | 显式 `isos_node_v1` 或 `isos_node_v2` | 回调兼容性；v2 不能通用替代 v1 软件输入。 |
| 共享基础 ABI | `1` | [原生 Rust/Python 基础][doc:sdk.foundation]；独立于节点插件 ABI、产品版本及图格式。 |
| 载荷与服务协议 | 各自精确注册 ID/版本 | 独立拥有模式/语义与线兼容性。 |
| 图修订/源码提交 | 保存字节 SHA-256/Git 提交 | 并发与运行隔离/源码来源；两者都不是语义版本。 |

构建内置 [`contract/version-support.toml`](../contract/version-support.toml)记录选中身份并与构建校验。运行时读取器及已验证包需求还检查精确类型/能力。[贡献指南][doc:contributing.version-and-contract-changes]定义何时变更版本；[SDK][doc:sdk.compatibility]定义作者需求和迁移用法；[服务端][doc:interfaces.servers.versions-and-compatibility]定义集成检查。版本历史不授权软件包或运行路线。

## 2026-12-09

IsOS API 和随附工作台默认共用环回端口 `17000`。独立 EI 监听 `17001`，其 Live 配置使用 `17002` 上的外部 EOS gRPC 端点。仍支持已有的显式端口覆盖。参见[默认端口][doc:isos.cli.default-ports]。

默认图 `demo` 无需 EOS 实例或仿真器即可运行。`demo-mujoco` 是硬件演示，使用经验证的仿真软件包。已有部署保留原图选择。源码安装无需 `.env` 即可运行；可选变量与所选 TOML 文件覆盖随附默认值。见[首次使用][doc:isos.first-use]。

## 2026-12-08

机器人任务模式跨观测—行动轮次保留同一用户目标：每轮模型决策一个命令，匹配回执及新快照进入下一轮，支持有界等待、追问和模型结束，组合目标不再要求用户分开发送。默认不验证物理效果及整体目标成功，保留显式效果验证。参数校验、Dispatcher 准入、未知结果围栏、不重放及终态 Stop 保留。见[机器人上下文][doc:nodes.ei.cognition.context.eicognitioncontextrobotv02]。

共享 EOS action、body 和 world payload Schema 改由 Proto 类型字段与结构化约束生成，删除 40 份内嵌手写 JSON Schema 字符串，规范化 Schema 身份与校验规则保持不变。生成的 payload JSON 及清单已从 Git 移除，在 Build 阶段显式生成，安装包仍携带这些资源；缺失或被修改的生成资源会阻止源码打包，也会阻止 `--no-build` 安装。生成产物字节及聚合契约摘要发生变化，因此 EI 与 EOS 需使用匹配构建。见[共享契约验证][doc:contracts.unified-contract-validation]。

[Proto payload 生命周期][doc:sdk.node.protobuf]区分 Build、配置与 Check、Apply、Run 和 Runtime。Schema 在 Build 时生成，初始化加载固定描述符，每次调用提交并校验 JSON 数据。[EOS 首次使用][doc:eos.first-use]说明如何更新所选软件包与部署。

## 2026-12-07

私有源码登记将软件包的已验证 UUID 与检出目录绑定。显式移动会先比对旧路径再更新绑定，Sync 会拒绝已登记检出产出的不同谱系。见[软件包操作][doc:packages]。

IsOS 可生成 Rust、Python 和 C++ 软件包模板，并为支持嵌套记录和同类型数组的封闭 JSON 记录生成 Rust、Python 和 C++ 类型绑定。CLI 与 Web 支持通过绑定来源的批准安装精确的签名 Center 发行版。保存图可绑定已验证的软件包闭包，并从选定的 Center 恢复软件包。产品模式模拟部署测试覆盖检查、Apply、运行和确认 Stop。见[软件包操作][doc:packages]、[软件包 SDK][doc:sdk.package]及[图需求][doc:sdk.node.requirements]。

## 2026-12-06

IsOS 在 Web 编辑器中校验软件包配置，并支持从 Web 和 CLI 显式检查。图 Apply 校验选中的配置，运行时验证已准入的输入。软件包 CLI 可生成 Rust 工作进程模板、构建归档和注册私有源码目录。工作台首页支持通过官方中心查找发行版，CLI 可查看已配置来源的已验证索引快照。见[软件包操作][doc:packages]和[软件包契约][doc:sdk.package]。

## 2026-12-04

IsOS 在 Graph 页头显示 EI 和 EOS 的配置服务及运行时启动状态。程序身份与部署就绪检查独立加载；保存配置变化或操作员手动重新载入时刷新就绪检查。工作台合并浏览器和核心日志，按机器人记住浮动面板布局，并为按严重程度着色的消息保留固定一行。见 [Web 工作台][doc:design.isos.ui.webui]及[日志设计][doc:design.isos.logger]。

内置和外部节点均可通过归属方 SDK 记录带节点归属的诊断信息。归属方报告生命周期与健康状态，并在交付和 Stop 限制内恢复符合条件的工作。EI 命令桥根据测量状态将有界模型目标转换为类型化 EOS 命令，EOS 保留最终准入权。见[节点编写][doc:sdk.node]与[命令桥][doc:nodes.ei.bridge.command]。

## 2026-12-03

IsOS 每个部署只允许一个 EOS 实例，多 EOS 布局和布线预留在部署拓扑中。EOS 软件包端口可以引用已验证依赖包中的精确数据类型。工作台为机械臂节点建议 `arm-0`、`arm-1` 等 ID。见 [IsOS 运行时][doc:design.isos.runtime]、[数据类型注册][doc:sdk.node.unified-datatype-registration]和[图编辑器][doc:design.isos.ui.webui]。

SDK 节点概览现链接到声明、数据类型、注册表和保存实例的独立参考。首次部署使用 MuJoCo 图 `demo-mujoco`，`demo-temp` 则是纯软件编辑草稿。见[节点概览][doc:sdk.node]和[首次使用指南][doc:isos.first-deployment]。

**卡片输入：** 节点卡片显示一小批由节点类型自身声明推导出的设置：带 `selector` 的进入主配置槽位，白名单内的 `string`/`endpoint` 设置进入环境配置槽位，各自最多三个，按声明顺序。卡片与检查器编辑同一份图草稿，任一入口的修改都会立即反映到另一处。不改契约、不改 Rust、不改 Python。验证：UI 类型检查、新增的卡片字段测试、既有卡片测试与本地打包。

## 2026-12-01

直接运行 `isos` 会启动管理器并打开 Web 工作台。管理器自动启动 EI 和 EOS 设置服务。使用 `isos status` 查看部署状态，脚本使用 `isos status --json`。具名图命令检查并应用已保存的修订，`isos deployment start` 启动已应用的图并返回终端。[首次部署][doc:isos.first-deployment]

## 2026-11-30

**应用设置：** Web 客户端把主题、强调色、界面语言、默认打开页面与上次页面收进一条 `isosui:preferences:v1` 记录，由「设置」页统一管理；首次启动打开节点图（2D），之后按已保存的选择恢复。该页同时把 TUI 入口提示为开发中，`isos tui` 仍可使用。旧的 `island-theme`、`island-accent` 键在首次读取时迁移。验证：UI 类型检查、新增的偏好与设置页测试，以及 `ui/` 的本地、托管与 TUI 构建。

## 2026-11-27

**共享基础：** `isos-foundation` 拥有通用时间、诊断、有界 I/O 和 CPU 传输原语，并提供原生 Python 绑定。时钟对齐库保留域／纪元身份，与仿真运行时接线分开。`isos-infra` 保留给 ML 基础设施；EOS 目录移动属于单独重构。源码版本保持 `0.2.3`，见[基础接口][doc:sdk.foundation]。

## 2026-11-26

**文档规范 2.0.2：** JSON 示例中的每个数组均使用单行。参见[写作规范][doc:conventions.documentation-structure-and-writing]。

**文档规范 2.0.1：** 明确正文、图示、可复制示例、语义短注、列表、小表格及故障提示的适用方式，并应用到双语阅读指南。参见[写作规范][doc:conventions.documentation-structure-and-writing]。

**源码开发与软件包图：** 图可从显式注册的本地目录选择 `source`，包括未提交文件。软件包清单 `0.2.3` 增加完整图贡献及精确依赖；安装先解析闭包，再展示下载量与磁盘估计并请求批准。参见[软件包操作][doc:packages.profiles]。

**已发布图基线：** 公开产品标签 `v0.2.1` 的 `config/version-support.toml` 记录保存图 `0.2.0`。本次将此保存契约递增到 `0.2.1`；当前源码/产品仍为 `0.2.3`。下文较早的 `0.3.0`/`0.3.1` 条目描述开发历史，并非已发布图基线。归属方本地 profile `0.2.1` 是另一种嵌套表示；版本文字相同不代表与保存的扁平图格式相同。

**图需求与启动 profile：** 保存图 `0.2.1` 记录 IsOS 兼容范围及自动生成的精确软件包汇总。隔离启动 profile 在共享并排存储上为每个软件包 ID 选择一个版本。[软件包 CLI][doc:packages.profiles]提供从图安装与受引用保护的精确版本卸载；[SDK 需求][doc:sdk.node.requirements]定义保存字段和迁移。源码/产品 `0.2.3`、归属方本地投影及线协议版本保持独立。

## 2026-11-24

**图布局文件：** Web 编辑器将节点坐标及端口镜像保存到各图旁的 web-ui-&lt;name&gt;.json，支持跨浏览器恢复，并独立于可执行图修订拒绝过期布局写入。随附演示包含完整布局。参见[布局 API][doc:interfaces.server.isos.get-apiisosv1graph-poolnamelayout]。

**移除旧适配器头文件：** 移除早期 EOS 适配器加载器遗留且已无调用方的根目录 include/aether/adapter_v1.h。当前原生插件接口仍由 [contract/node][doc:sdk.native] 定义。

## 2026-11-23

<a id="2026-11-23暂时移除-ci"></a>

**暂时移除 CI：** 暂时移除 push/PR 自动格式及契约 CI。请在本地运行文档中的检查；手动触发的发布工作流继续保留。参见[开发检查][doc:contributing.verify-the-changed-boundary]。

<a id="2026-11-23dispatcher-图命令路径"></a>

**Dispatcher 图命令路径：** 机器人演示现将 EOS 入口的 `command` 连接到 Dispatcher 的 `request`；入口仅转发跨核心命令封装。Dispatcher 准入所选硬件命令，并由自身 `receipt` 将实际结果返回 EI。编辑器同时保留静态端口与硬件派生部件端口，修改绑定时保留请求边。已有仅 API 或类型化部件图保持请求输入可选。参见[节点契约][doc:nodes.eos.dispatcher]及[验证][doc:contributing.verify-the-changed-boundary]。本次变更不发布仿真软件包。

<a id="2026-11-23显式推理与池写入图"></a>

**显式推理与池写入图：** 唯一机器人演示图现在显示上下文 → llama 专用推理 → EI 命令翻译 → 类型化 EI/EOS 入口 → SDK Dispatcher 准入。文本端口共享 `text_message@v0.1`，图像保留独立端口。七个现有写入器显式展示硬件到池的发布关系，保留生产者精确类型与时钟。默认图具有 25 个节点；更换机器人硬件不要求新增推理或翻译节点。SDK 增加归属方授权的延迟 Dispatcher 能力，回执记录实际准入结果。参见[当前图][doc:isos.first-deployment]及[验证][doc:contributing.verify-the-changed-boundary]。本次源码变更不发布模拟器候选。

<a id="2026-11-23唯一机器人演示图迁移"></a>

**唯一机器人演示图迁移：** 保存的 `demo`、全新 `isos init` / `isos config init`、缺文件草稿及 UI 演示载入器现在使用同一份 15 节点 MuJoCo 机器人控制图。旧 mock／上下文图移至 `examples/mock-control.nodes.json`，可在全新主目录用 `isos config init --template mock` 显式选择。已有作者文件保持不变，直至显式替换并 Apply。原独立 `examples/mujoco-robot.nodes.json` 合并到唯一演示图。Apply 需要已配置的精确 MuJoCo 候选，不自动回退到 mock。参见[首次使用][doc:isos.first-deployment]及[验证][doc:contributing.verify-the-changed-boundary]。

<a id="2026-11-23可配置完整分辨率机器人相机链"></a>

**可配置完整分辨率机器人相机链：** MuJoCo 相机节点默认采用可调整的 1280×720；机器人图保留全部智能体视觉池，选择一个供模型推理，仅将独立自由相机暴露给 Vision。EI 通过现有有栅栏二进制媒体通道读取有界 JPEG，并使用独立可配置的直接推理预算。通用节点检查器公开资源／池／硬件上限、默认值／覆盖值来源、契约边界及完整可编辑配置。参见[组合设计][doc:design.isos.robot]及[验证][doc:contributing.verify-the-changed-boundary]。相机移动控制仍为目标，0.2.8 候选尚未发布。

## 2026-11-22

<a id="2026-11-22紧凑机器人模型控制图"></a>

**紧凑机器人模型控制图：** 源码增加异构合并 EOS 状态快照和图像导出、通用有界 EI 观测/推理/控制会话，以及带运行栅栏和显式开始/停止的操作者文本。直接与思考模式复用现有推理设置，命令回执进入动态上下文后缀。视觉页具有无边框固定画布、单视图填满、拖动/缩放、填满窗口及全屏。MuJoCo 0.2.8 候选迁移到当前节点/包接口，发现受支持的 RoboCasa 全身部件。Stop 在对应 EOS owner 证明停止前保留包服务。见[设计][doc:design.isos.robot]、[视觉目标][doc:design.isos.ui.webui]和[验证][doc:contributing.verify-the-changed-boundary]。旁观相机控制及调试 CLI 为文档目标。本次是源码变更和本地合格候选，不是包发布。

<a id="2026-11-22--isos-节点-sdk未发布"></a>

**IsOS 节点 SDK（未发布）：** IsOS 与 EOS 现在共享不绑定所有者的 Rust 声明、验证及本地宿主基础。类型化 IsOS Button、Vision 叶节点保留公开目录及已验证路线。IsOS 门面新增有界外部工作进程，提供运行围栏、设置、经过验证的输入／读取和可重试 Stop。15 节点 SDK 演示在现有 14 节点模拟演示中增加独立软件包节点；默认演示仍无需软件包。见[编写指南][doc:sdk.isos]及[验证][doc:contributing.verify-the-changed-boundary]。本源码变更不发布软件包，也不增加通用图传输。

<a id="2026-11-22--当前源码对齐未发布"></a>

**当前源码对齐（未发布）：** 开发脚本适配当前 owner 路径与自定义 Cargo 目标目录；已移除的 sandbox／safety 默认配置链接不再阻断安装。仓库默认演示使用内置 mock 控制及 EI 认知／Mission 节点，相机软件包示例独立保留。IsOS 向 EOS 投影时保留规范 EI 转发器来源，并区分领域版本设置与软件包固定版本。服务端路由引用及双语 SDK 阅读路径已对齐；被取代的纯直接调用片段已合并。可读运行日志以 INFO 及以上为主，JSONL 保留为调试配套；持久化 UI 诊断共享所选根数据目录。参见[验证][doc:contributing.verify-the-changed-boundary]及[日志契约][doc:interfaces.server.isos.local-core-log-contract]。

<a id="2026-11-22ei-图发布基础设施"></a>

**EI 图发布基础设施：** 可执行 EI SDK 定义现在通过 `publication_router_v1` 接纳兼容的本地事件连接，无需逐节点类型对注册路由。输出向每个消费者广播隔离后的相同值，每个输入将多个发布者合并至一个有界 FIFO。用户可通过执行设置配置队列条数／字节数、发布截止时间、任务数与 Stop 超时。图绑定输入即使经过旧输入 API 也保持 FIFO，代际围栏会中断阻塞接纳。现有载荷身份与图格式不变。共享接纳夹具供后续 Rust EOS 实现复用契约；当前 EOS 与外部 worker 保留已有路由。参见[发布连接多重性][doc:sdk.node.publication-multiplicity]与[执行设置][doc:sdk.ei.authoring.graph-connections-and-execution-settings]。这是源码变更，不是包发布。

<a id="2026-11-22eos-节点-sdk-与源码归属"></a>

**EOS 节点 SDK 与源码归属：** EOS 源码现遵循 `eos/node/<layer>/<group>/<node>.rs`，通用编写框架位于 `eos/lib/node/`，所有者/profile/broker 服务位于 `eos/core/`。单文件 Rust SDK 从设置/载荷派生 schema、端口和工厂，支持受信任编译发现、原生软件导出及兼容同步软件路由生成。现有节点、数据类型、图、ABI 和可执行文件身份保持稳定；池存储、授权、历史/媒体限制及 Stop 记账保留原所有者。参见[编写][doc:sdk.eos]、[运行时][doc:design.eos.sdk]和[验证][doc:contributing.verify-the-changed-boundary]。通用软件宿主拒绝不支持的池依赖和启动发布；仅直接调用处理器保留门控。本次为源码变更，不是包发布。

<a id="2026-11-22ei-单文件节点-sdk"></a>

**EI 单文件节点 SDK：** 随包声明及节点专属行为现遵循 `ei/node/<layer>/<group>/<node>.py`，使用节点前缀辅助文件及组内／层内复用文件。上下文适配器、推理状态及语义转换与节点同置；可复用客户端、构建器、调度及所有者服务保留在 Core。SDK 示例以完整 Markdown 代码块保存在 `ei/examples/{README.md,README_cn.md}`。此次源码迁移保留类型 ID、线格式 schema 及协议。

## 2026-11-21

<a id="2026-11-21mission-层与统一演示图"></a>

**Mission 层与统一演示图：** EI 现区分模型/上下文 Cognition、任务/规划/记忆 Mission，以及观测/交换 Bridge。公开任务队列、规划器和直接记忆 ID 迁至 `ei.mission.*`；激活转发迁至 `ei.bridge.output.forwarder@v0.2`。旧 ID 不保留别名，须同步迁移路径、所选类型及输入引用。上下文/推理/翻译链与已实现的空闲任务队列现位于 `config/graph-pool/demo.nodes.json`；独立 EI 上下文示例已移除。自动任务执行及 EOS/MuJoCo 提案交付仍未实现。源码 `0.2.3` 与图 `0.3.1` 不变。参见[节点迁移](changelog_cn.md#ei-node-migration)。

<a id="2026-11-21ei-部件上下文与语义提案"></a>

**EI 部件上下文与语义提案：** 源码变更，非已发布版本。移除公共感知准入、意图上下文、机械臂状态与旧上下文构建器图节点。新增可复用部件上下文、显式上下文编译器及语义动作转换器，使用统一内置节点生命周期与根目录 `@v0.1` 文本/状态/章节/动作契约。起始激活图直接连接 input 与 forwarder。本地单/多来源路由检查精确载荷、载体和协议，并拒绝循环。即使静止证明未确认，Stop 也关闭显式节点输入与激活准入。

<a id="2026-11-21共享-cpu-所有者传输"></a>

**共享 CPU 所有者传输：** 将内置载荷 schema、EI operator 模型校验、UI 客户端类型与 CPU 传输定义统一到根目录 `contract/`，增加固定 manifest 校验、共用 fixtures 与冲突拒绝。CPU bridge 会话元数据升级为版本 2，必须匹配全局契约摘要；AIB1 帧头保持版本 1。EI 与 EOS 需要配套重建。GPU/CUDA 仍属于后续工作。

<a id="2026-11-21ei-cognition-与-bridge-归属"></a>

**EI Cognition 与 Bridge 归属：** EI 现在有 Cognition 与 Bridge 两个领域层，System 提供运行时支撑。现有观测、规划器、任务、上下文、记忆、召回及协调算法在新归属下保留。EOS 客户端迁入 `ei/core/bridge/eos`，操作员处理器与线模型迁入 `ei/core/bridge/operator`，感知迁入 `ei/core/bridge/observations`。已注册内置节点与保存图引用一致迁移，旧 IO／Evidence／Governance 身份明确拒绝，不提供别名。源码 `0.2.3`、图 `0.3.1` 与 EOS 契约不变。

<a id="2026-11-21二进制图像池执行"></a>

**二进制图像池执行：** 新增可选 `isos_node_v3`，用于 EOS 相机／软件图像插件，将原始字节与有界元数据分开。原生消费者使用独立有界回调通道、latest／newer 池资源和私有副本；已释放副本在既有额度内复用。v1／v2 与 JSON 快照保持兼容，转换成本在边界承担。Apply 拒绝未支持的二进制历史、直接处理边和运动权限。来源代次围栏拒绝失败／重启后的结果；Stop 丢弃迟到输出，在活动回调返回前保持其代码加载。

<a id="2026-11-21通用池写入器"></a>

**通用池写入器：** 新增 `eos.pool.ingest.writer@v0.2`：一个图来源决定精确数据契约，不设置固定硬件。status 资源接受已注册 observation/state 类型，兼容机械臂读取器保留精确契约。EOS 在 Rust 宿主执行接入；图卡片创建有界目标池声明并保留已有保留策略。来源接收年龄、来源失联失效及 Stop 栅栏沿写入器链传播。

<a id="2026-11-21ei-认知与执行清理"></a>

**EI 认知与执行清理：** EI 移除安全门、物理看门狗、紧急锁存／重置、速率策略、安全哨兵与安全 CLI。规划器、协调器和操作员调用共用执行接口，保留任务范围、能力可见性与持久操作记账；Link 保留线协议验证与 EOS 结果核对。后端健康及 Mission 进度监控继续存在。EOS 源码、接口与安全行为不变。

<a id="2026-11-21独立硬件部件节点"></a>

**独立硬件部件节点：** 新增 `eos.dispatcher.parts.part@v0.2`，每个节点绑定一个硬件，仍由现有 Rust Dispatcher 准入模块支撑。新起始图使用独立 Arm part，现有多部件节点继续受支持。节点卡片提供绑定、输入模式和各关节方向控制，与检查面板编辑同一已保存草稿。绑定编辑保留未改变连线的优先级与频率设置，继续执行所有权、EOS 范围、命令类型及局部 Stop 校验。

## 2026-11-20

<a id="2026-11-20版本化节点配置扩展"></a>

**版本化节点配置扩展：** 注册类型现在可声明有界、版本化的节点扩展，首批支持文本／多行编辑元数据和 Unicode 字符串长度约束。IsOS、EI、EOS 与 Web 编辑器共享接受／拒绝样例；默认值与实例覆盖均验证，未知必需扩展拒绝，未知可选呈现元数据保留。扩展包必须使用清单 schema `0.2.2`，使旧管理器在忽略扩展字段之前拒绝，并显式要求 `node-extensions-v1` 所有者能力；现有精确 pin 与无扩展声明保留原有行为。图格式 `0.3.1`、源码 `0.2.3` 和原生 ABI 均不变。接口见[节点扩展][doc:sdk.node.versioned-node-extensions]。

<a id="2026-11-20文档系统整合"></a>

**文档系统整合：** 整合系统架构、软件包操作和三份首次使用指南。SDK 主入口介绍完整包编写流程并链接精确包、节点、ABI 和核心接口。服务端集成使用一份概览和三个模块。共享载荷移至 API 类型目录；节点目录只包含仓库提供的内置节点。详细运行机制保留在 core。中英文路径、源码链接、夹具与导航同步迁移。本次仅变更文档，不提升产品或线协议版本。

## 2026-11-19

<a id="2026-11-19图推理与有界资源池"></a>

**图推理与有界资源池：** 源码变更 `78601af05`、`9e6e1da0a` 引入图推理节点并统一 EOS 资源池与有界节点访问。注册、直接库支持和可执行路由仍然不同；池导出与推理保留声明的可用性和限制。已有包引用不隐式升级。见当前 [EOS 内置节点][doc:nodes.eos]和[资源 SDK][doc:sdk.eos.pools]。

<a id="2026-11-19模拟机械臂使用标准控制"></a>

**模拟机械臂使用标准控制：** 模拟机械臂通过统一部件 Dispatcher，在 `command` 端口接受共享 `joint_position_command@v0.2`。演示技能输出具名绝对目标。原模拟器增量载荷、delta 端口和专用增量 Dispatcher 注册已移除；已有调用方须迁移到标准契约。公开演示图与节点端口示例同步更新。模拟器瞬时设置位置，拒绝不支持的速度限值配置。

<a id="doc-versions-retired-dispatcher-docs"></a><a id="retired-dispatcher-docs"></a><a id="2026-11-19移除冗余-eos-机械臂返回节点"></a>

**移除冗余 EOS 机械臂返回节点：** 移除了旧 IsOS 机械臂监视图节点、机械臂 Dispatcher 监控、隔离命令绑定、模拟 `arm_output`、演示状态技能、机械臂状态出口及其闲置绑定描述符和运行时处理器。硬件与 Dispatcher 继续验证命令，观测源与状态池负责当前只读状态。删除了 `dispatcher/arm_cn.md`。混合示例改为读取状态池，不使用返回链。使用已移除类型的保存图须迁移；明确标记的 0.3.0 转换夹具保留为历史测试输入。

<a id="2026-11-19移除历史-dispatcher-节点文档"></a>

**移除历史 Dispatcher 节点文档：** 旧版 `isos.eos_dispatcher.primitive_base@v0.2`、`primitive_manipulator@v0.2` 和 `control@v0.2` 使用独立原语绑定及隐式共享准入。旧版 `eos.dispatcher.arm.delta@v0.2` 只承载模拟机械臂增量。这些历史文档已从当前节点目录移除，旧硬件 `isos.eos_*` 设计段落也已清理；Git 历史保留原始资料。

## 2026-11-18

<a id="2026-11-18机器人绑定保存图-031"></a>

**机器人绑定保存图 `0.3.1`：** 源码变更 `a2829f3f7` 将 starter 和图池迁移为多 EOS 保存格式。图声明 `robots`、`eos_instances`，EOS 节点路径增加实例段。显式转换改写引用和选定旧 Dispatcher 绑定，保留精确软件包引用。归属方本地 profile `0.2.1` 仍是独立身份。见[图迁移][doc:sdk.node.migrate-a-saved-profile-or-package-implementation]和 [IsOS 转换端点][doc:interfaces.server.isos.graph-api-v1]。

## 2026-11-11

<a id="2026-11-11源码版本-023-与自定义节点注册"></a>

**源码版本 `0.2.3` 与自定义节点注册：** 源码变更 `3ec3e9191` 将工作区设为 `0.2.3` 并增加自定义节点注册/归属方执行边界。扩展准入由已验证贡献、显式实现和归属方路线声明决定。后续变更扩展此源码系列，但不使所有描述符可执行，也不承诺跨源码版本稳定的通用 SDK。当前产品资格流程见发布指南。

## 早期发行

<a id="isosui-交付"></a>

**IsosUI 交付：** 已交付图编辑、类型化控制／结果查询、当前运行日志及共享 Web／TUI 客户端。当前交互与限制由[客户端指南][doc:design.isos.ui.webui]定义。

<a id="v021-仅源码-beta-候选"></a>

**v0.2.1 仅源码 beta 候选：** 2026-11-10 的候选说明计划发布源码版本 `0.2.1`、图格式 `0.2.0`、不含预编译安装程序的仅源码 beta。它要求在准确的公开快照上完成检查，并未声称检查已经通过。当时稳定的第三方节点 SDK 和跨平台支持不在候选范围内。当前支持的行为见[发布指南][doc:release]和[接口][doc:sdk]。

<a id="ei-node-migration"></a>

**EI 节点迁移：** `ei.cognition.perception.admission@v0.2`、`ei.cognition.intent.context@v0.2`、`ei.cognition.state.arm_status@v0.2` 与 `ei.cognition.context.builder@v0.2` 已移出公共目录。新上下文图使用 `ei.cognition.context.part@v0.2` 与 `ei.cognition.context.compiler@v0.2`；激活演示直接连接 input 与 forwarder。旧 ID 不提供别名；修改图后重新验证并 Apply。

原 `ei.cognition.missions.queue@v0.2`、`ei.cognition.decision.planner@v0.2` 及 `ei.cognition.memory.{recall,remember}@v0.2` 迁至 `ei.mission.queue.priority@v0.2`、`ei.mission.decision.planner@v0.2` 及 `ei.mission.memory.{recall,remember}@v0.2`。激活转发从 `ei.cognition.intent.forwarder@v0.2` 迁至 `ei.bridge.output.forwarder@v0.2`。迁移所选类型时同步修改节点路径和输入引用；旧 ID 被拒绝，不保留别名。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [文档地图][doc:docs]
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
  - [共享契约与源码资源](contract_cn.md)
  - [贡献指南](contributing_cn.md)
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
[doc:contracts.unified-contract-validation]: <contract_cn.md#doc-contracts-unified-contract-validation>
[doc:contributing.verify-the-changed-boundary]: <contributing_cn.md#doc-contributing-verify-the-changed-boundary>
[doc:contributing.version-and-contract-changes]: <contributing_cn.md#doc-contributing-version-and-contract-changes>
[doc:conventions.documentation-structure-and-writing]: <conventions.v2.0.2_cn.md#doc-conventions-documentation-structure-and-writing>
[doc:design.eos.sdk]: <specs/core/eos/node-host_cn.md>
[doc:design.isos.logger]: <specs/core/isos/logs_cn.md>
[doc:design.isos.robot]: <specs/core/isos/robot_cn.md>
[doc:design.isos.runtime]: <specs/core/isos/deployment_cn.md>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench_cn.md>
[doc:docs]: <README_cn.md>
[doc:eos.first-use]: <start/cli/eos_cn.md>
[doc:interfaces.server.isos.get-apiisosv1graph-poolnamelayout]: <api/server/isos_cn.md#doc-interfaces-server-isos-get-apiisosv1graph-poolnamelayout>
[doc:interfaces.server.isos.graph-api-v1]: <api/server/isos_cn.md#doc-interfaces-server-isos-graph-api-v1>
[doc:interfaces.server.isos.local-core-log-contract]: <api/server/isos_cn.md#doc-interfaces-server-isos-local-core-log-contract>
[doc:interfaces.servers.versions-and-compatibility]: <api/server_cn.md#doc-interfaces-servers-versions-and-compatibility>
[doc:isos.cli.default-ports]: <start/cli/configuration_cn.md#doc-isos-cli-default-ports>
[doc:isos.first-deployment]: <start_cn.md#doc-isos-first-deployment>
[doc:isos.first-use]: <start_cn.md>
[doc:nodes.ei.bridge.command]: <specs/node/ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context.eicognitioncontextrobotv02]: <specs/node/ei/cognition/context/robot_cn.md#doc-nodes-ei-cognition-context-eicognitioncontextrobotv02>
[doc:nodes.eos]: <specs/node/eos_cn.md>
[doc:nodes.eos.dispatcher]: <specs/node/eos/dispatcher_cn.md>
[doc:packages]: <start/cli/packages_cn.md>
[doc:packages.profiles]: <start/cli/packages_cn.md#doc-packages-profiles>
[doc:project]: <../README_cn.md>
[doc:release]: <release_cn.md>
[doc:sdk]: <api/node/authoring_cn.md>
[doc:sdk.compatibility]: <api/node/authoring_cn.md#doc-sdk-compatibility>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <specs/core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos]: <specs/core/eos/node-sdk_cn.md>
[doc:sdk.eos.pools]: <specs/core/eos/pool-sdk_cn.md>
[doc:sdk.foundation]: <api/node/foundation_cn.md>
[doc:sdk.isos]: <specs/core/isos/node-sdk_cn.md>
[doc:sdk.native]: <api/node/native_cn.md>
[doc:sdk.node]: <api/node_cn.md>
[doc:sdk.node.migrate-a-saved-profile-or-package-implementation]: <api/node/saved-instances_cn.md#doc-sdk-node-migrate-a-saved-profile-or-package-implementation>
[doc:sdk.node.protobuf]: <api/node/protobuf_cn.md>
[doc:sdk.node.publication-multiplicity]: <api/node/data-and-connections_cn.md#doc-sdk-node-publication-multiplicity>
[doc:sdk.node.requirements]: <api/node/saved-instances_cn.md#doc-sdk-node-requirements>
[doc:sdk.node.unified-datatype-registration]: <api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.node.versioned-node-extensions]: <api/node/declaration_cn.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package]: <api/package_cn.md>
<!-- doc-links:end -->
