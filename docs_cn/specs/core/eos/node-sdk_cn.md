# EOS 节点与技能 SDK

源码名称与图身份的区别见[文档入口][doc:sdk.node.namespaces]。

EOS 当前提供 Rust crate 和 Linux 原生头文件，不提供供节点查询任意核心内部状态的通用 API。这些接口与 [HTTP 所有者和服务端路线][doc:interfaces.server.eos]以及[节点端口][doc:nodes.eos]分开。源码签名具有权威性；crate 版本用于源码兼容，与图及传输版本独立。

<a id="单文件节点-sdk"></a>

## 单文件节点 SDK

通过[节点编写](#start-with-one-file)在一个 Rust 文件中定义类型化设置、载荷、端口和软件行为。编译声明同时提供目录元数据和工厂；[运行时设计][doc:design.eos.sdk]说明发现、宿主限制和池组合。下列现有硬件、池和原生接口保持已验证边界。

| 库 / 接口 | 调用边界 | 限制及所有权 |
| --- | --- | --- |
| [`eos-node-sdk`](../../../../eos/lib/node/src/lib.rs) | 类型化声明、编译工厂、显式本地宿主/路由和原生软件导出 | [编写](#start-with-one-file)。池保持所有者注入资源；通用软件图宿主支持同步变换。 |
| [`aether-node-profile`](../../../../eos/core/profile/src/lib.rs) | `Profile`、节点注册表、精确数据描述符；`isolated`、`pool`、`scene_data`、`camera_flow` 模块 | 先解析及验证再构造运行时节点。目录注册不提供可执行路线。隔离处理器的[直接调用契约][doc:sdk.eos.library]位于 SDK。 |
| [`aether-system`](../../../../eos/core/system/src/lib.rs) | `providers`、`pool`、`io::control`、`profile`、`worker` | 所有者/运行时集成。私有控制有 I/O 及期限界限；执行器请求仍要求 Dispatcher 准入。内部 Rust 模块不是节点的远程服务。 |
| [`aether-node`](../../../../eos/node/node.rs) | 内置硬件、推理、池模块与原生 `api()` 表 | 回调生命周期为 create → start → input/health → stop → destroy。Stop 失败不能证明可安全卸载。 |
| [`aether-skill`](../../../../eos/lib/skill/src/lib.rs) | `Skill`、`Host`、`Descriptor`、`Completion`、`serve` | 受限可执行程序 SDK；`Host::call_primitive` 由代理处理，`Host::is_cancelled` 暴露取消状态，不提供适配器直接访问。 |
| [原生 v1 头文件](../../../../contract/node/isos_node_v1.h) / [v2 头文件](../../../../contract/node/isos_node.h) | 插件回调表与宿主回调 | v1 宿主提供 `emit` 和 `log`；v2 增加 Stop 证明处理。两者都不是通用 IsOS/EI/EOS 内省库。所有者验证 ABI 版本、表大小、回调及库摘要。 |

<a id="skills_rust_cn"></a><a id="skills_rust_cn--rust-技能可执行程序契约"></a><a id="rust-技能可执行程序契约"></a><a id="doc-sdk-eos-rust-skill-executable-contract"></a>

## Rust 技能可执行程序契约

EOS 在受限子进程中运行已选中的 Rust 技能可执行程序。作者实现 `aether_skill::Skill` trait，并在 `main` 中调用 `aether_skill::serve`。技能的 `Descriptor` 声明名称、SemVer 版本、说明、对象类型的参数和结果 JSON Schema、primitive 以及可重入性。一个可执行程序最多注册 256 个技能。名称使用小写字母、数字、`.`、`_` 和 `-`；分隔符后必须跟字母或数字。

编写接口见 [`eos/lib/skill/src/lib.rs`](../../../../eos/lib/skill/src/lib.rs)。`Skill::execute` 接收命令 ID、对象参数和 `Host`。`Host::call_primitive` 是唯一的执行器调用路径。返回值为一次 `Completion`，其结果是对象。`Host::is_cancelled` 表示 Stop 请求。EOS 在发布目录前验证描述符、Schema 和 primitive 声明，并在每次执行时验证参数和 broker 准入。

<a id="skills_rust_cn--图选择"></a><a id="图选择"></a>

### 图选择

EOS 进程节点可设置 `settings.skill_executables`，最多包含 16 个明确条目。每项包含 `package: {id, version}` 和以 `.skill` 结尾的相对路径 `executable`。IsOS 在 Apply 及 Run/Restart 前验证软件包、精确路径和摘要；它将 `isos/skill-selection.json` 写入选定 generation，并以 `EOS_SKILL_SELECTION_FILE` 向 EOS 传递路径。仅安装软件包不会启用技能。

选择文件包含整数 `schema_version: 1`、保存图的 SHA-256 `active_revision`，以及按软件包 ID、版本和可执行程序路径排序的 `executables` 数组。每项包含 `package_id`、`package_version`、绝对路径 `package_root` 和 `payload_root`、`receipt_sha256`、`release_sha256`、`payload_sha256`、相对路径 `executable` 和 `executable_sha256`。摘要均为小写十六进制 SHA-256。EOS 拒绝文件变化、路径逃逸、链接、非普通文件、不安全权限、不允许的 ELF 依赖和重复技能身份。它私有暂存已验证字节，并在发布目录前通过受限 worker 检查每个可执行程序。

运行时公布功能 `rust-skill-v1`。非空选择要求 IsOS 候选预检具备该功能。预检报告回显软件包身份、可执行程序路径、摘要和技能数量；SkillService 不暴露软件包代码路径或授权凭据。

<a id="skills_rust_cn--进程与协议"></a><a id="进程与协议"></a>

### 进程与协议

每次检查和执行都启动新的 `aether-runtime --skill-worker` 子进程。运行时只传递私有 `SOCK_SEQPACKET` socket 和暂存的可执行程序文件描述符。子进程清空环境、验证对端和描述符，设置资源限制、Landlock 和 seccomp，然后执行 Rust 程序。进程协议版本为 `2`，包含 `Inspect`、`Invoke`、`PrimitiveReply`、`Catalog`、`PrimitiveCall`、`Completion` 和 `Failure` 消息。消息有大小上限；大消息使用密封的内存文件。EOS 管理取消、有界回收、broker 授权和运行状态。

技能进程不能打开网络 socket 或创建其他进程。每个 primitive 请求均经过已准入描述符、图绑定、dispatcher 和期限检查。Stop 请求向进程发送信号；若进程未退出，EOS 会在限定时间内终止它。EOS 在终止选定的软件包服务子进程前停止已准入执行器。

<a id="skills_rust_cn--编写与验证"></a><a id="编写与验证"></a>

### 编写与验证

可运行的 [`echo` 示例](../../../../eos/lib/skill/examples/echo.rs)展示 trait 与完成结果。技能构建为 Linux 可执行程序，最终文件名以 `.skill` 结尾，并使用 Cargo 锁定构建。使用 Cargo 构建二进制文件，将其放入经 IsOS 验证的技能 release，并通过图选择精确路径。

执行 `cargo fmt --all -- --check`、`cargo test -p aether-skill` 和 `cargo test -p aether-runtime --features test-hooks --test rust_skill_worker --test rust_skill_catalog`。进程测试覆盖目录准入、变更 payload 拒绝、经 broker 的 primitive 调用、完成和子进程回收。

<a id="provider-configuration"></a><a id="本地配置"></a><a id="doc-sdk-eos-local-configuration"></a>

## 本地配置

启动 IsOS 工作台或 EOS 所有者前，将 `EOS_PROVIDERS_CONFIG` 设置为本地 JSON 文件的绝对路径。该文件不属于图或软件包载荷。真实端点及凭据保存在忽略的部署配置中。图节点选择稳定的 `provider_id`，不能提供 URL 或凭据。仅选择推理节点的图需要此配置。IsOS 在 Apply 时记录其路径及字节指纹；Run 发现变化后会拒绝，须重新 Apply。若配置文件环境变量改变，须重启已有所有者服务。

```json
{
  "providers": {
    "local": {
      "transport": "http",
      "endpoint": "http://127.0.0.1:18080/infer",
      "capabilities": ["vision.object_detection"],
      "bearer_token_env": "EOS_INFERENCE_TOKEN"
    }
  }
}
```

| 字段 | 类型／单位 | 含义与校验 | 缺省行为 |
| --- | --- | --- | --- |
| `providers` | object／— | 稳定提供方 ID 到连接配置的映射；本地配置有大小上限。 | 必需。 |
| `transport` | string／— | `http`；端点可使用 HTTP 或 HTTPS。其他传输明确拒绝。 | 必需。 |
| `endpoint` | URL／— | 私有规范 JSON 推理端点。禁用重定向及环境代理。 | 必需。 |
| `capabilities` | string array／— | 此端点提供的精确能力，必须包含所选节点的能力。 | 必需。 |
| `bearer_token_env` | string／环境变量名 | 执行时私下读取 bearer token；配置只保存变量名，值不进入图或诊断。 | 可选；不发送 Authorization 头。 |

Setup 校验选定提供方的身份与能力，不发送推理。Run 再次校验，通过私有 stdin 向工作进程传递不可变的已选配置。未选配置不能创建路线。服务器接收 HTTP POST，其 JSON body 是对应能力的规范请求，并返回规范 JSON 响应；服务器须实际执行推理，不能只回显成功信封。不同能力需要不同服务路由时，使用不同提供方 ID 和端点。客户端不自动转换任意厂商 API 方言。

[本地控制与启动协议][doc:interfaces.server.eos.startup-and-local-control-fields]。

<a id="readme_cn--契约源码目录"></a><a id="契约源码目录"></a><a id="doc-sdk-eos-contract-source-map"></a>

## 契约源码目录

`contract/proto/` 中的模式源码通过 `gateway.proto`、`skills.proto` 和 `workflow.proto` 定义 `island.eos.v1` gRPC 服务，通过 `capabilities.proto` 定义 `island.eos.v2` 面向智能体的能力及操作服务。`actions/`、`body/`、`world/`、`system/`、`robot/`、`perception/`、`workflow/` 和 `skills/` 文件夹保存领域消息；`options/` 保存共享标注，`external/` 保存 HTTP 路由标注和私有模型契约。项目导入路径相对于 `proto/`；各软件包声明自己的线协议版本。生成的公共 JSON Schema 位于 `contract/schemas/`，HTTP OpenAPI 位于 `contract/schemas/north-http.openapi.json`。[南向硬件边界][doc:nodes.eos.hardware]由 Rust 运行时负责，没有 protobuf 或 JSON Schema 源码：EOS 先准入所选适配器，Dispatcher 随后才释放已验证的命令。

<a id="contracts_cn"></a><a id="contracts_cn--eos-契约源码"></a><a id="eos-契约源码"></a>

## EOS 契约源码

> 历史契约：当前按钮到模拟机械臂图未实现此接口。当前数据及命令路径参见[机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]；设置、Run、Status 和 Stop 参见[所有者生命周期][doc:interfaces.server.eos.eos-owner-lifecycle]。

IsOS 在 `contract/proto/` 维护共享 EOS protobuf 与 JSON Schema 的权威源码。EOS 编译并据此校验，运行时仍负责硬件行为与 Dispatcher 准入。`gateway.proto`、`skills.proto` 与 `capabilities.proto` 定义当前 Rust 运行时使用的面向进程的服务消息。`robot/`、`perception/`、`skills/`、`actions/`、`body/` 和 `world/` 等领域目录定义载荷与校验注解。[Rust 技能可执行文件契约](#skills_rust_cn)定义独立的工作进程协议。

生成器在 `contract/schemas/` 下生成 JSON Schema 与清单。40 份 action／body／world JSON 和 `eos.manifest.json` 已从 Git 移除，属于忽略的 Build 产物；开发／EI 构建及源码产品打包在资源检查或复制前生成它们。安装包保留相同的逻辑资源路径。`install.sh --no-build` 只校验已准备的资源，不重新生成。共享 action、body 和 world 消息通过 Proto 声明字段、repeated 值及嵌套对象，`options/schema.proto` 提供结构化约束、默认值、可空规则和条件谓词，不再维护内嵌 JSON Schema 字符串或平行的手写运行时 Schema。Build 使用安装了已审核 `protobuf` 依赖和系统 `protoc` 的环境，或准备好的 EI `grpcio-tools` 环境运行 `ei/.venv/bin/python scripts/generate_eos_contracts.py`；`--check` 拒绝缺失、变化或多余的生成文件。[Proto payload 生命周期][doc:sdk.node.protobuf]统一说明 Build、Check、Apply、Run 及每次调用的职责。既有 EOS JSON 载体保留 JSON 整数及键缺失语义，不采用标准 Protobuf JSON 映射。共享兼容投影不会扩大 [Protobuf 数据类型契约][doc:sdk.node.protobuf]中有界软件包命令的支持范围。protobuf envelope 提供传输身份；选定的生成 schema 校验有界参数与结果。图节点类型 ID、进程线协议模式、源码包版本和外部软件包版本是独立身份。

<a id="contracts_cn--更新契约"></a><a id="更新契约"></a>

### 更新契约

共享 action、body 和 world payload 只修改所属 `.proto` 类型与结构化规则，重新生成派生产物，并同步更新所属接口页及英文镜像。按[共享契约验证][doc:contracts.unified-contract-validation]复核 Schema 身份，更新锁及编译摘要；仅在规范化 Schema 不变时保留原身份。运行：

```sh
ei/.venv/bin/python scripts/generate_eos_contracts.py --output contract/schemas
ei/.venv/bin/python scripts/generate_eos_contracts.py --output contract/schemas --check
cargo test --workspace
python3 scripts/check_doc_links.py --all
```

**投影验证：** `ei/.venv/bin/python -m pytest -q tests/eos/test_proto_schema_projection.py` 覆盖类型字段传播、确定性生成、非法声明、条件校验、显式 null 和精确整数边界；`ei/.venv/bin/python tests/eos/test_generate_eos_contracts.py` 覆盖缺失、被修改和多余生成物的检测。这些测试只执行 Build，不访问设备。

**构建产物验证：** `ei/.venv/bin/python -m pytest -q tests/eos/test_generated_schema_build.py` 覆盖没有生成 JSON 的检出、显式 Build、无需编译器的已安装资源加载，以及生成物缺失、被修改或本地重写清单时的源码打包拒绝。`--no-build` 将已准备的 EOS 清单与 `contract/manifest.lock.json` 比较，不依赖 Protobuf 或编译器。

检查生成差异；公开契约变更应加入请求、成功、拒绝和故障夹具。传输边界以下的硬件样本与命令保持类型化 Rust 值。

[本地控制与启动协议][doc:interfaces.server.eos.runtime-service-invocation]。

<a id="native-worker"></a><a id="原生回调与工作进程接口"></a><a id="doc-sdk-eos-native-callbacks-and-worker-interface"></a>

## 原生回调与工作进程接口

Linux [v2 ABI](../../../../contract/node/isos_node.h) 将 `observe`、`command` 与 `stop` 分开，并通过宿主回调要求有界、带运行围栏的停止证明。创建 JSON 含 `run_id`、`revision` 和选定实例；服务实例选择 v2，其私有 `adapter.settings.socket_path` 注入该实例。EOS 所有者校验声明的命令端口及载荷，持久预留命令 ID，然后使用私有运行令牌转发至工作进程。重复 ID 仅在节点、端口和载荷相同的情况下返回已记录结果；不确定的交付会阻止后续命令。Stop 先关闭准入，再调用每个 v2 Stop 回调。仅当证明重复运行 ID 和修订版且 `outcome:"stopped"` 时，Stop 才成功。旧软件包版本继续使用 v1 ABI。macOS 和 Windows 加载器为后续工作。

硬件命令输入声明 `contract:{"owner":"isos","id":"<data_type>","version":"1.0"}` 且 `id` 与注册数据类型完全相同时，原生适配器的命令回调接收未经改写的已校验类型化载荷。适配器负责转换为后端服务的表示。EOS 在放行前继续检查载荷、设备轴与模式、运动限制、运行身份和 Dispatcher 部件绑定。旧端口契约保留其固定版本适配器所需的所有者转换。该选择依据注册输入契约，与软件包身份或版本无关。

`aether-runtime --probe-adapter <绝对 .so 路径>` 报告实际找到的 ABI；同时存在两个符号时优先报告 `isos_node_v2`。

原生 ABI 由 [isos_node_v1.h](../../../../contract/node/isos_node_v1.h) 定义。原生工作进程依次调用 create、start、input、health、stop 和 destroy，使用运行 ID 与图修订版约束输入，并在卸载前要求成功的 Stop。原生图工作进程最多载入 64 个贡献的软件节点实例，沿已注册的进程内边传递 `{port,payload}` 输出；每次输入最多触发 256 次传递。它在交付前根据已校验的输出声明检查每个输出端口和类型化载荷。

服务绑定的原生执行器通过该运行的 Dispatcher；未绑定的执行器会被拒绝。演示关节位置技能载入与可执行文件同目录的 `libaether_runtime.so`；所有者将其准备好的命令交给选定 Dispatcher 准入，再由模拟机械臂工作进程向硬件适配器放行。完整演示链可以在同一所有者下与原生节点同时运行。EOS 拒绝不兼容的回调表或内容已变化的库。

对于经 Dispatcher 准入的 v2 执行器 `op:"command"`，工作进程只接受目标节点发出的一个私有 `{port:"command_result",payload:{accepted:<布尔值>,...}}`，并连同该精确节点路径返回给所有者。此结果无需图输出声明，也绝不沿图连线转发。缺失、重复、端口错误或 `accepted` 非布尔值会使命令应答无效。`command_result` 是保留端口：图输出声明和使用该端口的连线均被拒绝，普通图输入或观测也不能发出它。

Dispatcher 将 `accepted:true` 且 `status` 缺省或为 `"succeeded"` 的有效应答归为 `completed`。若 `status:"failed"` 且 `error.code` 为 `invalid_command`、`invalid_movement`、`invalid_pose`、`out_of_range` 或 `unreachable`，则归为 `rejected`。释放后的其他响应或应答丢失通常归为 `unknown`，并阻止该 Dispatcher 继续准入运动。已知的内置 mock 错误走独立的拒绝路径。调用方读取 Dispatcher 的[命令回执][doc:types.hardware.command-receipt]或归属方 API 响应。

所有者向原生工作进程提供私有的、已验证的 `output_types` 列表，其中每项为 `{node,port,data_type}`，并提供被引用的贡献数据类型的完整 `data_types` 描述符。在将输出加入本地连线队列或返回之前，工作进程要求输出端口与声明精确匹配，并按该数据类型的大小上限和 schema 校验载荷。无效输出会使本次输入失败，下游节点不会被调用。

Rust `eos-node-sdk` crate 允许在一个编写文件中定义节点的类型化设置、载荷、端口和行为。同一编译声明提供目录元数据和运行时工厂。通用框架位于 `eos/lib/node/`；内置节点声明及专属算法位于 `eos/node/<layer>/<group>/<node>.rs`。Cargo crate 名称和可执行文件名称保持现有安装兼容。

<a id="从单文件开始"></a><a id="start-with-one-file"></a><a id="doc-sdk-eos-start-with-one-file"></a>

## 从单文件开始

完整的[单文件示例](../../../../eos/lib/node/examples/single_file.rs) 使用 `settings!`、`payload!` 一次定义设置和数值载荷，实现 `Node`，并导出原生 v1 适配器。从仓库根目录运行：

```sh
cargo run -p eos-node-sdk --example single_file
cargo run -p eos-node-sdk --example single_file -- inspect
mkdir -p data/test/eos-sdk
cargo run -p eos-node-sdk --example single_file -- export data/test/eos-sdk/inventory
cargo build -p eos-node-sdk --example single_file_native
cargo run -p eos-node-sdk --example single_file -- export-native target/debug/examples/libsingle_file_native.so data/test/eos-sdk/package
```

本地执行输出缩放后的样本。`inspect` 输出编译清单，不构造节点或打开运行时资源。导出要求新的目标目录，不覆盖现有文件，也不写入规范契约。普通导出包含供审查的元数据；原生导出还暂存共享库、摘要和 EOS 兼容的 `node-types.json` sidecar。示例固定使用包 `example/sdk`、版本 `0.2.3`；独立包选择自己的身份。

SDK 清单和 sidecar 都不是 IsOS 发布清单。按照[包契约][doc:sdk.package] 补充源码来源和主机资产元数据，再[链接或安装][doc:packages] 已验证发布，选择图中精确版本，验证、Apply、Run，并检查 Stop。安装不创建图实例。所有者为声明 `eos_sdk_sync_v1` 的软件端点生成精确兼容的本地事件路由，要求载荷 ID、协议契约、载体和数据类别一致。跨所有者路由仍须声明明确且受支持的桥接能力；生成端口本身不会授权跨所有者连接。

<a id="声明设置载荷和行为"></a>

## 声明设置、载荷和行为

`Node::metadata()` 提供身份和实现选择；`Node::declare(&mut Setup)` 声明静态端口及可选池需求，不得获取资源。`CompiledNode::compile::<N>()` 同时编译设置、数据类型和工厂。`Node::create` 接收已准入设置与 `Runtime`；`start` 打开资源，`input` 处理已准入端口及载荷，`stop` 释放资源。节点可通过 Serde 将载荷解码为声明的 Rust 类型。设置和载荷验证在应用回调之前执行。

使用 `runtime.log(NodeLogLevel::Info, "Scale is ready to accept numeric samples")` 记录开发者诊断。受管理的 EOS 通过原生宿主回调接收导出的 SDK 节点消息，并附上已准入的实例身份。请提供简明的运行上下文，消息中应省略载荷、凭据和完整配置。

`settings!`、`payload!` 从字段生成严格的 Serde 模型和封闭 JSON 对象 schema。其他受支持结构可显式实现 `Settings::schema()` 或 `Payload::datatype()`。设置必须能由当前 EOS 目录表示；不支持的约束会被拒绝，不会在导出时悄然丢失。载荷拥有精确的版本化身份和编码字节上限。`Setup::input::<P>`、`output::<P>` 从载荷派生匹配的事件端口。默认协议契约使用所有者 `eos`、完整载荷 ID 及版本；端口名称不同不改变载荷契约。

现有契约（如池观测输出）可通过 `Setup::input_with::<P>`、`output_with::<P>` 及 `PortOptions` 设置传输、数据类别、必需标志、基数和可选的精确 `PortContract`。`bridge_input`、`bridge_output` 声明 Unix socket 端口。这些声明描述兼容性，连接与资源仍由所有者准入。

包内数据类型使用 `Datatype::local`；规范引用通过 `Datatype::from_shared_descriptor` 接收完整已准入描述符，或用 `read_shared` 读取受信任描述符文件。schema 文档本身不是描述符。注册表将规范引用与精确清单比较，拒绝替换、冲突的本地定义和重复节点身份。共享公开身份仍遵循根目录 [contract/][doc:contracts] 治理；SDK 不在执行时发布新的规范类型。

<a id="内置发现"></a>

## 内置发现

节点构建脚本按确定顺序发现 `eos/node/<layer>/<group>/<node>.rs` 下的受信任源码。公开 `compiled()` 函数返回编译 SDK 节点；现有专用所有者/适配器声明使用 `declaration()` 和节点自有的宿主要求。收集器检查身份、放置与源码路径一致，不在运行时扫描任意包目录。新增普通 SDK 节点无需另一份目录元组或中央构造分支。内置入口通过 `CompiledNode::compile::<N>()` 返回 `Result<CompiledNode>`；独立 CLI 与 `export_native_v1!` 符号导出保留在独立原生库，不放入内置所有者模块。

层复用使用 `<layer>/<layer>.rs`，组复用使用 `<group>/<group>.rs`，节点辅助文件使用 `<node>_<module>.rs`。模块连接及注册集合属于生成构建产物，不应手改。仅直接调用的定义在所有者生命周期和路由通过资格验证前仍不允许图执行。目录存在不证明就绪。

<a id="本地路由与所有者宿主"></a>

## 本地路由与所有者宿主

显式本地 `Router` 提供有界 FIFO 收件队列，每个目标由所有已连接生产者共享，并按顺序广播。数量、字节、发布期限和 Stop 取消限制准入；每个目标拥有自己的值。部分广播不回滚或自动重试。`Host` 由调用者串行驱动，显式执行 `start`、`input`、`ready` 和 `stop`。schema 拒绝不会使健康宿主失去就绪；应用回调失败会关闭准入。Stop 在清理前关闭发布和池访问，清理失败保留未确认状态以供重试。生命周期钩子同步执行，必须配合关闭。

EOS 所有者适配器支持同步软件变换，发布值经过现有工作进程的验证投递路径。启动阶段发布会被拒绝，不声明 EI 的 `publication_router_v1` 图 FIFO 能力。原生 v1 适配器支持有界同步 JSON 软件节点，拒绝执行器种类和声明的所有者池依赖，并只在活动所有者回调内发布。现有 EOS 媒体、推理及源宿主保留已验证的调度与传输行为。

<a id="池与硬件权限"></a>

## 池与硬件权限

池继续作为 EOS 运行域内的数据资源。`Setup::pool` 声明具名需求，本地组合宿主通过 `Runtime::with_pool` 绑定匹配能力，节点通过 `Runtime::pool` 获得类型化句柄。组合所有者必须验证实际资源身份、访问权、预算和代次。SDK 不分配第二套池，不制造租约，也不因载荷引用而授予权限。

通用图 SDK/原生 v1 宿主拒绝尚未实现的池依赖绑定。现有硬件源、池 writer/export、推理资源消费者和 ABI3 媒体继续遵循[池契约][doc:sdk.eos.pools]：broker 配额、不可变样本、latest/newer/history 规则、复制/借用授权及 Stop 记账保留在 Core。普通节点队列不替代保留池。执行器命令始终经过 Dispatcher；SDK 和直接库调用都不授予绕过执行器准入的权限。

<a id="ei-与-eos-的编写形式"></a>
**EI 与 EOS 的编写形式：**

与 [EI SDK][doc:sdk.ei.authoring.ei-and-eos-authoring-shape] 一样，普通 EOS SDK 节点在一个叶子文件中保留设置、载荷、端口与行为。在 `eos/node/<layer>/<group>/<node>.rs` 添加 `pub fn compiled() -> Result<CompiledNode>`；即使新增层或组，发现过程也会生成模块连接，因此无需第二份目录或中央构造分支。辅助文件可选。公开复用类型还需遵循根目录 `contract/` 治理。专用硬件、池与推理宿主保留显式所有者绑定和准入，其声明不作为普通软件变换的模板。

共同声明形式不代表调度完全相同。EI 支持图 FIFO 准入、定时器与协作任务。EOS 所有者 SDK 回调目前使用同步原生投递，其显式本地 FIFO 路由器属于独立的组合宿主 API。端口仍需使用受支持载体及已准入路由，执行器命令继续经过 Dispatcher 准入。

[IsOS SDK][doc:sdk.isos] 通过所属所有者门面复用 `crates/node-sdk/` 的相同 Rust 基础设施。其软件包宿主实现独立外部工作进程输入／读取，不继承 EOS 原生图路由。

`Runtime::instance()` 返回归属方分配的实例身份，节点可据此校验自身绑定，无需接受调用者提供的身份。

<a id="延迟-dispatcher-能力"></a>

## 延迟 Dispatcher 能力

可执行 SDK 软件在声明回执输出后可调用 `setup.dispatcher("receipt")`。只有编译后的能力声明和 owner 已准入授权同时存在时，EOS host 才绑定 `Runtime::with_dispatcher`。对于内置 Dispatcher 图节点，授权指向节点自身；独立合格的 SDK 消费者则需要图中 `dispatcher` 设置指向已准入的本地 Dispatcher。`Runtime::dispatch(intent)` 在同步输入回调期间排入一个有界意图；成功返回 `()` 仅代表排入准入流程，实际结果在 owner 完成准入后通过声明的回执输出发布。包元数据或匹配的端口类型不授予此能力。

worker 先向 owner 返回意图，再执行准入，避免回调同步调用正在等待自身的 owner。完整的单意图批次在执行前检查；现有命令与 Stop 准入保持权威，失败不会自动重放。Runtime Stop 阻止后续能力调用。[Dispatcher 图节点][doc:nodes.eos.dispatcher] 是内置 SDK 示例：`request` 图输入到达后使用此内部准入挂钩，`receipt` 输出承载实际结果。[命令入口][doc:nodes.eos.interface.eosinterfaceingresscommandv02] 仅通过 EI/EOS 边界及进程内图边转发类型化命令数据，不调用此能力。此能力不代表图 host 已支持通用 SDK pool 能力：硬件状态与相机生产者仍使用现有 [pool ingest][doc:nodes.eos.pool] host。

<a id="node_contributions_cn--已验证的节点类型侧文件"></a><a id="已验证的节点类型侧文件"></a>

### 已验证的节点类型侧文件

IsOS 通过可重复的 `--node-types <absolute-path>` 参数把已验证的侧文件传给 `aether-profile` 和 `aether-server`；持久化 EOS 所有者在设置和 Run 时从已验证的软件包引用重新载入所选侧文件。工作进程只接收所选库路径。每个侧文件最多 1 MiB。EOS 先载入安全声明，再载入对应类型；重复或格式错误的定义会被拒绝，并使用内置类型与贡献类型的合并注册表校验图。枚举值使用 `snake_case`，未知字段解析失败。

以下侧文件形状演示一个通用 EOS 软件包；完整类型模式见下文。

```json
{
  "package": {
    "id": "vendor/camera-driver",
    "version": "1.2.3"
  },
  "safety_adapters": [],
  "data_types": [],
  "libraries": [{"path": "lib/camera.so", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}],
  "adapter_families": [],
  "node_types": [{"id": "eos.hardware.camera.driver@v0.2", "core": "eos", "layer": "hardware", "group": "camera", "kind": "camera", "lifecycle": "adapter", "description": "Vendor camera driver", "capabilities": [], "settings": [], "inputs": [], "outputs": [], "implementation": {"kind": "native_plugin", "abi": "isos_node_v1", "library": "lib/camera.so"}}]
}
```

`package` 是精确的 `{id, version}` 引用。ID 由 `/` 分隔的两个有效地址段组成；版本包含三个非空数字部分。贡献类型的实例必须将相同值写入 `node.package`；内置节点省略该字段。注册检查声明的停止能力，但 EOS 只有在类型和软件包对应的适配器及停止实现已编译进运行时时才准入物理执行器。

`node_types` 是[硬件契约][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]中的 `NodeType` 定义数组；`safety_adapters` 是 `SafetyAdapterType` 数组。Rust 与 JSON 字段相同。`core`、`layer` 和 `group` 是必填的位置段；图不能从 group 推断硬件种类。`kind` 值为 `camera`、`base`、`manipulator`、`gripper`、`torso`、`gimbal` 和 `software`；生命周期值为 `internal`、`process` 和 `adapter`。IsOS 软件包节点集使用这些类型 ID 和符号图引用；已应用图只包含具体路径。

可选的 `data_types` 是 `DataTypeDescriptor` 数组。每项包含 `id`（字符串，唯一且带版本，例如 `vendor.camera.depth@v0.2`）、`version`（字符串，`0.2`，与 ID 后缀一致）、`purpose`（非空用途说明字符串）、`media_type`（非空 MIME 字符串）、`codec`（非空运行时编解码器 ID）、`schema`（描述逻辑字段的 JSON 对象，使用 `description`、`x-unit` 和 JSON Schema 校验关键字）、`max_payload_bytes`（正整数，字节）。内置 ID 继续使用 snake case，例如 `camera_frame` 和 `vision_frame`。贡献端口引用的数据类型必须拥有已编译进 EOS 的编解码器。内置编解码器 ID 为 `json_v1` 和 `vision_frame_jpeg_v1`。`aether-profile catalog` 和配置服务器的 `GET /api/eos/v2/data-types` 暴露合并目录。

连线的来源与输入必须使用完全相同的已注册 `data_type` ID。schema 的 `x-unit` 注释描述该类型中载荷字段的单位，用于显示和类型内部的校验；不同类型 ID 即使单位相同也不能互换。图连线不做隐式单位转换。贡献描述符不能以不同单位重定义已注册 ID；重复 ID 在注册时拒绝。IsOS 拥有指向具体连线的 Apply 诊断；EOS 拥有启动后的实时健康。[硬件连线契约][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]规定来源 QoS、路由分类、传输和安全限制。软件包贡献端口不能仅通过设置 `data_class: "command"` 或匹配内置运动类型取得命令路径：硬件命令输入只接受选定 Dispatcher 的输出，且必须精确匹配绑定的硬件节点、输入及具名部件端口。

可选的 `adapter_families` 数组声明适配器族。每项必填 `id`（有效族名段）、`device_kinds`（非空的 `camera`、`base`、`manipulator`、`gripper`、`torso` 或 `gimbal` 列表）、`transport`（`in_process`、`unix_socket`、`websocket` 或 `ros2`）和 `description`（非空说明）。可选 `settings_schema` 为 JSON 对象；可选 `supported_primitives` 是已注册 `<名称>@<版本>` 字符串数组。侧文件外层的 `package` 提供精确来源。软件包作者不能设置 `compiled`；EOS 根据实际已编译的工厂计算该字段，并在目录中暴露 `compiled` 与 `reason`。通用硬件实例把软件包引用写在 `node.adapter.package`，与内置节点类型独立。

每个输入或输出端口必填 `name`（图内名称字符串）、`data_type`（已注册 ID 字符串）和 `required`（布尔值）。可选 `description` 说明用途；`frequency_hz` 是正且有限的赫兹数；`transport` 可为 `in_process`、`unix_socket`、`websocket` 或 `ros2`；`data_class` 可为 `image`、`observation`、`command`、`event`、`state` 或 `opaque`；`cardinality` 可为 `one` 或 `many`（默认为 `one`）。连线校验使用基数、传输和数据类别；相机软件包作者可以在相机帧输出端口声明官方频率。原生 Vision 采集优先使用节点声明的 `settings.capture_frequency_hz` 值或注册默认值；没有此设置声明的节点类型使用旧的 `node.adapter.settings.frequency_hz`，范围为 `(0, 1000]` Hz。官方输出频率本身不会调度采集。省略时，EOS 继续传递样本，直到后续节点声明官方频率才进行比较；EOS 不从仅表示上限的 `observation.max_rate_hz` 推断该频率。对于输出端口，可选 `frequency_hz` 是注册的官方频率，供安全和诊断使用，并非交付上限；处理节点即使改变了输入频率，也独立声明自己的输出频率。图节点输入可用 `{"sources": <来源对象或数组>, "desired_rate_hz": {"min": <Hz>, "max": <Hz>}}` 代替旧的直接来源对象或数组。期望范围的两个边界均可省略；提供时必须是有限正数，且 `min <= max`。最小值表示偏好，不能生成来源帧；IsOS 根据 `max` 推导连线交付上限。省略边界不增加限速。每个 `@v0.2` 类型的端口都声明传输与数据类别。运行时数据身份由精确的已注册 `data_type` ID 决定。JPEG 编解码和只读传输见 [Vision 接口][doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]。

<a id="node_contributions_cn--类型化数据身份"></a><a id="类型化数据身份"></a>

### 类型化数据身份

EOS 可用 `NodeDataEnvelope<T>` 包装进程内硬件值。信封包含 `source_node`（规范图路径）、`port`（已注册输出名）、`data_type`（`PortDataType`）、`contract_version`（`2.0.0`）和类型化的 `payload`。当输出端口声明的类型与 `T::DATA_TYPE` 不一致时，`NodeDataEnvelope::output` 拒绝该值。信封用于按 IsOS 图识别数据，不授予命令准入，也不建立第二条执行器路径。

`TypedDataHub` 将这类信封发布到已注册输出键。`subscribe<T>` 校验节点输出端口并返回类型化游标；`poll_latest` 只返回更新的值。每个输出仅保留一个值，慢速订阅者跳过中间值，不会累积队列。丢弃游标即断开该读取者。已编译的 `DataTransformer<Input, Output>` 声明编解码器 ID 并接收类型化选项；`CameraJpegTransformer` 使用 `vision_frame_jpeg_v1` 将 `camera_frame` 转成 `vision_frame`。

无效侧文件 JSON、重复类型 ID、缺少安全适配器、软件包不匹配、未知类型、位置不匹配和不兼容的端口边都在运行时构造前校验失败。缺少已编译的执行器实现在 EOS socket 绑定前导致适配器构造失败。

<a id="node_contributions_cn--类型描述"></a><a id="类型描述"></a>

### 类型描述

新贡献的 `@v0.2` 节点类型必须包含非空字符串 `description`，解释节点功能、输入、输出及操作员可见效果；EOS 目录显示它。内置类型同样拥有该字段。新类型描述为空、类型 ID 重复、软件包固定版本不匹配或编解码器不支持时，在 Apply 前拒绝注册。外层 `package` 和适配器族 `description` 保持既有含义。

<a id="node_contributions_cn--目标设置选择器"></a><a id="目标设置选择器"></a>

### 目标设置选择器

`Setting.selector` 是新类型定义中的可选 JSON 对象，说明 IsOS 从何处取得选项，不包含可执行代码或任意文件路径。现有 `name`、`data_type`、`required`、`description`、`unit`、边界和静态选项规则见[硬件契约][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]。

| 字段 | JSON 类型与单位 | 用途、默认值、校验与兼容性 |
| --- | --- | --- |
| `provider` | 字符串枚举，— | 有 `selector` 时必填：`package`、`registry` 或 `graph`；没有选择器时使用普通编辑器。 |
| `resource` | 非空字符串 ID，— | 必填选项族，例如 `scene`、`device`、`adapter_family` 或 `node`；只能由选定 provider 解析。未知族拒绝注册。 |
| `package_from` | 可选字符串枚举，— | `provider=package` 时必填：`node.package` 或 `node.adapter.package`；其他 provider 禁用。它选择图草稿中的精确已验证固定版本。 |

```json
{
  "name": "scene",
  "data_type": "string",
  "required": true,
  "description": "Verified package resource ID",
  "selector": {
    "provider": "package",
    "resource": "scene",
    "package_from": "node.package"
  }
}
```

<a id="node_contributions_cn--结构化设置元数据"></a><a id="结构化设置元数据"></a>

### 结构化设置元数据

已注册的 `object_array` 设置声明 `items_schema` 和条目数量边界。注册表校验结构与大小；IsOS 校验软件包固定版本和可执行文件路径。EOS 进程节点的 `settings.skill_executables` 选择经验证的 Rust `.skill` 文件。每项指定精确软件包和相对可执行文件。[Rust 技能契约](#skills_rust_cn)规定选择交接与工作进程边界。

**Proto 命令载体：** 新包命令可以显式选择 [IsOS 1.1 硬件命令注册][doc:sdk.eos.hardware.protobuf-commands]，使用生成的有界描述符，原样保留所选载荷，不增加动作名映射。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [硬件资源与命令准入][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/core/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 硬件适配器](adapters_cn.md)
  - [命令准入与分派](dispatcher_cn.md)
  - [网关传输与请求隔离](gateway_cn.md)
  - [硬件工作进程的就绪与关闭](hardware-runtime_cn.md)
  - [硬件适配器选择与采样](hardware_cn.md)
  - [EOS 直接调用节点库](library_cn.md)
  - [硬件节点发现与构造](node-host_cn.md)
  - [EOS 池资源与导出节点](pool-sdk_cn.md)
  - [观测存储、租约与新鲜度](pools_cn.md)
  - [推理请求与取消](providers_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <../../../contract_cn.md>
[doc:contracts.unified-contract-validation]: <../../../contract_cn.md#doc-contracts-unified-contract-validation>
[doc:design.eos]: <../eos_cn.md>
[doc:design.eos.sdk]: <node-host_cn.md>
[doc:interfaces.server.eos]: <../../../api/server/eos_cn.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-owner-lifecycle]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.runtime-service-invocation]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-runtime-service-invocation>
[doc:interfaces.server.eos.startup-and-local-control-fields]: <../../../api/server/eos_cn.md#doc-interfaces-server-eos-startup-and-local-control-fields>
[doc:nodes.eos]: <../../node/eos_cn.md>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher_cn.md>
[doc:nodes.eos.hardware]: <../../node/eos/hardware_cn.md>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../node/eos/hardware/mock_cn.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]: <../../node/eos/interface/egress_cn.md#doc-nodes-eos-interface-eosinterfaceegresscameraflowv02>
[doc:nodes.eos.interface.eosinterfaceingresscommandv02]: <../../node/eos/interface/ingress_cn.md#doc-nodes-eos-interface-eosinterfaceingresscommandv02>
[doc:nodes.eos.pool]: <../../node/eos/pool_cn.md>
[doc:packages]: <../../../start/cli/packages_cn.md>
[doc:project]: <../../../../README_cn.md>
[doc:sdk.ei.authoring.ei-and-eos-authoring-shape]: <../ei/node-sdk_cn.md#doc-sdk-ei-authoring-ei-and-eos-authoring-shape>
[doc:sdk.eos.hardware.protobuf-commands]: <adapters_cn.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.eos.library]: <library_cn.md>
[doc:sdk.eos.pools]: <pool-sdk_cn.md>
[doc:sdk.isos]: <../isos/node-sdk_cn.md>
[doc:sdk.node.namespaces]: <../../../api/node/declaration_cn.md#doc-sdk-node-namespaces>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf_cn.md>
[doc:sdk.package]: <../../../api/package_cn.md>
[doc:types.hardware.command-receipt]: <../../../api/type/hardware_cn.md#doc-types-hardware-command-receipt>
<!-- doc-links:end -->
