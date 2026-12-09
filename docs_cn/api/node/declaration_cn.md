# 节点声明

[节点概览][doc:sdk.node] · [English][doc:sdk.node.declaration:en]

定义节点类型接收和发布的数据以及对执行归属方的要求时，请查阅本页。

## 声明内容

| 声明 | 作者提供的内容 |
| --- | --- |
| 节点类型 | 版本化类型 ID、归属核心、层与组，以及标签和简短说明。 |
| 实现 | 软件包节点提供包内相对路径的入口或库，以及支持的归属方接口或 ABI 版本。IsOS 验证产物，归属方管理生命周期。 |
| 端口 | 稳定名称、方向、准确的载荷类型和交付契约。优先复用 SDK 类型，自定义载荷需要版本化描述符。没有图输入输出的节点可以留空。 |
| 设置和依赖 | 声明节点所需的运行设置和依赖，并在适用时给出类型、默认值、单位、边界和选择来源。硬件适配器声明可接受的选择器和约束。没有设置的节点可以留空。 |

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a>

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

实例路径是逻辑键。更改标签会保留原键。更改层、组、局部 ID 或 EOS 实例会产生新键，必须同步更新引用。

<a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--注册节点类型"></a>

## 注册节点类型

[English][doc:sdk.node.type:en] · [节点接口][doc:nodes] · [实例][doc:sdk.node.saved-node-instance]

注册类型固定 `core`、`layer`、`group`、设置、端口、能力和生命周期。类型 ID 为 `<core>.<layer>.<group>.<type>@v0.2`，其中 `core` 为 `isos`、`ei` 或 `eos`。实例只提供身份与已声明的值，不能改变位置或行为。Apply 时 IsOS 合并归属方目录并验证所选类型。EI 和 EOS 实现自身接口行为；图节点只是这些接口的包装。

| 字段 | 当前含义 |
| --- | --- |
| `id`、`core`、`layer`、`group` | 准确的版本化身份和保存位置。 |
| `kind`、`description`、`lifecycle` | 节点类别、供人阅读的用途及生命周期模型。归属方定义设置、故障和 Stop 行为。 |
| `interaction_roles` | 可选通信角色：`publisher`、`subscriber`、`service` 和 `action`；一个类型可同时具有多个角色。 |
| `endpoints` | 有序的端点声明，包含唯一的 `name`、`role`（service 或 action）、请求输入 `input`、结果输出 `output`，动作可指定反馈输出 `feedback`。注册类型必须声明相应角色和端口。 |
| `capabilities` | 归属方声明的功能；允许空数组。 |
| `settings` | 实例可用值和默认值。 |
| `extensions` | 可选版本化配置与编辑器描述符，见[扩展][doc:sdk.node.versioned-node-extensions]。 |
| `inputs`、`outputs` | 声明的输入与输出端口。每个实时端口指定数据类型、载体、交付模式及带版本的协议。 |
| `deprecated` | 旧版类型仍可用于已保存图，但不出现在 IsosUI 的添加菜单中。 |
| `implementation`、`service_inputs`、`service_outputs` | 可选的归属方实现和服务声明；仅声明不会启用路由。 |

上表定义读者需要的类型声明字段；[端口][doc:sdk.node.node-ports]和[连接][doc:sdk.node.graph-edges]说明连接方式。维护验证器的贡献者可在 [`contract/node/`][doc:contract.node] 找到机器可读的定义。

`interaction_roles` 描述注册类型参与通信的方式，不是传输、图边或权限授予。publisher 发出类型化数据，subscriber 消费数据；service 处理有界请求与应答；action 表示具有准入、进度或结果以及 Stop 语义的命令。处理节点可同时声明 publisher 和 subscriber。这四种角色适用于 IsOS、EI 与 EOS。归属方仍须分别声明准确端口、投递模式、载体和路由证明。省略角色列表时，旧类型声明仍可读取；读取方可根据实时输入与输出端口推导 subscriber 与 publisher 的展示角色，但不得根据端口名称推断 service 或 action 权限。

<a id="ports"></a><a id="ports--节点端口"></a><a id="doc-sdk-node-node-ports"></a>

## 节点端口

[English][doc:sdk.node.node-ports:en] · [类型][doc:sdk.node.type] · [连接][doc:sdk.node.graph-edges]

输入端口负责接收，输出端口负责发送。实时端口通过 `transport` 声明通信通道，并声明投递模式、准确注册的负载 `data_type`，以及包含 `owner`、`id`、`version` 的协议 `contract`。两端必须一致。若两端都声明 `data_class`，类别也必须一致。IsOS 仅在归属方支持实际路由时准入连接：使用[连接][doc:sdk.node.graph-edges]定义的通用 EI 发布能力或精确路由声明。仅负载名称相同不能保证投递。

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

`none` 与 `declaration` 必须成对出现。Apply 时 IsOS 检查来源和目标声明。EI 与 EOS 分别验证自己的归属方投影。运行时健康来自归属方进程状态，不来自端口。上表定义调用方可见的端口字段；维护验证器的贡献者可使用 [`contract/node/`][doc:contract.node] 下机器可读的定义。

对于硬件命令端口，所选部件将上游表示绑定到硬件表示。EOS 在 Dispatcher 准入时核对绑定和命令。支持的生产者、转换及 Stop 行为见[部件调度器][doc:nodes.eos.dispatcher.dispatcherparts-group]。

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

[English][doc:sdk.node.versioned-node-extensions:en] · [设置][doc:sdk.node.settings-and-selectors] · [软件包兼容性][doc:sdk.package.verified-package-admission]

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
    "required_owner_capabilities": [{"owner": "ei", "capability": "node-extensions-v1"}]
  },
  "node_contributions": {
    "node_types": [{"id": "ei.cognition.example.instruction@v0.2", "core": "ei", "layer": "cognition", "group": "example", "kind": "software", "description": "Configure an instruction", "lifecycle": "process", "capabilities": [], "settings": [{"name": "instruction", "data_type": "string", "description": "Instruction applied at the next run", "required": false, "default": "Inspect the scene"}], "inputs": [], "outputs": [], "extensions": [{"id": "isos.node.presentation", "version": "1", "kind": "presentation", "required": false, "config": {"settings": {"instruction": {"widget": "multiline", "placeholder": "Describe the inspection", "rows": 4}}}}, {"id": "isos.node.string_constraints", "version": "1", "kind": "validation", "required": true, "config": {"settings": {"instruction": {"min_length": 1, "max_length": 4096}}}}]}]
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

## Rust 节点诊断与恢复

Rust 节点可以保留注入的 `Runtime`，并调用 `runtime.log(NodeLogLevel::Info, "Source connected")`。所属进程绑定日志接收器，并为记录标注已准入的节点实例。SDK 对 UTF-8 消息脱敏并限制为 1024 字节。使用 Debug、Info、Warn 和 Error 记录运行信息。请省略密钥、原始载荷和命令内容。

绑定日志接收器后，SDK 宿主记录启动、构造及回调失败、输入恢复、Stop 已确认与未确认。模式或字节上限不符时会在进入节点回调前拒绝输入，节点的就绪状态保持不变。输入回调遇到意外错误时，默认关闭该实例的准入。对于可预期的瞬时故障，可以实现 `Node::recover_input`，确认节点可安全接受新输入后返回 true。失败的输入仍返回错误。SDK 不会自动重放原输入或已部分投递的输出。清理未确认时，运行代次继续保持围栏，并允许之后再次请求 Stop。

<a id="authoring"></a><a id="authoring--节点声明规则"></a><a id="doc-sdk-node-node-declaration-rules"></a>

## 节点声明规则

[English][doc:sdk.node.node-declaration-rules:en] · [配置形态][doc:sdk.node.node-profile-in-the-saved-graph] · [类型][doc:sdk.node.type]

编写图之前，先选择当前可执行的路径：

| 核心 | 支持的贡献实现 | 当前图限制 |
| --- | --- | --- |
| IsOS | `isos.ui.external.v1`、版本 `1`、`unix-socket-v1` 直属子进程；[请求/应答契约][doc:nodes.isos] | 声明的 UI 端口支持独立输入和读取；连接此节点的图边会被拒绝。 |
| EI | Linux `isos_node_v1` `.so` 或 `ei.owner.stage.v1` 外部工作进程；[EI 节点契约][doc:sdk.ei.worker.ei-activation-nodes] | 执行器交付仍须经过 EI 运行／路径检查与 EOS 准入。 |
| EOS | 软件节点使用 Linux `isos_node_v1` `.so`，服务绑定适配器使用 `isos_node_v2`；[EOS 贡献契约][doc:interfaces.server.eos.eos-package-node-contributions] | 完整的模拟机械臂演示链可与贡献的观测及软件节点沿已注册路线同时运行。跨软件包执行器命令会被拒绝；服务绑定的 v2 执行器需要声明的 Dispatcher 路由。v2 ABI 没有类型化软件输入回调。 |

通过归属方 SDK 声明载荷与端口，然后在[软件包发行版][doc:sdk.package.package-release-contract]中列出实现和支持的路由。图中选择该类型后，在归属方边界验证交付、无效输入、依赖故障以及 Stop。

[图 API][doc:interfaces.server.isos.graph-api-v1]定义修订准入；[注册表][doc:sdk.node.custom-node-registry-v023]定义软件包和所有者声明。创建、验证及运行命令见[节点首次使用指南][doc:isos.first-use]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [节点编写概览][doc:sdk.node]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：api/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [编写节点与软件包扩展](authoring_cn.md)
  - [节点端口连接](data-and-connections_cn.md)
  - [IsOS 共享基础](foundation_cn.md)
  - [共享 CPU 桥接基础设施](infra_cn.md)
  - [原生插件 C ABI](native_cn.md)
  - [Protobuf 包数据类型](protobuf_cn.md)
  - [节点注册表与检查](registry-and-inspection_cn.md)
  - [保存的节点实例](saved-instances_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contract.node]: <../../../contract/node/README_cn.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.isos.graph-api-v1]: <../server/isos_cn.md#doc-interfaces-server-isos-graph-api-v1>
[doc:isos.first-deployment]: <../../start_cn.md#doc-isos-first-deployment>
[doc:isos.first-use]: <../../start_cn.md>
[doc:nodes]: <../../specs/node_cn.md>
[doc:nodes.eos.dispatcher.dispatcherparts-group]: <../../specs/node/eos/dispatcher/parts_cn.md#doc-nodes-eos-dispatcher-dispatcherparts-group>
[doc:nodes.isos]: <../../specs/node/isos_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.worker.ei-activation-nodes]: <../../specs/core/ei/worker_cn.md#doc-sdk-ei-worker-ei-activation-nodes>
[doc:sdk.node]: <../node_cn.md>
[doc:sdk.node.custom-node-registry-v023]: <registry-and-inspection_cn.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.declaration:en]: <../../../docs/api/node/declaration.md>
[doc:sdk.node.graph-edges]: <data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-declaration-rules:en]: <../../../docs/api/node/declaration.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.node-ports]: <declaration_cn.md#doc-sdk-node-node-ports>
[doc:sdk.node.node-ports:en]: <../../../docs/api/node/declaration.md#doc-sdk-node-node-ports>
[doc:sdk.node.node-profile-in-the-saved-graph]: <../node_cn.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.saved-node-instance]: <saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <declaration_cn.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.settings-and-selectors:en]: <../../../docs/api/node/declaration.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.type]: <declaration_cn.md#doc-sdk-node-type>
[doc:sdk.node.type:en]: <../../../docs/api/node/declaration.md#doc-sdk-node-type>
[doc:sdk.node.versioned-node-extensions]: <declaration_cn.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.node.versioned-node-extensions:en]: <../../../docs/api/node/declaration.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.generic-package-resources]: <../package/contributions_cn.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.package-release-contract]: <../package/manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
