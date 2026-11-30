# 节点编写、图配置与注册

[SDK 总览][doc:sdk] · [载荷类型][doc:types]

本契约说明节点从注册类型、已保存图实例、验证软件包注册，到路由准入和执行的全过程，供软件包作者与核心维护者使用。本仓库交付的具体节点另见[内置节点][doc:nodes]。

<a id="namespaces"></a>

## 名称与作用域

命名空间说明一个名称标识哪类对象，以及在哪个范围内唯一。下列分隔符属于各自契约；点分名称、斜线路径与简短标签不能互换。模板中的 `<...>` 是需要替换的占位符，不是字面文本。

| 名称／示例 | 作用域与含义 |
| --- | --- |
| 核心 `isos`、`ei`、`eos` | 执行归属方。软件包选择受支持的核心；发布者名称不会创建新核心。 |
| 类型 `ei.cognition.custom.filter@v0.2` | `<core>.<layer>.<group>.<type>@<version>`。`cognition` 是层，`custom` 是组，`filter` 是类型的局部名称。位置必须符合注册声明。后缀是类型契约版本，不是软件包发行版本。 |
| 实例 `ei/cognition/custom/filter_a` | `<core>/<layer>/<group>/<id>`，完整键在保存图内唯一。末段 `id` 为本实例选定，不必等于类型的局部名称。多个实例可以选择同一类型。 |
| EOS 实例路径 `eos/primary/hardware/mock/arm` | `primary` 是已声明的 `eos_instances` 键；`hardware/mock` 是层／组，`arm` 是节点局部实例 ID。EOS 实例通过 `robot_id` 关联机器人；机器人与 `primary` 均不加入注册类型 ID。 |
| 端口 `observation` | 在节点声明的端口方向内局部命名。图连接同时指定节点与端口；单独的端口名不能标识图端点。 |
| 软件包 `vendor/custom` 与版本 `1.0.0` | 发布者／软件包发行身份，通过精确 pin 选择。斜线不表示图节点，包名也不会自动加到节点类型或载荷 ID 前面。 |
| 载荷 `joint_state@v0.2` 或贡献类型 `vendor.sample@v0.2` | 所选注册表中的准确数据描述符 ID。内置类型保留已声明名称；贡献 ID 使用其要求的点分命名空间。节点类型的包 pin 不会使冲突的载荷 ID 可以安全注册。 |
| 端口契约 `{owner, id, version}` | 独立于载荷 ID 与载体的协议契约。须同时读取三个字段；协议归属方不是实例路径。 |

例如，以 `filter_a` 与 `filter_b` 结尾的两个图键可以从同一精确软件包发行选择 `ei.cognition.custom.filter@v0.2`。位于其他层、组或 EOS 实例的名称标识不同图位置。展示标签不参与查找。这些是逻辑图／注册表名称，不是文件路径或 Python/Rust 导入；随意缩短名称或更换分隔符会改变身份。

<a id="doc-sdk-node-namespaces"></a><a id="namespaces"></a>

名称与概念见[文档入口](#namespaces)。本页拥有节点语法、声明与验证规则。

<a id="profile"></a><a id="profile--保存图中的节点配置"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

## 保存图中的节点配置

[English][doc:sdk.node.node-profile-in-the-saved-graph:en] · [节点接口][doc:nodes] · [实例](#instance)

节点配置是保存的实例，不是第二份类型声明，也不是实时状态记录。当前图格式 `0.2.1` 将实例放在单个 `nodes` 映射中。IsOS 与 EI 键使用四段路径 `<core>/<layer>/<group>/<id>`；EOS 键使用五段路径 `eos/<instance>/<layer>/<group>/<id>`。注册类型固定 `<core>.<layer>.<group>.<type>@v0.2`；EOS 实例段不属于类型 ID。不同位置或 EOS 实例可以使用相同的局部 ID。例如：

```text
nodes["isos/ui/button/trigger"]
nodes["ei/bridge/input/trigger"]
nodes["ei/bridge/output/forwarder"]
nodes["eos/primary/interface/ingress/trigger"]
nodes["eos/primary/skill/demo/joint_position"]
nodes["eos/primary/dispatcher/parts/control"]
nodes["eos/primary/hardware/mock/arm"]
nodes["eos/primary/hardware/status/arm"]
```

每个配置选择类型，并可提供标签、描述、已声明设置，以及注册类型具有端口时的输入引用。起始图的输入连接具有类型化输入和输出。[机器人演示图](../../../config/graph-pool/demo.nodes.json)包含完整的可部署示例。

IsOS 保存并验证图，然后渲染归属方投影。EI 和 EOS 分别验证自己的投影并监督进程。归属方状态独立报告就绪和故障。模拟硬件适配器在内存中保存六个关节位置，不连接实体硬件。

<a id="instance"></a><a id="instance--保存的节点实例"></a><a id="doc-sdk-node-saved-node-instance"></a>

## 保存的节点实例

[English][doc:sdk.node.saved-node-instance:en] · [配置形态](#profile) · [类型](#type)

图格式 `0.2.1` 有一个顶层 `nodes` 对象，以及 `robots`、`eos_instances` 和[需求](#requirements)。IsOS 与 EI 键为四个非空路径段；EOS 键为五段，含已声明的 EOS 实例。所有段遵循注册标识符规则。映射键是唯一节点实例身份；提供 `id` 字段或顶层 `cores` 对象会被拒绝。`node_type` 选择在该准确位置注册的 `<core>.<layer>.<group>.<type>@v0.2`。JSON 与 TOML 均以完整路径作为一个键；TOML 写为 `[nodes."eos/primary/dispatcher/parts/control"]`。节点类型和软件包版本独立于图格式。已发布图 `0.2.0` 及开发格式 `0.3.0`/`0.3.1` 文件需显式迁移。

| 字段 | 含义 |
| --- | --- |
| `nodes` 映射键、`node_type` | 规范实例路径和注册的包装类型。 |
| `label`、`description` | 展示文本。`label` 须为非空白字符串；`description` 可省略或为空字符串。 |
| `settings` | 仅包含所选类型声明的设置。 |
| `inputs` | 指向已声明来源端口的引用。 |
| `package` | 软件包类型要求时使用的准确验证版本。 |

类型身份由完整的 `node_type` ID 与精确的 `package` `{id, version}` 锁定共同组成。两个已安装发行版可以声明相同的类型 ID 和位置；它们的设置与端口不会合并。没有匹配实例锁定的贡献类型会被拒绝。内建类型没有顶层软件包锁定。对于软件包硬件，`package` 选择已验证的类型，`adapter.package` 选择已验证的适配器和服务；EOS 核对两个锁定。模拟硬件和状态池读取节点类型为内建。

通信角色属于注册类型的可选 `interaction_roles`，不由每个保存实例重复声明。图配置不能覆盖这些角色。同时具有实时输入和输出的节点可以同时呈现为 subscriber 和 publisher；路由准入仍取决于其精确的类型化端口和归属方支持的连接。

当前起始图是[机器人演示图](../../../config/graph-pool/demo.nodes.json)，包含显式池写入、独立上下文、llama 推理、命令翻译和 EOS 入口节点。[mock 控制示例](../../../examples/mock-control.nodes.json)单独保留；其硬件状态读取器独立采样机械臂状态。保存图不包含实时进程状态、归属方套接字路径、凭据、事件值或硬件命令。IsOS 管理修订与 Apply；EI 和 EOS 接收各自核心投影。mock 示例声明六个机械臂关节、适配器和运动限制。维护验证器的贡献者可在 [`contract/node/`][doc:contract.node:en] 找到机器可读的实例定义。

下面是 EOS 硬件状态池读取节点实例。其映射键为 `eos/primary/hardware/status/arm`；`source_node` 和 `source_port` 指定准确的观测生产者。`max_age_ms` 限制读取时可接受的采样年龄，不是来源采样频率。

```json
{
  "node_type": "eos.hardware.status.pool@v0.2",
  "label": "Arm status pool",
  "description": "Read the latest validated arm observation",
  "settings": {
    "source_node": "eos/primary/hardware/mock/arm_observer",
    "source_port": "observation",
    "max_age_ms": 100
  }
}
```

<a id="requirements"></a><a id="doc-sdk-node-requirements"></a>

## 图需求

保存图 `0.2.1` 要求顶层 `requirements` 对象，声明支持的 IsOS 产品版本范围，以及每个必需软件包 ID 的一个选择器：精确数字发行版或已登记的开发 `source` 选择器。

```json
{
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {
      "island/mujoco-sim": "source"
    }
  }
}
```

**开发软件包选择：** 软件包引用可使用 `version:"source"`；`requirements.packages` 中对应条目也必须为 `source`。它选择为该 ID 显式登记的本地源码目录，构建当前磁盘内容，包括未提交修改。管理器将其解析为已验证的数字版本供准入使用；保存图保留选择值。同一 ID 的源码与数字版本引用冲突，缺失绑定会拒绝准备。登记与批准流程见[软件包准备][doc:packages]。

产品边界使用 SemVer，包含下界、不包含上界。新图及显式迁移默认从当前 IsOS 版本到下一补丁版（不含）；保存保留已编写的范围。无软件包的图使用空 `packages` 映射。产品、图和软件包版本相互独立。

软件包映射汇总所有具体软件包引用，包括节点与适配器固定版本，不取代这些引用。保存和组合自动重新生成汇总，无需已安装软件包。同一图中同一软件包 ID 的两个版本会被拒绝，包括跨 EOS 实例的冲突。手工编辑图必须使汇总与引用一致，才可准入；使用 `isos pkg requirements --graph FILE` 显式刷新。普通读取、安装、验证、Apply 和 Run 不改写图文件。本地安装流程见[启动 profile][doc:packages.profiles]。

<a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a>

## 绑定机器人图 `0.2.1`

[English][doc:sdk.node.robot-bound-graph-031:en] · [部件 Dispatcher][doc:nodes.eos.dispatcher.dispatcherparts-group]

图 `0.2.1` 在平铺的 `nodes` 映射旁保留非空 `robots` 和 `eos_instances` 映射。机器人键是 1–48 个字符的规范 ASCII 标识；其值要求非空白 `name`，可带 `id`，但必须与映射键相等。EOS 实例键遵循相同标识规则；其值要求 `robot_id` 字段指向已声明机器人，并可按 [EOS 池契约][doc:sdk.eos.pools]声明 `pools` 和 `pool_budget_bytes`。多个 EOS 实例可以指向同一机器人。每个 EOS 节点只属于一个实例，而每个实例只属于一个机器人。

IsOS 和 EI 节点路径仍为四段。EOS 节点路径增加实例段：`eos/<instance>/<layer>/<group>/<id>`。注册类型仍使用 `eos.<layer>.<group>.<type>@v0.2`；实例段不改变类型身份。保存的连接使用完整路径。EOS 本地连接只能连接同一实例中的节点；实例间协作不属于 Dispatcher。图验证器拒绝缺失实例、位置错误、跨实例本地连接和指向其他实例的 Dispatcher 部件。它根据准确注册的硬件命令输入检查具名部件端口，并要求该硬件输入引用所选 Dispatcher 输出。每次运行中，一个硬件节点仅归一个 Dispatcher 所有。 多部件 control Dispatcher 另外声明 `request` 输入和 `receipt` 输出，这两个名称保留，不能作为所选部件名称。request 从本地 EOS 接口或技能消费类型化命令封套，receipt 使用单独准入的跨核心路由。静态端口与硬件派生部件端口共存，保留各自目录契约。单部件 Dispatcher 保持已有 `command` 接口。

例如，图信封可为同一机器人声明两个独立 EOS 归属服务，并为另一机器人声明第三个归属服务。完整可部署起始图包含节点定义和连接；下例展示机器人和 EOS 实例映射：

```json
{
  "version": "0.2.1",
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {}
  },
  "robots": {
    "robot-a": {
      "name": "Robot A"
    },
    "robot-b": {
      "name": "Robot B"
    }
  },
  "eos_instances": {
    "arms": {
      "robot_id": "robot-a"
    },
    "base": {
      "robot_id": "robot-a"
    },
    "scout": {
      "robot_id": "robot-b"
    }
  }
}
```

每个 EOS 实例运行在独立的归属进程中。一个 Dispatcher 只服务该实例内的部件，因此仅服务一个机器人。多个 Dispatcher 可划分同一机器人的部件；整个机群的调度和协作仍在 Dispatcher 职责之外。

迁移期间仍可读取现有保存的 `0.3.0` 图。明确的迁移保留原有机器人 ID 和名称，将所有 EOS 节点归入 `primary` 实例，并将 EOS 节点及连接引用改为五段路径；仅修改 `version` 无效。Apply 和归属投影保留机器人及 EOS 实例身份，归属服务仅接收选定实例。

<a id="edges"></a><a id="edges--图连接"></a><a id="doc-sdk-node-graph-edges"></a>

## 图连接

[English][doc:sdk.node.graph-edges:en] · [端口](#ports)

输入引用格式为 `{"node":"core/layer/group/node","output":"out"}`，目标节点把它保存到已声明的输入名下。IsOS 检查两个实例是否存在于注册位置、端口是否匹配，以及图是否无环。如果两端都声明 `transport: "none"` 和 `delivery_mode: "declaration"`，则允许跨核心 `topology_link`；由于不跨边界传输载荷，不需要运行时桥接。

实时连接还要求两端的传输通道、投递模式、准确注册的负载 ID 和协议 `contract` 一致。两端都声明 `data_class` 时，类别不同会被 IsOS 以 `edge_data_class` 拒绝。对于两个节点类型均声明 `publication_router_v1` 的 EI 本地 `in_process` 事件连接，通用发布路由器提供路由证明，无需登记源类型／目标类型组合。其他实时连接要求可信归属方目录中的 `port_routes` 条目准确列出源节点类型与输出端口、目标节点类型与输入端口、传输通道、投递模式、负载 ID 和协议契约。跨核心 Unix 套接字桥接还要求两个端点配置均声明桥接端口，并且两个归属方均提供桥接适配器。缺少路由证明时，IsOS 拒绝连接。验证响应提供准确的 `source`、`output`、`target`、`input`，供客户端识别已准入连接。静态 `topology_link` 连接仍只是声明，不承载负载。

保留的 mock 控制示例包含按钮驱动的命令路径。按钮激活事件经过 EI 输入与意图节点后进入 EOS；EOS 演示技能在内部计算小幅变化，并输出绝对目标 `joint_position_command@v0.2`；Dispatcher 准入后交给模拟机械臂。状态池独立读取机械臂观测，因此无需返回连接。

内置目录为旧路径及跨核心边界保留演示图的精确 `port_routes`。通用 EI 发布能力不扩展到 EOS、Unix socket、原生插件或外部 worker；这些路径继续要求原有路由及适配器。执行器命令仍必须经过 EOS Dispatcher 准入。

<a id="publication-multiplicity"></a><a id="doc-sdk-node-publication-multiplicity"></a>

### 发布的连接数量

一个输出可连接多个目标输入：各目标收到相同逻辑值，而不是竞争取走一条消息。每个目标输入拥有一个有界 FIFO 队列，所有连接的生产者共同向它写入。处理器只接收声明的载荷；应用需要来源时应把来源放入载荷。运行时的来源／run／revision 记录独立保留。单个来源的顺序被保留；并发生产者按准入顺序合并，不保证来源间的全局顺序。

保存图的输入引用形式不变：声明 `cardinality: "many"` 的输入可列出多个引用。Apply 校验连接，不改变载荷类型；EI 绑定自动选择单目标／广播交付及单生产者／合并输入操作。修改连接后需要重新 Apply。单链接优化保持相同的准入、队列及 Stop 语义。通用 EI FIFO 路由器没有优先级或限速调度器：Apply 拒绝非零连接 `priority` 及 `desired_rate_hz.max` 请求（或 owner 投影中的交付上限），不会静默忽略。`desired_rate_hz.min` 仍是建议偏好，不保证吞吐；输出标称 `frequency_hz` 描述来源，不是交付上限。

通用 EI 路由器使用有界反压，队列及发布限制由用户通过[节点执行设置][doc:sdk.ei.authoring.graph-connections-and-execution-settings]配置。目标队列满时，在来源发布截止时间内等待，不静默丢弃值。发布成功表示所有已连接目标均已准入，不表示处理器执行完成。因此慢消费者可能拖慢生产者。扇出不是原子操作：后续目标超时或失败前，先前目标可能已收到值。同一次发布不会重发已准入目标；调用方不得自动重试整条发布。这不提供事务扇出或恰好一次处理。Stop 中断待处理等待并取消排队工作。

以上语义针对发布端点。元数据中的 service/action 角色不实现请求关联、目标取消或广播操作，必须另行实现其契约。

<a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--注册节点类型"></a>
EOS 可执行软件端点可声明 `eos_sdk_sync_v1`。EOS 目录为原生 v1 或编译 SDK 工厂支持的内部软件实现生成精确兼容的本地事件路由，要求载荷身份、协议契约、载体和数据类别均一致。该能力不授予硬件/Dispatcher 命令投递或跨所有者桥接，也不声明图 FIFO 宿主；其他 EOS 载体保留当前路由及资源要求。参见 [EOS 节点编写][doc:sdk.eos]。

## 注册节点类型

[English][doc:sdk.node.type:en] · [节点接口][doc:nodes] · [实例](#instance)

注册类型固定 `core`、`layer`、`group`、设置、端口、能力和生命周期。类型 ID 为 `<core>.<layer>.<group>.<type>@v0.2`，其中 `core` 为 `isos`、`ei` 或 `eos`。实例只提供身份与已声明的值，不能改变位置或行为。Apply 时 IsOS 合并归属方目录并验证所选类型。EI 和 EOS 实现自身接口行为；图节点只是这些接口的包装。

| 字段 | 当前含义 |
| --- | --- |
| `id`、`core`、`layer`、`group` | 准确的版本化身份和保存位置。 |
| `kind`、`description`、`lifecycle` | 展示角色和归属方生命周期。 |
| `interaction_roles` | 可选通信角色：`publisher`、`subscriber`、`service` 和 `action`；一个类型可同时具有多个角色。 |
| `capabilities` | 归属方声明的功能；允许空数组。 |
| `settings` | 实例可用值和默认值。 |
| `extensions` | 可选版本化配置与编辑器描述符，见[扩展](#extensions)。 |
| `inputs`、`outputs` | 类型化连接声明。 |
| `deprecated` | 旧版类型仍可用于已保存图，但不出现在 IsosUI 的添加菜单中。 |
| `implementation`、`service_inputs`、`service_outputs` | 可选的归属方实现和服务声明；仅声明不会启用路由。 |

当前机器人演示图使用共享 SDK 节点声明。显式池写入器将组合 EOS 状态与选定智能体图像送入 EI 上下文节点，并结合操作者文本。上下文进入 llama 推理节点；其文本输出经过 EI 命令桥和 EOS SDK 命令入口，再由 Dispatcher 交给声明的硬件。仅自由旁观相机进入 UI Vision。硬件、池／资源及模型设置均保持显式。参见[唯一图文件](../../../config/graph-pool/demo.nodes.json)及[机器人组合][doc:design.isos.robot]。

上表定义读者需要的类型声明字段；[端口](#ports)和[连接](#edges)说明连接方式。维护验证器的贡献者可在 [`contract/node/`][doc:contract.node:en] 找到机器可读的定义。

`interaction_roles` 描述注册类型参与通信的方式，不是传输、图边或权限授予。publisher 发出类型化数据，subscriber 消费数据；service 处理有界请求与应答；action 表示具有准入、进度或结果以及 Stop 语义的命令。处理节点可同时声明 publisher 和 subscriber。这四种角色适用于 IsOS、EI 与 EOS。归属方仍须分别声明准确端口、投递模式、载体和路由证明。省略角色列表时，旧类型声明仍可读取；读取方可根据实时输入与输出端口推导 subscriber 与 publisher 的展示角色，但不得根据端口名称推断 service 或 action 权限。

内建按钮类型展示位置和输出声明。输出指定负载和投递契约；实际发出的事件见[数据类型](#data_types)。

```json
{
  "id": "isos.ui.button.trigger@v0.2",
  "core": "isos",
  "layer": "ui",
  "group": "button",
  "kind": "software",
  "description": "Run-fenced, general-purpose one-click activation",
  "lifecycle": "internal",
  "capabilities": [
    "bridge"
  ],
  "settings": [],
  "inputs": [],
  "outputs": [
    {
      "name": "activation",
      "data_type": "button_activation@v0.2",
      "required": false,
      "transport": "unix_socket",
      "delivery_mode": "event",
      "cardinality": "one",
      "data_class": "event",
      "contract": {
        "owner": "isos",
        "id": "button-activation",
        "version": "1"
      }
    }
  ]
}
```

<a id="ports"></a><a id="ports--节点端口"></a><a id="doc-sdk-node-node-ports"></a>

## 节点端口

独立[部件节点][doc:nodes.eos.dispatcher] 将硬件绑定与转换从上游控制逻辑中分离，其选定输入表示与硬件输出表示可能不同。已实现的图生产者为 direct 模式下的内置演示技能；增量命令目前通过所有者命令 API 提交，部件图输入保持断开。任意软件包接口或技能输出不会仅因类型匹配而获得新的可执行命令入口，支持它需要生产者注册及所有者实现的准入路线。软件包不能认领部件的硬件输出或直接调用适配器绕过共用 Rust Dispatcher。扩展生产者不会增加新的核心转换模式，新模式需要所有者实现与验证。

[English][doc:sdk.node.node-ports:en] · [类型](#type) · [连接](#edges)

输入端口负责接收，输出端口负责发送。实时端口通过 `transport` 声明通信通道，并声明投递模式、准确注册的负载 `data_type`，以及包含 `owner`、`id`、`version` 的协议 `contract`。两端必须一致。若两端都声明 `data_class`，类别也必须一致。IsOS 仅在归属方支持实际路由时准入连接：使用[连接](#edges)定义的通用 EI 发布能力或精确路由声明。仅负载名称相同不能保证投递。

起始图使用已注册的类型化端口。IsOS → EI 和 EI → EOS 边界使用 `unix_socket`；归属方内部连接使用 `in_process`。激活连接承载 `button_activation@v0.2`；两条 EOS 命令连接承载 `joint_position_command@v0.2`。

| 字段 | 含义 |
| --- | --- |
| `name` | 在本方向内唯一的端口名。 |
| `data_type` | 准确的注册负载类型；静态声明使用 `topology_link`。 |
| `data_class` | 可选语义类别：软件包端口可使用 `image`、`observation`、`command`、`event`、`state` 或 `opaque`。两端都声明时值必须一致；它不能替代准确的 `data_type`。 |
| `frequency_hz` | 可选的正有限标称端口频率，单位为赫兹；不设置运行时采样节奏。软件包声明中已废弃的 `expected_rate_hz` 会被拒绝。 |
| `required` | 声明节点需要该连接。未连接的必需输入仍可保存并产生警告；连接并再次 Apply 前该路径不能投递。 |
| `transport` | 必需的通道：静态声明使用 `none`；实时端口使用明确支持的载体。 |
| `delivery_mode` | 静态声明使用 `declaration`；否则为准确的实时投递行为。 |
| `contract` | 实时端口必须提供 `{owner,id,version}` 协议身份；静态端口禁止提供。 |
| `cardinality` | 输入连接数量：`one` 或 `many`。SDK 输入默认为 `many`；输出可向多个输入广播。 |

`none` 与 `declaration` 必须成对出现。Apply 时 IsOS 检查来源和目标声明。EI 与 EOS 分别验证自己的归属方投影。运行时健康来自归属方进程状态，不来自端口。上表定义调用方可见的端口字段；维护验证器的贡献者可使用 [`contract/node/`][doc:contract.node:en] 下机器可读的定义。

<a id="data_types"></a><a id="data_types--节点数据类型"></a><a id="doc-sdk-node-node-data-types"></a>

## 节点数据类型

内置载荷身份、schema、codec 与字节限制来自根目录 `contract/schemas/node/payloads.json`，消费者解析其离线 schema 引用。同一身份的不同内容会被拒绝。语义变更应发布新版本身份并保留旧定义。已验证外部包提供自身不可变、带命名空间的 schema。不同包发布中的相同定义合并为一个注册项；节点与包选择仍保留精确发布身份。见[共享契约治理][doc:contracts.unified-contract-validation]。

本契约供生产者、消费者和 IsosUI 渲染器使用。发布贡献或核心目录只声明一次数据类型；注册[端口](#ports)引用其准确 `id`。IsOS 在 Apply 前拒绝重复 ID、缺失的负载元数据和不匹配的端口身份。不兼容的结构或含义必须使用不同的版本化 ID。生产者拥有负载字节与授权。

| 字段 | 类型／单位 | 含义与验证 | 缺失／默认值 |
| --- | --- | --- | --- |
| `id` | 非空字符串／类型 ID | 供端口和边使用的稳定身份。软件包贡献的 ID 以 `@v<version>` 结尾。 | 必填。 |
| `version` | 非空字符串／模式版本 | 本负载含义的版本，与软件包及 HTTP 版本独立。 | 必填。 |
| `purpose` | 非空字符串／展示文字 | 解释消费者可如何使用该值。 | 必填。 |
| `media_type` | 非空字符串／MIME 类型 | 描述表现形式；`json_v1` 要求 `application/json`。消费者还必须检查编解码器及模式。 | 必填。 |
| `codec` | 非空字符串／编码 ID | 标识准确编码，例如 JSON、UTF-8、图像、像素或音频编码。 | 必填。 |
| `schema` | 有效 JSON Schema 对象／负载结构 | 归属方定义结构化值或平面的形状及单位。若存在 `x-unit`，它必须是非空字符串。 | 必填。 |
| `max_payload_bytes` | 1–100,000,000 的整数／字节 | 在呈现或传输前限制单个编码负载。 | 必填。 |

同一组字段可描述记录、文本、时间序列、图像、像素平面、深度、检测和音频。渲染器只在检查注册端口、编解码器、媒体类型、模式、大小上限及自身能力后选择方法；[UI 选择][doc:sdk.isos.generic-output-data-selection]说明此过程。类型名称本身不授权解码。

IsOS 在软件包验证或 Apply 时检查描述符完整性、JSON Schema 语法、单位注解和声明的字节上限。归属方依据该上限、模式和语义规则检查每个编码值，包括来源身份、新鲜度、坐标系、单位、有限数值、向量和图像尺寸以及资源可用性。准确的数据 ID 不意味着转换、传输或执行器授权。大型媒体和数据集使用有界引用；新二进制编解码器须有解码器和字节上限后才能注册。

<a id="doc-sdk-node-unified-datatype-registration"></a>

### 统一数据类型注册

根目录 `contract/` 资源继续作为可复用载荷定义的权威来源，不新增网络注册服务。Rust 共享节点 SDK 与 Python EI SDK 实现同一注册契约。各归属方在运行前从标准描述符和已验证包贡献构建选定注册表。节点导入 SDK 标准载荷，或在节点旁声明带命名空间的本地载荷；SDK 编译负责生成注册与导出元数据。普通节点新增不需要手写 Core 目录项。

描述符严格保留上述七个字段。完全相同的重复引用合并为一个定义；版本、用途、媒体类型、编解码器、模式或编码字节上限的任何差异均拒绝。本地或包声明不能占用标准身份，即使定义完全相同。包固定信息与来源是独立溯源信息，不属于载荷含义。多个已验证包可共享相同贡献定义；选定目录保留确定性的来源归属。新增贡献身份使用点分命名空间和与 `version` 一致的准确 `@v<主版本>.<次版本>` 后缀；标准兼容性保留已发布身份。

注册表查找准确、顺序确定，调用方不能修改已注册定义。SDK 在消息处理前离线解析模式引用；无法解析的引用在注册时拒绝。JSON Schema 方言遵循显式 `$schema`，默认使用 draft 2020-12。通用字节与模式检查断言支持的标准格式，并使用注册描述符和显式准入的上限。归属方门面保留语义验证与授权：匹配数据类型不会创建路由或授予运动权限。既有 EOS 四元数、通道检查以及单独准入的图像大小策略仍属于归属方契约，不是节点自行推断的通用注册例外。

`node info` 展示各使用数据类型的完整描述符、标准或包来源以及所属端口绑定。声明元数据与运行时有效上限必须保持可区分。配置、服务依赖与不支持的能力必须显式表达；注册表或归属方不可用时不能猜测载荷元数据。共享一致性夹具 `contract/node/datatype-registry-v1.fixture.json` 在两个 SDK 中检查身份、冲突、标准身份保护和编码载荷拒绝。

<a id="data_types--隔离节点库与场景描述符身份"></a>

### 隔离节点库与场景描述符身份

隔离节点库使用归属核心配置表示 `0.2.1` 和节点类型后缀 `@v0.2`；保存图仍为 `0.2.1`，起始图既有数据含义保持不变。新增的 JSON v1 描述符使用准确 ID；归属接口定义字段及可执行的验证。新增隔离处理器的输入端口是可选声明；归属方直接调用不会创建图边或路由。下列场景描述符没有处理器或端口。

| 归属方 | 既有注册 ID | 新增 ID |
| --- | --- | --- |
| EI | `resource_bundle@v0.2`、`observation_set@v0.2`、`context_snapshot@v0.2`、`selected_mission@v0.2`、`primitive_proposal@v0.2`、`health_update@v0.2` | `language_instruction@v0.2`、`vla_input@v0.2`、`grounded_goal@v0.2`、`motion_proposal@v0.2`、`prediction@v0.2`、`memory_reference@v0.2` |
| EOS | `image_frame@v0.2`、`joint_state@v0.2` 以及下文既有的硬件和机械臂类型 | `sample_request@v0.2`、`physical_event@v0.2`、`device_status@v0.2`、`stop_request@v0.2`、`stop_latch@v0.2`、`evidence_record@v0.2`、`episode_reference@v0.2`、`gap_record@v0.2`、`manifest_request@v0.2`、`dataset_manifest_reference@v0.2` |
| 仅 EOS 场景数据 | — | `depth_frame_ref@v0.2`、`segmentation_mask_ref@v0.2`、`point_cloud_ref@v0.2`、`physical_detection@v0.2`、`imu_sample@v0.2`、`force_torque_sample@v0.2`、`tactile_sample@v0.2`、`contact_event@v0.2`、`audio_chunk_ref@v0.2` |

这些名称表示不同含义，不是别名。EI 拥有认知和提案语义；EI 运动提案绝不是 EOS 命令。EOS 拥有测量、物理状态、证据来源和 Dispatcher 准入。直接处理器的验证、不可用状态和 Stop 行为见 [EI 隔离库][doc:sdk.ei.library.isolated-ei-cognition-nodes]及 [EOS 隔离库][doc:sdk.eos.library.isolated-eos-node-library]。仅描述符类型及其限制见 [EOS 场景数据契约][doc:types.scene.eos-physical-scene-data]。

起始图注册 JSON v1 负载 `button_activation@v0.2`（上限 1,024 字节）与 `joint_position_command@v0.2`（上限 16,384 字节）。[按钮节点][doc:nodes.isos.ui.input.button-group-interface]定义激活字段，[共享机械臂类型][doc:types.hardware.jointpositioncommandv02]定义多个 EOS 节点使用的标准绝对位置命令。IsOS 经 EI 传递前一种类型；只有 EOS 创建后一种类型。界限与准入见 [EOS 机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]。

[按钮节点接口][doc:nodes.isos.ui.input]给出完整激活值、字段限制与事件行为。

通用 EOS 硬件声明新增 `image_frame@v0.2`、`base_state@v0.2`、`joint_state@v0.2`、`base_twist_command@v0.2` 和 `joint_position_command@v0.2`。它们使用 JSON v1 描述符和准确的边类型身份。其语义及命令准入边界见 [EOS 通用硬件契约][doc:sdk.eos.hardware.general-eos-hardware-declarations]。

[English][doc:sdk.node.node-data-types:en]

<a id="selectors"></a><a id="selectors--设置与选择器"></a><a id="doc-sdk-node-settings-and-selectors"></a>

## 设置与选择器

本页供类型发布者和 UI 作者使用。IsOS 当前依据注册类型验证实例设置，并从声明的来源投影选择器选项。选择器是设置声明，不是软件包专属表单或请求时的驱动参数。[资源][doc:sdk.package.generic-package-resources]解释经过验证的软件包选项。

| 字段 | 类型／单位 | 含义与验证 | 缺失／默认值 |
| --- | --- | --- | --- |
| `name` | 非空字符串／设置 ID | 在一个注册类型内唯一。 | 必填。 |
| `data_type` | 枚举／JSON 值类别 | `string`、`number`、`integer`、`boolean`、`array`、`object`；当前别名还包括 `string_array`、`string_table`、`positive_integer`、`positive_number`、`nonnegative_integer`。 | 必填。 |
| `required` | 布尔值／存在规则 | 必填实例值缺失时，需要类型声明的默认值。 | 必填。 |
| `description` | 非空字符串／展示文字 | 告诉作者选择什么及其单位。 | 必填。 |
| `unit` | 非空字符串／物理或展示单位 | 说明数值或文本如何度量。 | 可选。 |
| `min`、`max` | 有限数字／设置单位 | 限定数值实例；`min` 不得大于 `max`。 | 可选；无对应边界。 |
| `default` | 与 `data_type` 匹配的值 | 填补省略的实例值。 | 可选；无默认值。 |
| `choices` | 非空匹配值数组 | 限定合法选项。 | 可选；无有限列表。 |
| `selector.provider` | 非空字符串／选项提供者 | 指定 `package`、`graph`、`owner` 或本地 `ui` 选项来源。`owner` 从选中的 EOS 或 EI 设置服务取得上下文选项；`ui` 在浏览器本地提供选项。 | 存在 `selector` 时必填。 |
| `selector.resource` | 非空字符串／资源类别 | 指定请求的选项类型。 | 存在 `selector` 时必填。 |
| `selector.package_from` | 非空字符串／设置引用 | 选择提供选项的精确软件包锁定。 | 可选。 |
| `selector.filter` | 对象／提供者过滤条件 | 不解释归属方负载而限制选项。 | 可选；空过滤条件。 |

IsosUI 根据声明渲染提供者选项。图、软件包和归属方选项只是预览；Apply 会再次验证，避免过期选择获准。归属方未返回选项时，选择器被阻止，不允许输入未经验证的文本。按键或组合键说明固定节点设置：它属于实例配置，而发出的信号属于输出端口单独声明的负载契约。设置声明不启用浏览器键盘控制。

**正数设置：** `positive_number` 接受大于零的有限整数或小数。可选 `min` 与 `max` 可以是小数，且包含边界；默认值须满足相同类型与边界约束。EOS 注册表准入对整数设置别名仍只接受整数值及整数边界。

[English][doc:sdk.node.settings-and-selectors:en]

<a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a>

## 版本化节点扩展

[English][doc:sdk.node.versioned-node-extensions:en] · [设置](#selectors) · [软件包兼容性][doc:sdk.package.verified-package-admission]

注册类型可声明 `extensions`；省略列表表示没有扩展，保留现有声明行为。扩展属于已验证类型，不属于保存实例。它们添加可验证配置或编辑器描述，不改变图 `0.2.1`、原生 ABI v1/v2 或归属方工作进程协议。扩展不能添加可执行端口、处理器、路由或执行器权限；这些仍需要实现支持、精确端口及现有准入契约。

| 字段 | 类型／单位 | 验证与兼容规则 | 缺省行为 |
| --- | --- | --- | --- |
| `extensions` | 数组／描述符 | 最多 32 项，`id` 不重复。 | 可选，空列表。 |
| `id` | 字符串／命名空间身份 | 最多 128 个 ASCII 字符；小写点分命名空间，各段以小写字母开头，后续仅含小写字母、数字或 `_`。 | 必填。 |
| `version` | 字符串／扩展版本 | 非空白，最多 32 个字符；由准确 ID 与版本共同定义解释方式。 | 必填。 |
| `kind` | 枚举／解释类别 | `presentation` 或 `validation`。 | 必填。 |
| `required` | 布尔值／读取要求 | 未知展示扩展必须为 `false`；验证扩展必须受支持，不能忽略。 | 必填。 |
| `config` | 对象／扩展设置 | 紧凑 UTF-8 JSON 序列化后最多 65,536 字节。已知配置拒绝未知字段。 | 必填。 |

描述符字段严格校验。未知可选展示 ID 的有界不透明 `config` 在目录与编辑过程中保留，可退回普通编辑器。未知必需扩展与未知验证扩展均被拒绝。已知 ID 使用错误版本、类别或 required 值时被拒绝，不能降级成不透明元数据。每个已知配置仅含一个 `settings` 对象，包含 1–64 项，键必须指向已存在的字符串设置。扩展不改变基础设置类型、必填／默认行为或归属方约束。

`isos.node.presentation` 版本 `1` 要求 `kind:"presentation"`、`required:false`。每项设置必须声明 `widget:"text"` 或 `"multiline"`，可选 `placeholder` 最多 256 个 Unicode 码点，只有 multiline 可声明整数 `rows`，范围为 2–20。省略行数时使用编辑器普通大小。不能指向具有 selector 或 choices 的设置；选择验证不能被自由文本替代。该扩展描述 Web 编辑器；其他客户端可用普通字符串编辑器编辑相同值。

`isos.node.string_constraints` 版本 `1` 要求 `kind:"validation"`、`required:true`。每项设置至少声明 `min_length` 或 `max_length`，两者均为 0–1,048,576 的整数，单位为 Unicode 码点；最小值不能超过最大值。边界检查声明默认值与实例有效值，包括由默认值填充的省略设置；无默认值的可选缺失设置仍保持缺失。基础归属方规则仍生效，例如即使 `min_length` 为零，EOS 字符串仍须非空白。码点不是 UTF-8 字节或 JavaScript UTF-16 代码单元。

含扩展类型的软件包必须使用清单 schema `0.2.2`，并在 `compatibility.required_owner_capabilities` 中声明 `{ "owner": "<类型所属核心>", "capability": "node-extensions-v1" }`；每个受影响核心只出现一次。包验证检查声明，选定归属方预检在启动前检查其公布能力。新读取器接受受支持旧声明，不添加扩展或改变其值。不认识清单 schema `0.2.2` 的旧管理器会在解释节点扩展之前拒绝该发行版；旧部署应保留原精确包 pin。不能为兼容而剥离必需约束。

通过 Rust 源码字面量构造 `NodeType` 的调用方需要初始化新增 `extensions` 字段（空向量保留既有行为），并重新编译这些源码调用方；既有序列化声明与原生 C 函数表无需修改。

### 配置示例

以下贡献片段配置已有的 `instruction` 字符串设置，并不是完整可运行发行版。发布者还须提供归属方支持的实现、包 pin、必要路由及已验证构件。资源选择器使用现有 `settings[].selector` 契约，而不是文本展示扩展。运行期间收到的指令应为强类型输入端口，而不是这里的持久设置。

```json
{
  "schema_version": "0.2.2",
  "compatibility": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.3.0",
    "required_owner_capabilities": [
      {
        "owner": "ei",
        "capability": "node-extensions-v1"
      }
    ]
  },
  "node_contributions": {
    "node_types": [
      {
        "id": "ei.cognition.example.instruction@v0.2",
        "core": "ei",
        "layer": "cognition",
        "group": "example",
        "kind": "software",
        "description": "Configure an instruction",
        "lifecycle": "process",
        "capabilities": [],
        "settings": [
          {
            "name": "instruction",
            "data_type": "string",
            "description": "Instruction applied at the next run",
            "required": false,
            "default": "Inspect the scene"
          }
        ],
        "inputs": [],
        "outputs": [],
        "extensions": [
          {
            "id": "isos.node.presentation",
            "version": "1",
            "kind": "presentation",
            "required": false,
            "config": {
              "settings": {
                "instruction": {
                  "widget": "multiline",
                  "placeholder": "Describe the inspection",
                  "rows": 4
                }
              }
            }
          },
          {
            "id": "isos.node.string_constraints",
            "version": "1",
            "kind": "validation",
            "required": true,
            "config": {
              "settings": {
                "instruction": {
                  "min_length": 1,
                  "max_length": 4096
                }
              }
            }
          }
        ]
      }
    ]
  }
}
```

选择发行版的精确 pin，设置 `settings.instruction` 或保留声明默认值，然后按[首次使用流程][doc:isos.first-deployment]验证、Apply 并开始新 Run。指令超长、不支持的扩展版本、缺少必需能力或在选择器设置上使用文本组件都会导致准入失败。编辑设置不会改变已经应用的 generation。

### 读取器与归属方兼容性

扩展支持不会使所有基础设置类型或选择器提供方都能跨核心移植。选定归属方接受的声明仍是执行边界；宽泛的编写 schema 或已经显示的控件不代表归属方支持。

| 读取器或归属方 | 现有设置与选择器边界 | 扩展行为 |
| --- | --- | --- |
| IsOS | 验证声明值与默认值、包 pin 及精确路由；JSON 设置词汇比 EOS 严格读取器更广。选择器选项来自已准入提供方。 | 验证已知描述符、约束及包能力要求，保留未知可选展示扩展。 |
| EI | 负责认知实现与执行记账；包声明验证独立于原生／外部调用。 | 验证已知配置扩展，不添加调用协议或绕过 EOS 准入。 |
| EOS | 严格设置类型为 `string`、`positive_integer`、`nonnegative_integer`、`string_array`、`string_table`、`object_array`、`object`。选择器提供方为 `package`、`registry`、`graph`，资源组合由归属方限定。 | 在现有边界内验证配置扩展和字符串有效值。 |
| Web UI | 渲染设置与提供方选项；浏览器本地 `ui` 选择器仍不受支持，并阻止表单提交。 | 渲染 text/multiline 元数据，保留选择器权威性和不透明可选展示扩展。 |
| TUI 与其他客户端 | 使用现有设置和图操作；编辑器展示由客户端决定。 | 可用普通字符串编辑器处理可选展示；服务器与归属方仍强制验证必需约束。 |

新的可选设置需要明确缺失／默认行为及新精确包发行版。不兼容的设置含义、端口或载荷需要独立公共契约和明确迁移。新的原生调用需要受支持 ABI；仅有配置扩展不足以成为更改 ABI 的理由。

<a id="authoring"></a><a id="authoring--节点声明规则"></a><a id="doc-sdk-node-node-declaration-rules"></a>

## 节点声明规则

[English][doc:sdk.node.node-declaration-rules:en] · [配置形态](#profile) · [类型](#type)

图格式 `0.2.1` 在 `nodes` 映射之外声明机器人和 EOS 实例；IsOS 与 EI 路径为四段，EOS 路径为含实例的五段。每个注册 ID 遵循 `<core>.<layer>.<group>.<type>@v0.2`；其实例必须位于相同核心、层和组。[起始图](../../../config/graph-pool/demo.nodes.json)展示了代表性的声明。

编写图之前，先选择当前可执行的路径：

| 核心 | 支持的贡献实现 | 当前图限制 |
| --- | --- | --- |
| IsOS | `isos.ui.external.v1`、版本 `1`、`unix-socket-v1` 直属子进程；[请求/应答契约][doc:nodes.isos] | 声明的 UI 端口支持独立输入和读取；连接此节点的图边会被拒绝。 |
| EI | Linux `isos_node_v1` `.so` 或 `ei.owner.stage.v1` 外部工作进程；[EI 节点契约][doc:sdk.ei.worker.ei-activation-nodes] | 执行器交付仍须经过 EI 运行／路径检查与 EOS 准入。 |
| EOS | 软件节点使用 Linux `isos_node_v1` `.so`，服务绑定适配器使用 `isos_node_v2`；[EOS 贡献契约][doc:interfaces.server.eos.eos-package-node-contributions] | 完整的模拟机械臂演示链可与贡献的观测及软件节点沿已注册路线同时运行。跨软件包执行器命令会被拒绝；服务绑定的 v2 执行器需要声明的 Dispatcher 路由。v2 ABI 没有类型化软件输入回调。 |

贡献的类型按[类型接口](#type)声明带版本的数据类型和精确端口。已验证的[软件包发行版][doc:sdk.package.package-release-contract]列出该类型、原生库或外部进程，以及所有者确能交付的路线。实例以规范路径作为唯一映射键身份（不重复声明 `id`），IsOS/EI 使用 `<core>/<layer>/<group>/<id>`，EOS 使用 `eos/<instance>/<layer>/<group>/<id>`；实例提供精确的 `{id,version}` 软件包固定版本、允许的设置和必需输入引用。IsOS 拒绝缺少已验证实现、位置或端口不符、以及未声明的路线。

[图 API][doc:interfaces.server.isos.graph-api-v1]定义修订准入；[注册表](#registry)定义软件包和所有者声明。创建、验证及运行命令见[节点首次使用指南][doc:isos.first-use]。

9 节点起始图声明类型化控制链及独立的 EOS 状态读取节点。激活事件经 EI 到达 EOS；EOS 演示技能在内部计算有界变化，并输出六关节绝对位置目标给模拟适配器。模拟观测源将独立采样的状态发布到 EOS 状态池；IsOS 监视接口读取所选快照，无须图返回边。混合示例的控制路径缺少激活源，还将软件包相机帧经 EOS 视觉流送到 UI 视觉监控。未知类型、错误位置、不兼容端口会导致准入失败；缺少必需输入会产生警告。模拟适配器没有实体执行器路由。

混合演示图的 Vision 链为 `front_camera` → `front_camera_flow` → `front_monitor`。MuJoCo 相机保持 1280×720、30 Hz 设置并输出 JPEG。两个下游期望速率上限均为 32 Hz，以便在毫秒级交付间隔下通过 30 Hz 采集。这些设置并非浏览器实测速率的保证。

断开的必需输入保留在所编辑的图中。Apply 可以保存该图；重新连接输入并再次 Apply 之前，受影响的路径不能交付数据。

输入端口可以将来源包装为 `{"sources":{"node":"<source-path>","output":"<port>"},"desired_rate_hz":{"min":10,"max":30}}`。两个速率边界均为可选的有限正数，单位为 Hz；省略包装表示端口无上限。对于实现交付限速的路径，IsOS 从 `max` 推导交付上限；通用 EI FIFO 路径按[连接](#edges)说明拒绝此控制。如果注册的来源输出可选的官方 `frequency_hz` 小于 `min`，则发出警告。最小值只是期望，不会生成帧。边的 `frequency_hz` 不再由图作者设置。来源可以省略软件包输出端口的 `frequency_hz`；数据继续传递，直到后续输出端口声明官方频率时才进行频率比较。若来源采集频率可配置，应优先使用节点声明的 `settings.capture_frequency_hz`（包括注册默认值）；没有该设置声明的节点类型使用旧的 `node.adapter.settings.frequency_hz`，设为 `(0, 1000]` Hz 范围内的数值。v1 或 v2 原生 Vision 来源必须设置此值，才能采集画面并写入来源池；软件包的官方频率本身不会调度采集，缺少实例设置时不会生成池中画面。此自定义适配器设置控制来源，但不会成为软件包的官方频率。旧软件包中的 `expected_rate_hz` 声明须迁移为 `frequency_hz`。

<a id="registry"></a><a id="registry--自定义节点注册表v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a>

## 自定义节点注册表（v0.2.3）

[English][doc:sdk.node.custom-node-registry-v023:en] · [节点接口][doc:nodes] · [软件包发布][doc:sdk.package.package-release-contract]

IsOS 根据自身的 UI 声明及所选 EI、EOS 所有者目录，组合针对图的注册表。软件包通过 `node_contributions` 提交声明，并由精确的 `{id,version}` 固定版本选择已验证字节。注册本身不授予执行权限。图准入前，跨核心路由必须获得相关所有者的目录声明。

注册类型可选的 `interaction_roles` 描述其通用通信行为：`publisher`（发布者）、`subscriber`（订阅者）、`service`（服务）或 `action`（动作）。一个类型可以声明多个角色。这些角色便于阅读图，也供 Web UI 区分节点卡片；它们不能替代精确端口声明、所有者路由声明或 Dispatcher 准入。未声明角色的目录仍有效；UI 可以从实时输出或输入端口推断发布者或订阅者。服务和动作必须显式声明。

<a id="registry--软件包与核心注册边界"></a>

### 软件包与核心注册边界

软件包管理器是已安装发行包、已验证字节、贡献节点类型、数据类型、资源、进程和精确固定版本的唯一来源。IsOS 仅向核心的设置接口传入该核心的图投影和已验证软件包引用。核心通过目录与验证操作返回受支持的类型、路由、适配器和诊断。IsOS 按完整类型 ID 和精确软件包固定版本合并声明，核对图中每条连接的两端所有者，并在所有选定所有者接受后发布图。软件包名、组名、可执行文件名和硬件实现均不选择特殊注册路径。未知软件包采用相同准入顺序；安装或链接并验证发行包之前，其内容保持未知。

图格式 `0.2.1` 保留 `isos`、`ei`、`eos` 三个核心和现有的 `@v0.2` 类型标识。软件包可以在其中一个核心下选择层和分组名称；类型 ID 必须与声明的位置一致。每个类型固定位置、设置、端口、载体和实现。实例在对应位置选择类型，并提供值及精确的软件包固定版本。非模拟 EOS 硬件类型由软件包声明，不再内建。重复的类型或数据标识、错误的位置、未声明的库、变化的字节、不受支持的 ABI 和不可用的所有者实现均拒绝准入。

<a id="registry--实现形式"></a>

### 实现形式

`implementation.kind: "native_plugin"` 选择 Linux `isos_node_v1` 或 `isos_node_v2`，并在 `node_contributions.libraries` 中以 SHA-256 声明一次的软件包内安全相对 `.so` 路径。所属进程加载该库，并负责其内存、线程、生命周期和 Stop 证明。[v1 C 头文件](../../../contract/node/isos_node_v1.h)和 [v2 C 头文件](../../../contract/node/isos_node.h)定义 ABI。所有调用返回有界状态；主机在回调返回前复制输出字节。非零 Stop 结果不能证明执行器已静止。

`implementation.kind: "external"` 指定版本 `1` 的所有者接口和生命周期适配器。所有者验证接口，启动或连接所声明的工作进程，将其绑定到所选运行和修订，并在报告完成前证明 Stop。接口仅供所有者使用；节点声明不能提供任意可执行命令或执行器路由。

<a id="registry--数据和载体"></a>

### 数据和载体

[类型接口](#type)定义供读者理解的节点元数据；注册的[数据类型](#data_types) 包含 JSON Schema、编解码器、媒体类型和字节上限。实时端口精确选择一种 `in_process` 或 `unix_socket` 载体、交付模式、数据类型和 `{owner,id,version}` 协议契约。`none` 仅用于静态声明。所有者为已实现路径通告通用发布能力，其他路径通告精确 `port_routes`／`bridge_adapters`；适用范围由[连接准入](#edges)定义。端口名称匹配本身不授权交付。Unix socket 信封包含运行 ID、图修订、源节点、输出端口、数据类型和有界载荷。IsOS 及两端所有者在跨界时检查这些绑定。

<a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a>

## 迁移保存配置或软件包实现

保存的扁平图 `0.2.1` 与嵌套归属方运行时 profile `0.2.1` 是不同契约，按归属接口及结构区分。IsOS 将保存的 `nodes` 映射转换为选中归属方的 `cores`/层级投影；版本字符串相同不代表两种表示可互换。当前保存实例使用图 `0.2.1`，包含机器人/EOS 实例映射和规范路径键。[图转换 API][doc:interfaces.server.isos.graph-api-v1]返回草稿，转换本身不保存也不 Apply。

`0.3.1` 转换为 `0.2.1` 会增加[需求](#requirements)，保留图结构及精确引用，并拒绝软件包版本冲突。保留原字节与修订，预览转换，检查节点路径、输入引用和 Dispatcher 部件绑定，再针对原修订保存。Run 前完成验证和 Apply。`0.3.0` 转换保留机器人身份，增加 EOS 实例 `primary`，并将 EOS 引用重写为五段路径。更早的嵌套表示需要通过支持的读取器进行结构转换，只改版本字符串无效。迁移后验证成功投递、拒绝、失败和 Stop。

软件包迁移独立进行：实现字节或契约变化时发布新的精确版本，选择新固定版本，审查设置与端口并重新准入。并列安装不会升级图固定版本。开发载荷变化后必须显式重新链接。不同的数据含义需要独立载荷 ID；ABI 变化要求实现新 ABI 且核心支持。v2 原生接口不能替代 v1 通用软件输入。见[原生 ABI 选择][doc:sdk.native.choose-the-abi]和[软件包兼容性][doc:sdk.package.verified-package-admission]。

<a id="doc-sdk-node-debug-input-admission"></a>

## 调试输入准入

实例可以声明 debug_inputs：可选数组，最多包含 64 个互不重复的已注册输入名（ASCII 字母开头，后续为字母、数字或下划线，最多 48 个字符）。省略或 [] 禁用调试发布。后继实例模式为 contract/node/{node-instance,saved-node-instance}.v2.schema.json；原有固定模式保持不可变。此增量选项不改变图格式 0.2.1 或载荷版本。保存、Apply 并 Run 修改后的图再使用。

仅 Dispatcher 层之外的软件节点可以接纳调试输入；硬件和安全适配器拒绝。EI 接纳已注册运行时输入；EOS 接纳受支持的原生软件输入；IsOS 支持贡献的外部 worker 输入，内置 UI 节点不开放通用调试接口。调试输入通过正常回调/队列及图投递接收已注册载荷，不能冒充硬件输出、创建图边或授予运动权限。下游执行器命令仍须经过正常 Dispatcher 准入。成功回复表示输入被接纳，不表示物理执行完成。删除允许列表并 Apply/Run 可关闭输入。

```json
{
  "node_type": "ei.bridge.input.trigger@v0.2",
  "debug_inputs": [
    "activation"
  ],
  "inputs": {
    "activation": {
      "node": "isos/ui/button/trigger",
      "output": "activation"
    }
  }
}
```

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [软件包与扩展 SDK][doc:sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/sdk</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS 节点与技能 SDK](eos_cn.md)
  - [IsOS 共享基础](foundation_cn.md)
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [IsOS 节点 SDK 与外部工作进程](isos_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [软件包编写与注册契约](package_cn.md)
- 下级目录：
  - [ei/](ei/)
  - [eos/](eos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contract.node:en]: <../../../contract/node/README.md>
[doc:contracts.unified-contract-validation]: <../../contract_cn.md#doc-contracts-unified-contract-validation>
[doc:design.isos.robot]: <../../core/isos/robot_cn.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.isos.graph-api-v1]: <../server/isos_cn.md#doc-interfaces-server-isos-graph-api-v1>
[doc:isos.first-deployment]: <../../start/isos_cn.md#doc-isos-first-deployment>
[doc:isos.first-use]: <../../start/isos_cn.md>
[doc:nodes]: <../../node/README_cn.md>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher_cn.md>
[doc:nodes.eos.dispatcher.dispatcherparts-group]: <../../node/eos/dispatcher_cn.md#doc-nodes-eos-dispatcher-dispatcherparts-group>
[doc:nodes.isos]: <../../node/isos/README_cn.md>
[doc:nodes.isos.ui.input]: <../../node/isos/ui/input_cn.md>
[doc:nodes.isos.ui.input.button-group-interface]: <../../node/isos/ui/input_cn.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:packages]: <../../package_cn.md>
[doc:packages.profiles]: <../../package_cn.md#doc-packages-profiles>
[doc:project]: <../../../README_cn.md>
[doc:sdk]: <../sdk_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <ei/authoring_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.library.isolated-ei-cognition-nodes]: <ei/library_cn.md#doc-sdk-ei-library-isolated-ei-cognition-nodes>
[doc:sdk.ei.worker.ei-activation-nodes]: <ei/worker_cn.md#doc-sdk-ei-worker-ei-activation-nodes>
[doc:sdk.eos]: <eos_cn.md>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <eos/hardware_cn.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:sdk.eos.pools]: <eos/pools_cn.md>
[doc:sdk.isos.generic-output-data-selection]: <isos_cn.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.native.choose-the-abi]: <native_cn.md#doc-sdk-native-choose-the-abi>
[doc:sdk.node.custom-node-registry-v023:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.graph-edges:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-data-types:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-node-data-types>
[doc:sdk.node.node-declaration-rules:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.node-ports:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-node-ports>
[doc:sdk.node.node-profile-in-the-saved-graph:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.robot-bound-graph-031:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-robot-bound-graph-031>
[doc:sdk.node.saved-node-instance:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.type:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-type>
[doc:sdk.node.versioned-node-extensions:en]: <../../../docs/api/sdk/node.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.generic-package-resources]: <package_cn.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.package-release-contract]: <package_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <package_cn.md#doc-sdk-package-verified-package-admission>
[doc:types]: <../type_cn.md>
[doc:types.hardware.jointpositioncommandv02]: <../type/hardware_cn.md#doc-types-hardware-jointpositioncommandv02>
[doc:types.scene.eos-physical-scene-data]: <../type/scene_cn.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
