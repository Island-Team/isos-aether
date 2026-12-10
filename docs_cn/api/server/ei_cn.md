# EI 服务接口

EI 通过 Unix socket 提供私有 owner HTTP。旧独立 Agent 北向 WebSocket 监听器已退役；Agent 操作使用 IsOS 图输入与节点检查。owner 访问由本地文件权限控制。

<a id="接口模块"></a><a id="runtime_cn"></a><a id="runtime_cn--北向-websocket-api"></a><a id="doc-interfaces-server-ei-northbound-websocket-api"></a><a id="runtime_cn--路由"></a><a id="runtime_cn--stream-行为"></a><a id="runtime_cn--backend-状态"></a><a id="runtime_cn--primitive-catalog"></a><a id="runtime_cn--native-skill"></a><a id="runtime_cn--operator-primitive-调用"></a><a id="runtime_cn--hearingmission-与-perception"></a><a id="runtime_cn--mission-command"></a><a id="events_cn"></a><a id="events_cn--ei-本地诊断"></a><a id="doc-interfaces-server-ei-ei-local-diagnostics"></a>

## EI 本地诊断

[English][doc:interfaces.server.ei.ei-local-diagnostics:en] · [日志设计][doc:design.ei.runtime.runtime] · [首次使用][doc:isos.first-use]

EI 在[共享启动策略][doc:design.isos.logger]选定的具体目录写入 `ei.log` 和 `ei.jsonl`。独立工具追加到已解析的共享日志根目录；`ISOS_LOG_DIR` 显式选择绝对私有目录。IsOS 通过私有 owner `/v1/logs` 接口收集有界运行状态记录；生命周期和健康回复保持独立。

每条记录包含 `timestamp`（RFC 3339 UTC）、`level`（`debug`、`info`、`warn` 或 `error`）、`source`、`event_code` 与 `message`。节点来源格式为 `<core>.<layer>.<group>.<node>@aether-v0.2.3`；系统代码使用点分文件路径，例如 `ei.owner_service.py@aether-v0.2.3`。可选字段包括 `run_id`、`correlation_id` 及有界且已清理的 `fields`。JSONL 记录自身不含显示前缀。EI 在写入前清理秘密、URL、提示、媒体及原始负载。

所有者在同一文件中记录工作进程启动、意外退出及 Stop。日志记录只是诊断证据，不是命令，也不能证明物理执行成功。日志写入失败不会改变所有者生命周期回复。

<a id="setup_cn--持久化所有者控制套接字"></a><a id="doc-interfaces-server-ei-persistent-owner-control-socket"></a>

### 持久化所有者控制套接字

实现归属为：`core/system/owner_service.py` 管理生命周期／状态，`owner_logs.py` 管理诊断，`owner_bridge.py` 管理独立数据监听器，`owner_transport.py` 管理私有 Unix HTTP 调用。激活／结果策略位于 `node/bridge/input/trigger_owner.py`，通过所有者状态及回调调用。这些源码边界保留下文线格式路由、诊断来源身份、运行围栏及 Stop 语义。

`options` 返回空的 `setting_options` 列表，因为目前节点设置是静态的。`validate` 和 `render` 验证 EI 激活节点声明与解析后的端点输入。

`ei-config owner --socket <绝对路径>` 在 Unix 套接字上运行持久的 EI 所有者服务。套接字文件权限为 `0600`，父目录必须预先存在。`GET /v1/health` 不需要运行请求体，返回 `schema_version:1`、`core:"ei"`、`setup_schema_version:3`、工作进程状态 `idle`、`running`、`degraded` 或 `exited`，以及可为 null 的 `run_id` 和 `revision`。空闲时两个身份字段均为 null；选定运行后，即使工作进程退出，仍保留精确的有界 ASCII 运行 ID 和已应用图的小写 64 位十六进制修订。IsOS 先读取这一简短状态快照，再请求目录或其他内部配置。只有所选身份与保留的运行回执匹配，IsOS 才重新附着；不匹配属于冲突，且 Health 本身并非 Stop 证明。`POST /v1/identity`、`/v1/catalog`、`/v1/options`、`/v1/validate` 和 `/v1/render` 使用 JSON 信封：`schema_version:1`、`core:"ei"`，且 `op` 与路径一致。其他字段沿用上述设置交换，响应仍使用设置 schema 版本 3。请求、头部和响应的上限分别为 1 MiB、8 KiB 和 4 MiB。最多并发处理八个 HTTP 连接；未完成请求不占用生命周期锁，运行状态变更仍串行执行。读取请求、等待该锁及写入响应共用十秒传输期限。期限到达后关闭连接；已经准入的操作不会因此取消或重放。关闭服务时先唤醒未完成读取，再等待处理线程退出。私有 HTTP 客户端要求一个有效的 `Content-Length`，拒绝重复头部和 `Transfer-Encoding`，读取精确的有界响应体后立即完成，无需等待 EOF。配置的超时覆盖连接、写入及响应读取的全过程。

[共用归属方契约][doc:interfaces.server.isos.owner-session]定义会话隔离、设置身份与启动清单。

`GET /v1/logs?after=<十进制字节偏移>` 使用同一个私有套接字。响应为 `{schema_version:1,core:"ei",next_cursor,entries}`；`entries` 包含原始本地 `ei.jsonl` 记录，`next_cursor` 是非负源字节偏移。每次最多读取 64 KiB，游标仅越过完整且以换行结尾的记录。文件不存在时返回游标为 `0` 的空页；偏移超过文件长度时从 `0` 重新开始。无效偏移返回 HTTP 400 `invalid_log_cursor`；文件读取失败返回 HTTP 503 `owner_logs_unavailable`。页面包含全部警告、错误，以及选定的所有者和健康工作进程概况信息，不包含常规低层信息。IsOS 保存有界且持久的副本，供后来连接的工作台读取，并在重新附着后从此所有者游标继续读取。日志是诊断数据，不能作为工作进程健康或 Stop 证明。

生产环境的 `POST /v1/run` 接受传输版本 1 的信封，包含 `core:"ei"`、`op:"run"`、有界 `run_id`、小写 64 位十六进制 `revision`、所有者投影后的 `graph`、`endpoints`、已验证的 `packages`，以及 `launch:{sha256,args,env}`。EI 重新验证图并核对 `ei` 工作程序的 `sha256`，随后每个所有者在独立进程组中最多启动一个工作进程。仅报告健康状态的工作进程不占用完整运行时的状态锁；所有者仍约束选定运行和 Stop。`POST /v1/status` 和 `/v1/stop` 要求精确匹配运行身份。`/v1/status` 还返回有界的 `node_health`，包括 `total`、`unavailable` 和最多 32 条已排序的 `unavailable_paths`。运行中的 EI 有不可用节点时，状态为 `degraded`。查询读取缓存的健康状态和工作进程存活状态，无需调用包回调或等待工作进程 RPC。Stop 向受管工作进程发信号并回收，然后返回 `outcome:"stopped"` 与 `worker_exited:true`。IsOS 客户端退出不会终止所有者服务；Stop 后可接受新运行，同时拒绝旧运行身份。`/v1/apply` 返回 501。EI 将诊断写入本地 JSONL 文件。

EI 所有者从信封注入 `ISOS_RUN_ID`，并拒绝 `launch.env` 中冲突的值。已完成的运行身份在服务整个生命周期内不可重复使用。工作进程意外退出时，Stop 回收它后才可启动另一运行。

`POST /v1/activate` 接受数值模式版本 1、`core:"ei"`、`op:"activate"` 的激活封套，包括运行 ID、修订、来源节点、事件 ID 和 `kind:"activate"`。所有者检查运行及工作进程，再从请求来源沿唯一匹配的 trigger 和 forwarder 解析有序 EI 路径；其他来源链不影响此选择。接受共享的单来源、单元素数组及 `sources` 包装形式，拒绝含糊的后继节点。随后转发至 Run 提供的 `endpoints.eos_owner.path`。成功响应包含 `ok:true`、EOS 命令 ID、`status:"accepted"`，以及 EI 运行、修订和事件 ID；物理执行异步完成。`POST /v1/result` 使用相同的版本和运行约束，携带 `op:"result"` 及事件 ID，转发 EOS 按该事件关联的 `accepted`、`running`、`succeeded`、`failed`、`cancelled` 或 `outcome_unknown` 结果；仅成功结果携带六个模拟关节位置。旧运行返回 409；无效路径返回 422；工作进程不可用或 EOS 结果不确定返回 503。Stop 在结束工作进程前关闭接纳。

对于软件包贡献的节点，每个已验证 `packages` 引用提供 `id`、`version`、指向 IsOS 软件包存储的 `path`，以及可选的链接软件包文件根目录 `payload_root`。EI 从 `path` 读取 `release.json`，在提供 `payload_root` 时从该目录解析 `.so` 库和外部入口文件，并拒绝路径越界或已变化的本地库摘要。目录返回已注册的内置阶段类型、受支持的软件包类型、显式 `port_routes` 和 `bridge_adapters`。只有具有已实现传输的本地自定义 EI 节点路由才会公布；自定义 EI↔EOS Unix 套接字路由要求匹配的所有者声明和图边。[节点接口][doc:sdk.ei.worker.ei-activation-nodes]定义私有输入与生命周期消息。

Run 中的 `ei_to_eos_edges` 端点投影包含由 IsOS 接纳的 `{source,output,target,input}` 条目。EI 只将存活的自定义来源节点绑定到这些条目，并通过 EOS 所有者套接字转发匹配的输出。内置的意图至执行器路由不经过此通用路径。

<a id="node_cn"></a>

## 节点交付边界

Linux 上首次 Run 打开 `<owner-socket>.bridge` 持久 CPU 数据通道。[共享基础设施契约][doc:sdk.infra]定义分帧、凭据检查、上限、SHM 所有权及回退。此通道调用相同输入准入，保留运行／修订与路由检查，不增加通用二进制图端口。

打开数据通道时，EI 仅在桥接套接字属于当前用户、非阻塞连接探测返回连接被拒绝且文件系统条目未改变时，回收已退出所有者遗留的套接字。活动或连接队列已满的监听器、符号链接、非套接字条目及不确定的探测结果都会阻止数据通道打开，并保留原路径。

[节点库][doc:sdk.ei.worker.ei-activation-nodes]定义节点的端口和宿主协议。

EI 所有者的私有 `POST /v1/node-input` 接受 `schema_version:1`、`core:"ei"`、`op:"node-input"`、精确的 `run_id` 和 `revision`、选定的 EI 节点路径及 JSON `data` 对象。它返回节点产生的 `outputs`，或拒绝过期运行、不可用节点、失败输入及未就绪节点。此仅所有者可访问的数据路径不会转发执行器命令；内置激活路径保留所有者运行／路由检查与 EOS 调度器准入。自定义 EI 节点之间声明的本地路由通过匹配输出的 `port` 与目标输入，同步交付数据。自定义 EI↔EOS Unix 套接字路由只有在两个所有者都声明精确的软件包路由，并且已应用图声明匹配的实例边时才会被接纳。EI 所有者通过私有 `POST /v1/input` 接收 EOS 数据，并将 EI 输出转发至 EOS 的 `POST /v1/input`。每个请求携带 `schema_version:1`、`core`、`op:"input"`、`run_id`、`revision`、目标 `node` 和 `port`、来源 `source_node` 和 `source_port`，以及有界 JSON `payload`。EI 在交付前核对精确的来源连接，返回带运行约束的 `{node,output:{port,payload}}` 输出。内置的激活至执行器路由继续经过 EI `/v1/activate` 和 EOS 调度器准入。

<a id="reader_features_cn"></a><a id="reader_features_cn--ei-读取器身份"></a><a id="doc-interfaces-server-ei-ei-reader-identity"></a>

## EI 读取器身份

[English][doc:interfaces.server.ei.ei-reader-identity:en] · [Setup 交换](ei_cn.md#setup_cn) · [阶段管线][doc:design.ei.runtime.sdk]

选定的 `ei-config` 身份报告产品版本 `0.2.3`、图格式 `0.2.1`、节点类型版本 `0.2`、`supported_graph_versions:["0.2.1"]`、`supported_node_type_versions:["0.2"]`、排序后的可在图中选择的阶段类型，以及 setup 模式 `3`。仅供直接调用的认知类型列于目录，但不列于 `supported_node_types`，因为普通图设置会拒绝这些类型。其特性包含 `setup-v3`、`catalog`、`custom-node-v1`、`graph-0.2-ei-projection`、`health-only-owner-v1`、`activation-owner-v1`。

选定的 `ei` 运行时探针报告 `managed-config-v1`、`eos-gateway-client-v2`、`ei-evidence-scheduler-v1`。IsOS 在 Apply、Run 和 Restart 前比较所需特性及选定可执行文件字节。探针只读，不能授予进程或执行器权限。

EI 在 `/graph/version` 拒绝不支持的图 envelope，并以有界诊断拒绝未知阶段类型、无效位置或路线以及畸形配置。EOS 服务版本作为独立线协议契约检查。

<a id="setup_cn"></a><a id="setup_cn--ei-setup-交换"></a><a id="doc-interfaces-server-ei-ei-setup-exchange"></a>

## EI setup 交换

[English][doc:interfaces.server.ei.ei-setup-exchange:en] · [读取器身份](ei_cn.md#reader_features_cn) · [阶段管线][doc:design.ei.runtime.sdk]

IsOS 使用一份有界 JSON 请求调用选定的 `ei-config` 进程，操作为 `identity`、`catalog`、`options`、`validate` 或 `render`。托管 setup envelope 使用数字 `schema_version: 3` 和 `core: "ei"`。EI 接受图格式 `0.2.1` 的独立 `cores.ei` 投影；EI 核心根据注册的位置、设置、端口和实现验证已注册的内置阶段节点及软件包贡献的 EI 节点声明。旧健康状态节点和仅声明型节点将被拒绝。IsOS 管理保存的修订、软件包验证及返回文件的发布。

`values` 包含 IsOS 可编辑的 EI listener 与 gateway 连接。`mode` 必须为 `isos`；`server` 和 `gateway` 使用各自文档定义的严格字段。setup 错误包含稳定 JSON Pointer `path`、`code` 和有界 `message`，且不生成文件。setup 操作不启动 EI 运行时，也不连接 EOS。

```json
{
  "schema_version": 3,
  "op": "identity",
  "core": "ei"
}
```

身份报告源码产品版本 `0.2.3`、图格式 `0.2.1`、节点类型版本 `0.2`、精确支持集合、setup 模式版本 `3` 及选定特性。EI 所需的 EOS Gateway、Capability 与 Skill 服务版本是独立的线协议身份。

有效 `validate` 请求的响应不含生成文件。节点被拒绝时，EI 返回指向准确字段的 JSON Pointer 和稳定代码；消息仅供诊断。

```json
{
  "schema_version": 3,
  "ok": true,
  "diagnostics": [],
  "files": []
}
```

```json
{
  "schema_version": 3,
  "ok": false,
  "diagnostics": [{"path": "/graph/cores/ei/layers/cognition/groups/context/nodes/bad/node_type", "code": "unsupported_node_type_version", "message": "unsupported EI type 'ei.cognition.context.retired@v0.2'"}],
  "files": []
}
```

对于被拒绝的 EI 节点，单次 setup 命令和所有者套接字返回相同的类型化诊断。`path` 指向被拒绝的图字段，例如 `/graph/cores/ei/layers/cognition/groups/intent/nodes/bad/node_type`；`code` 区分 `unsupported_node_type_version` 与 `invalid_node_placement`。IsOS 可以在 setup 诊断中记录此有界响应，而无需依赖未准入的所有者 stderr。

<a id="doc-interfaces-server-ei-model-inference-owner-exchange"></a>

## 模型推理 owner 交换

对于活动的 `ei.cognition.model.infer@v0.2`，`POST /v1/node-input` 精确接受 `schema_version:1`、`core:"ei"`、`op:"node-input"`、当前 `run_id` 和 `revision`、`node:"ei/cognition/model/<id>"`，以及 `data:{port,payload}`。[节点契约][doc:nodes.ei.cognition.model]拥有端口、设置和生命周期，[共享结构][doc:types.cognition.model-inference-values]拥有负载。调用权限来自私有 mode-0600 owner socket，继承 owner 的 1 MiB 请求边界。

获准请求返回 HTTP 200，包含 `schema_version:1`、`core:"ei"`、`ok:true`、当前运行/修订与 `outputs:[{port:"result",payload:<快照>}]`。必须读取负载状态；提交可能仍在运行。使用相同 ID 轮询完成状态，显式取消。运行/修订不匹配返回 HTTP 409 `run_identity_mismatch`；外层字段错误返回 400 `invalid_node_input`；未知节点或非对象 data 返回 422 `node_input_unavailable`；已停止节点返回 503 `node_unready`；负载无效、ID 冲突/未知或 busy 通过现有通用 owner 错误边界返回 503 `node_input_failed`。HTTP 错误不触发自动重提。节点不改变规划器或 EOS 准入。

## 上下文链本地路由

EI 接受共享单来源、来源数组以及 `sources`/`desired_rate_hz` 包装形式。多来源输入必须声明 `cardinality:many`；空来源和重复来源拒绝。本地路由须匹配源/输出、目标/输入、载荷类型、载体、交付方式与协议契约；循环在 Run 前拒绝。owner 同步扇出不提供事务回滚。速率包装仅验证配置，不增加 owner 节流保证。Stop 关闭运行准入后，包括 Stop 未确认时，上下文节点输入和激活均以 HTTP 409 `run_identity_mismatch` 拒绝。参见[上下文][doc:nodes.ei.cognition.context]与[转换器][doc:nodes.ei.bridge.command]了解支持的图路径及仅提案边界。

### 紧凑机器人会话 owner 操作

`POST /v1/robot-input` 使用 `{schema_version:1,core:"ei",op:"robot-input",run_id,revision,node,port,payload}`，仅操作运行中的 `ei.bridge.command.robot@v0.2` 实例。`port` 为 `goal`、`start` 或 `stop`；载荷遵循[节点契约][doc:nodes.ei.bridge.command.eibridgecommandrobotv02]。IsOS 负责操作员文本来源归属，并在转发前校验已编排 UI 路由。Start 和 Stop 使用 `model_control@v0.2`（`{request_id}`）。

`POST /v1/robot-status` 使用相同身份信封及 `op:"robot-status"`，省略 `port`、`payload`。成功响应包括 `schema_version`、`core`、`ok:true`、`run_id`、`revision`、`status`（状态、会话身份、轮次、最后命令或有界错误）。必须匹配活动运行和修订，已停止或替换的运行会拒绝。会话 Stop 与整个运行的 EOS Stop 不同。

## 归属方节点调试

EI 使用[共享归属方调试契约][doc:interfaces.servers.owner-node-debugging]，`core` 为 `ei`，节点路径使用 EI 归属方本地形式。

<!-- doc-navigation:start -->
<details>
<summary>目录：api/server</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EOS 服务端接口](eos_cn.md)
  - [IsOS 服务端接口](isos_cn.md)
  - [已验证软件包准入](package-admission_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei.runtime.runtime]: <../../specs/core/ei/supervision_cn.md>
[doc:design.ei.runtime.sdk]: <../../specs/core/ei/node-host_cn.md>
[doc:design.isos.logger]: <../../specs/core/isos/logs_cn.md>
[doc:interfaces.server.ei.ei-local-diagnostics:en]: <../../../docs/api/server/ei.md#doc-interfaces-server-ei-ei-local-diagnostics>
[doc:interfaces.server.ei.ei-reader-identity:en]: <../../../docs/api/server/ei.md#doc-interfaces-server-ei-ei-reader-identity>
[doc:interfaces.server.ei.ei-setup-exchange:en]: <../../../docs/api/server/ei.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.isos.owner-session]: <isos_cn.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces.servers.owner-node-debugging]: <isos_cn.md#doc-interfaces-servers-owner-node-debugging>
[doc:isos.first-use]: <../../start_cn.md>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/bridge/command_cn.md>
[doc:nodes.ei.bridge.command.eibridgecommandrobotv02]: <../../specs/node/ei/bridge/command_cn.md#doc-nodes-ei-bridge-command-eibridgecommandrobotv02>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model_cn.md>
[doc:sdk.ei.worker.ei-activation-nodes]: <../../specs/core/ei/worker_cn.md#doc-sdk-ei-worker-ei-activation-nodes>
[doc:sdk.infra]: <../node/infra_cn.md>
[doc:types.cognition.model-inference-values]: <../type/cognition_cn.md#doc-types-cognition-model-inference-values>
<!-- doc-links:end -->
