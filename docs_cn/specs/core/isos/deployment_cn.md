<a id="isos-运行时设计"></a>

# 图准入与部署生命周期

[English][doc:design.isos.runtime:en] | [图部署与进程监督][doc:design.isos] > 图准入与部署生命周期

IsOS 管理器检查保存的图修订并通过 Apply 准入后，图即可部署。Apply 发布选定的归属方输入；Run 在启动选定进程前复查这些输入，Stop 协调进程关闭。

<a id="doc-design-isos-init"></a><a id="isos-构建与部署准备"></a>

## 准备部署

Build 生成可复用的产物与目录。Apply 发布部署选中的精确输入，Run 在激活前复查这些输入。

### Build 与目录准备

源码构建生成可执行文件与构建产物。IsOS 与 EOS 的构建脚本从可信声明生成 Rust 模块连接及编译后的内置节点清单。EI 当前在选中的 Python 宿主初始化时，从可信节点包编译其内置目录。外部软件包在自身构建流程中导出声明，管理器安装并验证后才将其纳入所选目录。参见[IsOS 发现][doc:design.isos.sdk]、[EOS 发现][doc:design.eos.sdk]与[EI 发现][doc:design.ei.runtime.sdk]。

<a id="doc-design-isos-runtime-config-layout"></a>

### 配置文件布局

三个核心共用节点配置模式。每份配置描述保存图中的一个节点实例，包括类型、设置和输入连接。[节点契约][doc:sdk.node.saved-instances]定义具体字段。IsOS 管理保存图及向归属方发布的配置代次。产品文件、已安装的软件包与可编辑的部署输入各有独立的根目录。

| 文件 | 源码检出 | 预构建用户安装 |
| --- | --- | --- |
| 共享节点模式与规范数据类型定义 | 仓库根目录下的 `contract/node/` 与 `contract/foundation/schemas/node/` | `<release>/share/isos/contract/`，保持相同的相对路径 |
| 随产品交付的服务设置与入门图 | `config/*.toml` 和纳入版本管理的 `data/graph-pool/` 入门图 | 设置位于 `<release>/share/isos/config/`，入门图内嵌于管理器 |
| 构建产物 | Rust 归属方可执行文件及编译后的注册清单位于默认的 `target/`，EI 与 UI 产物各在自己的构建目录 | `<release>/libexec/`，以及 `<release>/share/isos/` 下的归属方资源 |
| 保存图与 Workbench 布局 | `data/graph-pool/` | `${XDG_DATA_HOME:-~/.local/share}/island/graph-pool/` |
| 部署绑定 | `<config-root>/deployments/` | `<config-root>/deployments/` |
| 已验证的外部软件包 | `<data-root>/state/packages/` | `<data-root>/state/packages/` |
| 保存的软件包配置 | `<data-root>/state/package-config/<deployment>/` | `<data-root>/state/package-config/<deployment>/` |
| 生成的归属方配置 | `<data-root>/state/generated/<deployment>/` | `<data-root>/state/generated/<deployment>/` |

安装方式下，`<release>` 默认为 `~/.local/isos/current` 选中的发行版。源码检出的 `<data-root>` 为 `data/isos/`，用户安装的 `<data-root>` 为 `${XDG_DATA_HOME:-~/.local/share}/island/isos`。二者默认使用 `<data-root>/config/`。工作区图池统一保存纳入版本管理的入门图与开发图。具名 profile 各自保存图、软件包配置与生成状态，并可共享已验证的软件包存储。覆盖方式与系统安装路径见[启动与数据目录][doc:start.cli.configuration]和[具名 profile][doc:packages.profiles]。

#### 管理器默认配置

管理器的 API 和随附 Workbench 共用回环端口 17000。省略 `server.ui_port` 即可共用同一监听地址。默认部署名为 `default`。Stop 超时和 EOS 宽限期的单位均为毫秒。超时允许 5000–120000 毫秒，EOS 宽限期允许 1000 毫秒至超时减去 3000 毫秒。

```toml
[server]
http_port = 17000

[deployment]
name = "default"
stop_timeout_ms = 30000
eos_stop_grace_ms = 20000
```

**源码构建路径。** 在源码检出中，`[paths]` 的相对路径以 `crates/isos-server/` 为基准。使用自定义 Cargo 目标目录时，省略 `aether_bin_dir`，由 IsOS 在管理器旁查找归属方二进制文件。安装版启动器提供随附二进制文件和资源的路径。仅在显式用 `isos serve --ui-live` 开发时设置 `ui_repo`。

```toml
[paths]
aether_bin_dir = "../../target/debug"
ei_bin_dir = "../../ei/bin"
ei_defaults_dir = "../../config"
ei_factory_defaults_dir = "../../config"
ui_dist = "../../ui/dist/local"
```

**安装与启动。** 安装器和产品更新命令使用以下 `[install]` 默认值。省略 `[launch].mode` 时，源码启动器在源码构建就绪后选择 `dev`，否则选择 `product`。

```toml
[install]
prefix = "~/.local/isos"
release_repository = "Island-Team/isos-aether"
channel = "stable"
```

**可选本地输入。** `[package_host_inputs]` 默认为空。它将大写环境变量标识符映射到绝对主机路径，供声明这些输入的已验证软件包使用。省略 `[contracts].root` 时，共享契约缓存位于 `<data-root>/cache/contracts`；显式设置时须使用绝对路径。`[logging]` 见[日志设计][doc:design.isos.logger]；文件选择和覆盖优先级见[配置指南][doc:start.cli.configuration]。

**Apply 产物。** IsOS 发布新代次的文件，再在 `selection.json` 中为该图修订记录所选代次。这些私有文件由管理器管理。启用 EI 与具名 EOS 实例的部署包含以下主要路径。

```text
<data-root>/state/generated/<deployment>/
├── selection.json
└── v2/<revision>/<generation>/
    ├── manifest.json
    ├── core-setup/launch-inputs.json
    ├── ei/ei.toml
    └── eos-<instance>/graph.json
```

**外部软件包。** 管理器将已验证的 `release.json`、`receipt.json` 和载荷文件写入 `<store>/<namespace>/<name>/<version>/` 或 `<store>/.identity-v1/<uuid>/<version>/`。图中的精确选择决定使用哪个槽位。槽位缺失或验证失败会阻止图准入。软件包节点、数据类型声明及可复用的 `node_sets` 通过[发行贡献契约][doc:sdk.package.contributions]进入目录。已验证的软件包也可以提供可导入的图模板。IsOS 将导入后的图保存到普通图库，并通过[软件包配置接口][doc:sdk.package.configuration]写入操作员设置。兼容的源码构建与预构建发行版可使用同一份软件包归档。已安装的用户软件包存储位于版本化的产品目录之外，切换当前发行版会保留已安装的软件包与保存配置。

### Check 与 Apply

图库是可编辑图的唯一存储。部署绑定选择一个命名条目。Apply 在图锁下检查精确保存字节修订、验证包和注册类型、验证双方归属方路由、生成归属方配置，最后更改绑定。修改保存字节会使生成状态等待 Apply。绑定缺失或格式错误会失败，不会替换为其他图。EI 与 EOS 只读应用图。

**图检查准备。** 每次 Check、Apply 或 Run 请求仅解析并验证一次所选软件包的完整依赖闭包。目录、所属进程验证和渲染在请求内复用这些已验证存储；EOS 投影的目录包含其所选闭包。仍检查配置档选择以及与运行中或已应用部署的冲突，包括单独解析这些部署的软件包闭包。准备过程保留所属进程能力检查和渲染阶段的拒绝。请求完成后丢弃验证结果，因此后续请求会重新检查软件包字节的变化。

### 当前设置服务

管理器使用各自的私有 EI 和 EOS 设置接口获取精确选中读取器的目录与能力，并请求归属方验证。

<a id="doc-design-isos-runtime-package-node-setup"></a>

### 共享类型与软件包节点设置

IsOS 根据完整的 `node_type` 和精确的 `package` 锁定解析软件包贡献的实例。已验证的发行版在 `node_contributions.node_types` 中声明该类型。每个端口选定一个精确的 `data_type`。`implementation` 选定原生库及其 ABI，或工作进程接口及其生命周期适配器。管理器依据这些标识从声明中生成目录与归属方输入。参阅[软件包贡献][doc:sdk.package.contributions]和[节点声明][doc:sdk.node.declaration]。

**载荷注册。** `crates/island-node-sdk/` 中的 Rust SDK 与 `ei/lib/node/` 中的 Python SDK 实现同一数据类型注册契约。在设置阶段，选定目录使用由 `contract/` 随产品交付的规范描述符，以及图所选已验证软件包依赖闭包中的描述符，解析每个端口。一个 ID 对应唯一的模式、编解码方式与字节上限。软件包引用规范 ID，并在自己的命名空间内为新类型声明带版本的 ID。给已有 ID 注册不同的描述符会失败。开发者可使用已安装的规范绑定，或为受支持的软件包 JSON 结构生成 Rust、Python 和 C++ 绑定。运行时使用新选定的软件包类型时，可直接按其描述符校验数据。参阅[数据类型注册][doc:sdk.node.unified-datatype-registration]和[载荷绑定][doc:sdk.package.bindings]。

**从 Protobuf 派生的类型。** 软件包构建时，`ei.lib.node.proto` 将编译后的描述符集合写入 `contracts.pb`，并将受支持的消息及约束投影到 `data_types.json`，供 `node_contributions.data_types` 使用。设置阶段按精确的数据类型 ID 动态查找生成的描述符。Rust 和 Python 使用 `json_v1` 编解码方式，并按该描述符的模式校验有字节上限的 JSON 载荷。此投影所用的 Protobuf 编译与消息反射在构建阶段完成。参阅[软件包 Protobuf 数据类型][doc:sdk.node.protobuf]。

**归属方启动。** 管理器验证所选软件包，并请求归属方校验实现支持与路由。Apply 将已验证的输入记录在配置代次中。Run 复核这些输入，再由各归属核心启动已准入的实现。

| 执行归属方 | 软件包节点托管 |
| --- | --- |
| EI | 通过 Python `ctypes` 加载 Linux 上的 `isos_node_v1` 插件，或启动受监督的 `ei.owner.stage.v1` 工作进程，通过其私有 Unix 套接字通信。 |
| EOS | 软件节点使用 `isos_node_v1`，服务绑定的硬件适配器使用 `isos_node_v2`，由资源池提供数据的媒体节点使用 `isos_node_v3`。执行器命令经 Dispatcher 准入后才到达适配器。 |

对于原生节点，归属方宿主验证声明的包内相对库路径及摘要，解析导出的 C 符号，并检查 ABI 版本、函数表大小和必需回调。插件在归属方进程中运行。宿主创建实例，为本次运行保留不透明句柄及回调，并传递有界字节区间。投递前，宿主检查就绪状态和已准入路由。Stop 要求插件停止活动后，宿主才销毁句柄。服务绑定的执行器适配器还必须返回与本次运行绑定的 Stop 证明。参阅[原生 C ABI][doc:sdk.native]、[EI 工作进程契约][doc:sdk.ei.worker.package-contributed-ei-nodes]和 [EOS 软件包节点契约][doc:interfaces.server.eos.eos-package-node-contributions]。

**查看所选实现。** [目录 API][doc:interfaces.server.isos.catalog-http-api]列出注册类型、可用性及其软件包锁定。对保存的实例运行 `isos node info <instance-path> --json`，可查看选定的 `definition`、其中的 `implementation`、端口类型和传输契约，以及解析得到的 `data_types`。例如，`isos_node_v1` 标识原生入口表，`joint_state@v0.2` 标识端口传递的载荷。[节点检查参考][doc:sdk.node.inspection]说明如何将这些声明与正在运行的归属方核对。

### 部署交接目标

统一设置入口和单一编译运行计划仍属于目标。目标布局将可复用的内置节点配置放在仓库的 `contract/node/profiles/<core>/<layer>/<group>/<profile>.json`。每份配置选择精确的内置节点类型，并提供可复用的保存节点设置。归属方 SDK 声明定义设置的缺省值与约束。主机路径与秘密值属于本地部署输入。产品构建按声明和共享模式校验这些配置，并随发行版交付到 `share/isos/contract/node/profiles/`。

构建还将从 IsOS、EI 与 EOS 的 SDK 声明导出共享内置清单。源码构建在默认构建目录下生成 `target/isos/contract/node/builtins.json`。预构建发行版将其放到 `share/isos/contract/node/builtins.json`，并纳入发行版的完整性清单。它记录节点类型、精确的数据类型引用、可复用的配置和受支持的能力，并绑定到提供归属方实现的产品构建。源码构建与预构建安装以同一种清单格式供 IsOS 读取。

IsOS 将这份清单与图所选的已验证软件包依赖闭包合并，通过工作台和 API 展示选定目录。操作员可以用模板创建保存实例，再在图库中编辑设置和连接。Check 验证保存修订与所选能力。Apply 发布只读代次，清单将保存图、构建身份、软件包回执与归属方输入绑定在一起。Run 时，IsOS 复查该代次，并将各核心的配置投影与已验证软件包引用交付给相应核心。EI 与 EOS 在设置阶段读取和校验输入，然后启动已准入的节点。各归属方监督自己的直属工作进程。EOS 负责 Dispatcher 准入。

## 准入与状态归属

**EOS 布局。** IsOS 当前每个部署最多准入一个 EOS 实例。包含多个 EOS 实例的部署返回 `multi_eos_not_implemented`。

**计划。** EOS 实例之间的布局与连线归部署拓扑管理，位于各归属方节点图之上。每个 EOS 归属方继续负责自身节点和端口的准入。

应用层解析本地请求，领域层决定图和软件包准入，运行时层串行化变更并拥有活动进程。传输处理器只映射一次有类型错误。共享接口值是交换记录，不是另一份权威状态。

manager 的独立套接字读取线程限制未完成连接，并将完整请求排队交给串行分派。前一个领域操作执行时仍继续接收；排队等待不消耗接收截止时间。关闭时会在返回前释放读取线程与排队连接。[manager 传输契约][doc:interfaces.server.isos.manager-ipc-v1] 定义容量与截止时间数值。

Run 重新检查保存图、可用归属方身份、源码安装包、生成输入和所选归属方能力。在写入运行回执或启动软件包服务前再次检查归属方。监管器创建运行身份并绑定应用修订。复查可发现 Apply 后的变化，但会产生文件系统及目录检查开销；Run 使用已验证的安装包文件，不重新构建源码包。IsOS 尚未将全部准入决定编译为[部署交接目标](#部署交接目标)中的单一可移植计划。

<a id="doc-design-isos-runtime-deployment-id"></a>

管理器新签发的部署标识通过现有 `run_id` 字段传递，格式为 `rYYYYMMDDTHHMMSSmmmZ-id1_<32 位小写十六进制字符>`。UTC 时间戳记录分配时间，便于调试。随机后缀区分同一毫秒内或时钟调整后的多次分配。所有者准入仍检查活动运行及其绑定的图修订。

**核心会话。** IsOS 在 Run 前为自身及每个选定归属方分配一个采用共享格式的 `id1_…` 标识。持久化的 `core_sessions` 映射以配置的归属方实例为键，例如 `isos`、`ei` 或 `eos-primary`。管理器重新接入时沿用该映射。新运行分配新会话。会话标识一次运行时激活，机器人和已保存节点的标识仍各有独立作用域。

**升级。** 切换到要求数据交换核对核心会话的构建之前，先 Stop 当前部署。仅支持生命周期会话的旧归属方无法确认数据隔离。仍可使用已记录的会话完成生命周期 Stop。使用配套的 IsOS、EI、EOS 和契约资源重新启动后，即可使用归属方数据路由。

**预检。** Run 仅执行一次完整图准备，再校验已保存修订与渲染快照。EOS 与 EI 设置并行执行，渲染采用相同划分。图准入前按稳定所属进程顺序合并结果。已验证的 V2 生成记录已检查当前启动路径与文件摘要，因此 Run 不再通过单独的启动输入检查重复选择该生成记录；旧快照保留独立验证。所选 EOS 实例的包配置及本机外部依赖都进入 Apply 指纹；缺少依赖时 Apply 拒绝，变更后须重新 Apply。所属进程启动、持久运行回执及 Stop 顺序仍受生命周期边界的串行约束。 渲染比较在每次请求内只采集一次软件包、默认值和 EI 启动链清单并复用，同时保留已保存二进制摘要和快照文件检查。 写入启动回执前，Run 在持有软件包存储锁时重新检查所绑定的图库路径及确切的保存修订。

**初始设置恢复。** 管理器串行处理所属服务启动请求，复用已就绪的服务。启动失败时，操作员可根据报错修复后重试。发生故障的服务保持停止，直到再次请求启动服务或部署。

## 控制与观测数据流

当前按钮链为 UI 激活 → EI 输入和认知 → EOS 入口和技能 → EOS Dispatcher → 模拟机械臂。接受的事件具有持久身份与最终结果；重复事件不会重复运动。IsOS 验证图路由，但不替代 EOS 执行器决策。

模拟观测器向 EOS 本地状态池写入。IsOS 读取所选新鲜快照用于展示，无需 EI 返回链。视觉流沿相机 → EOS 传输 → IsOS 监控器流动。观测路由使用运行／修订围栏与有界传递，执行器本地安全观测不依赖缓慢 UI。端口模式、速率和设置归[节点契约][doc:nodes.isos]所有。

<a id="doc-system-overview-time-trace"></a>

### 部署与数据追踪

下表描述目标中的标识关系。当前运行使用的引用见本节末段。

| 引用 | 作用域与含义 |
| --- | --- |
| 部署 | 管理器签发的带时间戳标识对应一次部署尝试。部署记录绑定图格式版本、精确图摘要和软件包锁定版本。 |
| 节点 | 图内已注册的节点类型和持久化实例索引。删除节点时保留其他实例的索引。运行中的节点由部署和节点引用共同确定。 |
| 端口 | 节点、方向、精确数据类型和稳定槽位。保留声明名称供操作者查询。 |
| 边 | 输出端口和输入端口引用组成的有序对。已部署的图定义传输与交付策略。 |
| 发布 | 部署、输出端口、生产者纪元和序号。边标识发往特定输入的交付。扇出时保留发布引用。 |

发布记录包含源时间和时钟域。生产者纪元用于区分序号重置。仅在时钟身份和纪元允许时比较源时间。本地单调时钟用于调度、延迟和截止时间，UTC 用于操作者查询。在启用追踪的处理边界，记录生成输出时实际使用的输入发布。周期输出可以没有输入引用，融合输出可以引用多个不同时间的输入。

在目标架构中，平台分配部署和节点两类标识。端口、边和发布使用作用域引用。节点内部记录保留在节点内，发布记录需要呈现关联时可携带相应引用。迁移期间现有图路径、所有者围栏、请求和命令契约继续有效。Dispatcher 继续负责持久化准入、重试和 Stop 决策。

当前落地范围包括带时间戳的管理器部署标识、已验证边引用中的节点路径和声明端口名，以及 EOS 池读取中的保留发布来源。持久化图索引、跨所有者发布引用及变换输出的来源关系仍属于目标工作。

## 启动、就绪与重连

管理器启动后开放本地监听器，并启动空闲的 EI 设置服务。如果绑定图选择了一个 EOS 实例，则同时启动该实例的空闲设置服务。管理器记录启动失败并继续处理请求。Run 启动部署工作进程，并可请求部署所选的设置服务。缺少 UI 包时 API 与 manager 仍可用。快速归属方健康及身份检查与昂贵的目录、图就绪评估分离。监听器可用不等于部署就绪。

同一图及 IsOS 路径的相同所选目录读取共享一个尚未完成的验证，避免分别占用目录执行名额。完成后移除共享读取，不缓存成功结果或故障。后续读取重新检查软件包及所属进程状态，命令准入独立验证。取消某个 HTTP 消费者不会取消仍服务其他消费者的工作。运行时日志接口定义阶段耗时记录，以分别诊断 Run 准备、服务启动与所属进程启动。

CLI 复用通过私有 manager 比较服务身份与 API 来源；开发模式还比较运行程序路径和摘要。仍活动的孤立套接字阻止启动替代 manager。启动超时仅说明未观察到就绪，不证明子进程死亡。

EI 与 EOS 所有者服务可在 IsOS 退出后继续运行。manager 持久保存回执，探测存活归属方，并仅在运行身份匹配时重新附着。身份冲突或归属方遗忘运行会使部署降级并阻止准入。部署状态并发检查归属方及所选子进程，再按稳定顺序展示。缓存程序身份避免状态读取反复计算整个程序摘要。

**时钟归属。** [基础契约][doc:sdk.foundation] 定义共享时间与仿真时钟对齐的库机制。运行时截止时间、watchdog 和 Stop 使用主机单调时间；暂停仿真不能暂停它们。观测来源时间戳保留原有时钟域及身份。对齐估计不会修改主机时钟、使图路由合格或创建新的运行时时钟源。

## 停止与故障限制

Stop 关闭准入、请求归属方停止、记录证明并回收 IsOS 直接子进程。未知归属方证明或仍存活的已记录子进程继续保持未知，并阻止新 Run。Restart 保持先 Stop 的顺序。命令结果、HTTP 断开或启动超时不能代替停止证据。manager 不会向已复用 PID 的无关进程发送信号。对应的已尝试启动 EOS 归属方未确认 Stop 时，保留软件包服务及其回执；已有多实例运行的局部 Stop 只回收已确认归属方的服务。后续 Stop 使用同一运行围栏重试未确认归属方。准备期间已启动但尚未交付归属方的服务，仍可在启动回滚中回收。旧版部署对单一 `eos` 归属方遵循同一规则。

活动归属方路由须有明确受支持实现；端口类型匹配不能自行建立通用传输。当前进程边界是 Linux 私有 Unix 套接字。跨平台启动、等效停止语义、通用外部节点桥接和单一编译运行计划仍是目标。

## 直接子进程监督

独立服务位于图外，仅在显式 manager 操作后启动，manager 关闭时停止。软件包服务则跟随所选部署生命周期。

### 已选包服务

`0.2.1` 发布模式可以为 EOS 硬件节点声明包运行服务。Apply 只读取已选的 `adapter.package` 与 `adapter.settings.service_instance` 组合，校验部署本地包配置，并将其精确摘要写入不可变生成清单。Run 与 Restart 在启动前比较该摘要。IsOS 按包 ID、版本和服务实例合并节点，在独立会话中将每个已验证入口作为直接子进程启动，并在报告就绪前记录带运行栅栏的收据。EOS 获得按节点路径索引的私有套接字交接信息。旧 `0.2.0` 进程节点继续使用原有生命周期。

Apply 验证每个 EOS 实例所选服务的依赖计划。Run 在启动前使用已验证发行版和保存图重新解析计划。对于每条声明的依赖，IsOS 先启动提供方并等待绑定代次的健康状态，再于启动依赖方及返回归属方交接数据前复查提供方。启动回滚及 Stop 按启动顺序的逆序执行。每个服务的代次绑定就绪期限为 60 秒。Stop 在探测之间取消就绪等待并回滚候选服务。依赖声明控制排序与就绪，各服务沿用独立的私有套接字交接。

选中的软件包声明检查器时，如果检查器、解析后的配置值、已验证的软件包回执、所选服务及外部输入均一致，Apply 可以复用通过的选择检查回执。否则，Apply 会将已保存的配置和排序后的服务选择发送给检查器。若配置被拒绝或检查失败，则无法发布新代次。Run 和 Restart 重新验证已记录的输入，包括原始保存 TOML 的摘要。草稿检查有独立范围及结果。

在图 `0.2.1` 中，每个 EOS 实例有独立的服务收据、套接字及子进程命名空间。服务配置仍从部署的精确软件包版本读取，与 Apply 校验并计算指纹的命名空间一致；实例命名空间不选择另一份配置模板。

Stop 先请求所有者关闭，再终止包服务。缺少所有者证明或包子进程意外退出仍为未知结果。服务收据包含 PID 启动时间和运行身份，因此重启后的管理器不会向重用的 PID 发送信号，也不会执行过期 Stop。此路径目前支持 Linux Unix 套接字；其他平台的加载器留待后续实现。

新 Run 启动前，IsOS 仅在通过 PID 和启动时间确认旧运行记录的所有子进程均已退出时，才读取剩余输出并清除旧服务收据。仍存活的子进程会保留收据并阻止新 Run。启动失败时只清理属于该候选运行的收据。

**演示生命周期验证（2026-12-13）。** 运行 `cargo build --bin isos --bin aether-profile --bin aether-runtime`，然后在隔离 profile 中运行 `isos serve --no-ui`。通过回环 API 保存布局，确认图修订保持不变，再对同一修订执行 Check、Apply 和 Run。软件演示确认了 EI Stop。使用精确的 MuJoCo 软件包及配置好的仿真服务后，`demo-mujoco` 在同一次 Run 中交付两个序号递增的 1280×720 图像帧，并确认了 EI 和 EOS 的 Stop。另一次试验在服务启动期间执行 Stop，候选进程在准入 Run 前完成回滚。演示图将 RoboCasa 底盘的 `twist` 输入绑定到 Dispatcher 的 `mobile_base` 部件，并开放同一硬件服务供调试调用。

已选服务的 stdout 和 stderr 写入权限为 `0600` 的私有文件，再以有界、已清除控制字符的 IsOS `package_service_output` 事件导入，事件带收据中的运行 ID、精确包版本、实例、输出流和代次。Status 与 Stop 读取新增字节；管理器重启后可从收据偏移量继续读取，不会断开子进程的输出描述符。Apply 代次还对声明的外部文件依赖（包括本地原生库）保存指纹，因此文件字节变化会在服务启动前阻止 Run。

包服务 Unix 套接字使用 `/tmp/isos-package-<uid>/` 下的短 Linux 运行路径。IsOS 创建并检查权限为 `0700` 的所属用户私有目录，将部署运行目录、运行 ID 和精确服务版本哈希为套接字文件名，并只在运行收据及 EOS 交接信息中记录所得路径。Stop 删除套接字和 `.stop` 伴随套接字。因此即使 `ISOS_HOME` 或验证路径很长，Unix 套接字地址也不会超过内核限制。长路径专项测试覆盖地址长度和私有目录权限。

<a id="受管理组件节点"></a>

**受管理组件节点。** 注册进程类型把 IsOS 管理的组件放在 `isos/process/component` 下。类型声明决定允许的能力、设置、端口及生命周期；实例提供稳定身份、依赖、精确软件包锁定和声明设置值。IsOS 仅解析经过验证的入口，并只监护自己的直接子进程。其他核心的软件包贡献进程交给该所有者。不接受任意图命令或按包 ID 特制的启动器。

就绪由所有者验证。就绪失败或停止不确定不能变成成功运行。

**节点调试。** CLI 通过 IsOS HTTP 服务器执行按图选择的 list/info 和带 run 围栏的 echo/pub。IsOS 检查图/类型、解析 EOS 实例，并在归属方投递后复查身份。归属方运行时拥有被动最新输出读取和类型化软件输入准入；已应用实例携带显式调试输入允许列表。观察不会触发采集、改变图路由或跨越 Stop 存活。参见公共调试契约及[操作命令][doc:isos.first-use.debug-graph-nodes]。

Owner 健康探测并发执行，结果保持稳定的 owner 顺序，每次探测均有超时限制；不可用实例共享一个超时窗口，不相互串行阻塞。EOS setup 身份检查使用图中每个选定实例的 socket，而非旧的单 owner socket。

<!-- doc-links:start -->
[doc:design.ei.runtime.sdk]: <../ei/node-host_cn.md>
[doc:design.eos.sdk]: <../eos/node-host_cn.md>
[doc:design.isos]: <../isos_cn.md>
[doc:design.isos.logger]: <logs_cn.md>
[doc:design.isos.runtime:en]: <../../../../docs/specs/core/isos/deployment.md>
[doc:design.isos.sdk]: <node-host_cn.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.isos.catalog-http-api]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-catalog-http-api>
[doc:interfaces.server.isos.manager-ipc-v1]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-manager-ipc-v1>
[doc:isos.first-use.debug-graph-nodes]: <../../../start/debug_cn.md#doc-isos-first-use-debug-graph-nodes>
[doc:nodes.isos]: <../../../architecture_cn.md#doc-specs-nodes-isos>
[doc:packages.profiles]: <../../../start/packages_cn.md#doc-packages-profiles>
[doc:sdk.ei.worker.package-contributed-ei-nodes]: <../ei/worker_cn.md#doc-sdk-ei-worker-package-contributed-ei-nodes>
[doc:sdk.foundation]: <../../../api/node/foundation_cn.md>
[doc:sdk.native]: <../../../api/node/native_cn.md>
[doc:sdk.node.declaration]: <../../../api/node/declaration_cn.md>
[doc:sdk.node.inspection]: <../../../api/node/registry-and-inspection_cn.md#doc-sdk-node-inspection>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf_cn.md>
[doc:sdk.node.saved-instances]: <../../../api/node/saved-instances_cn.md>
[doc:sdk.node.unified-datatype-registration]: <../../../api/type/descriptors_cn.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.bindings]: <../../../api/package/bindings_cn.md>
[doc:sdk.package.configuration]: <../../../api/package/configuration_cn.md>
[doc:sdk.package.contributions]: <../../../api/package/contributions_cn.md>
[doc:start.cli.configuration]: <../../../start/configuration_cn.md>
<!-- doc-links:end -->
