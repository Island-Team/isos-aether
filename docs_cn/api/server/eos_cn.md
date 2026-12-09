# EOS 服务端接口

持久所有者通过私有 Unix socket 提供 HTTP；可选回环桥提供有界的浏览器 HTTP。当前 EOS 不提供 WebSocket 服务：图载体中名为 `websocket` 的声明不代表 EOS WebSocket 端点。浏览器 WebSocket 与 Vision 中继归 IsOS 所有。下文明确标记的保留 gRPC 与旧控制面不替代当前图所有者。节点端口 schema 见 [EOS 节点][doc:nodes.eos]；Rust/原生接口见 [EOS SDK][doc:sdk.eos]。

<a id="接口模块"></a>

选定的图及软件包清单决定 EOS 可启动哪些工作进程。运行中的归属方向读取方提供观测，并通过 Dispatcher 对命令请求执行准入。

**配置与生命周期。** EOS 读取[选定的图投影][doc:interfaces.server.eos.eos-configuration-projection]，通过[归属方接口][doc:interfaces.server.eos.eos-owner-lifecycle]报告就绪和 Stop。

**控制。** [Dispatcher 准入][doc:interfaces.server.eos.eos-control-admission]在写入设备前检查请求。[回环桥接][doc:interfaces.server.eos.eos-loopback-http-bridge]提供浏览器 HTTP 路径。

**观测。** [池样本来源][doc:interfaces.server.eos.pool-origin]标识保留样本的归属方与来源。[相机订阅][doc:interfaces.server.eos.camera-frame-subscription]提供已准入的帧。

**软件包工作进程。** [软件包贡献][doc:interfaces.server.eos.eos-package-node-contributions]定义 EOS 可为一次运行准入的实现与资源绑定。

<a id="configuration_cn"></a><a id="configuration_cn--eos-配置参考"></a><a id="doc-interfaces-server-eos-eos-configuration-projection"></a>

## EOS 配置投影

[English][doc:interfaces.server.eos.eos-configuration-projection:en] · [IsOS 图][doc:sdk.node.saved-node-instance] · [EOS 生命周期](eos_cn.md#owner_health_cn)

IsOS 仅向 EOS 提供已保存图中选定的 `cores.eos` 投影及精确的已验证软件包固定版本。EOS 只读投影，不修改它。每个已注册 EOS 类型声明位置、设置、端口、能力和生命周期；实例值与类型化边选择设备和路线。IsOS 在启动前拒绝未知固定版本或资源；EOS 在报告就绪前验证自身路线及适配器语义。

原语输出恰好连接到一个兼容的执行器输入。Dispatcher 在释放前检查活动修订、目标、能力、健康、界限、期限和 Stop 状态。相机路线只读。生成文件及进程启动见 [EOS 设计][doc:design.eos]。

<a id="control_cn"></a><a id="control_cn--eos-控制准入"></a><a id="doc-interfaces-server-eos-eos-control-admission"></a>

## EOS 控制准入

> 历史契约：当前按钮到模拟机械臂图未实现此接口。当前数据及命令路径参见[机械臂控制](eos_cn.md#arm_control_cn)；设置、Run、Status 和 Stop 参见[所有者生命周期](eos_cn.md#owner_health_cn)。

[English][doc:interfaces.server.eos.eos-control-admission:en] · [历史变更][doc:versions.retired-dispatcher-docs] · [Rust 技能契约][doc:sdk.eos.rust-skill-executable-contract]

当前保存图 `0.2.1` 包含 `isos`、`ei` 及绑定机器人的 EOS 实例，并使用[机械臂控制](eos_cn.md#arm_control_cn)中的所有者激活路线。单部件 `eos.dispatcher.parts.part@v0.2` 节点选择一个类型化硬件命令端口；现有 `eos.dispatcher.parts.control_event@v0.2` 和 `eos.dispatcher.parts.control@v0.2` 节点选择同一 EOS 实例中的多个端口；每个硬件节点只有一个 Dispatcher 所有者。旧回环 `isos.eos_dispatcher.primitive_base@v0.2` 与 `isos.eos_dispatcher.primitive_manipulator@v0.2` 绑定设计属于历史路线，不是当前控制路线。Dispatcher 仍是唯一执行器准入路线。Rust 技能工作进程经同一代理请求原语；图不编排动作序列。

<a id="control_cn--回环-api"></a>

### 回环 API

HTTP bridge 在 `127.0.0.1:16020` 监听，并通过私有 Unix 套接字把有界 JSON 转发给 EOS。请求使用 `POST /api/eos/v2/control` 和 `Content-Type: application/json`；请求体上限 64 KiB。浏览器 `Origin` 只允许 `http://127.0.0.1:<ISOSUI_PORT>` 和 `http://localhost:<ISOSUI_PORT>`（UI 未单独配置时使用 API 端口）、`http://127.0.0.1:<ISOS_HTTP_PORT>`（默认 17000）、`https://www.os-island.com` 或 `https://os-island.com`；bridge 回应获准的 CORS/私有网络预检。

每个完整回环 HTTP 请求和每次响应写入各有两秒单调时钟传输期限，缓慢分片发送不会延长期限。bridge 的允许列表对浏览器及本地 HTTP 调用方均排除原始执行器、结果和 shutdown 路径；EOS R03 私有 socket 也拒绝原始 `manual`、`primitive`、`skill_execute`、`skill_result`、`dispatch`、`stop`、`manual_stop`、`cancel`、`result` 和 `skill_cancel` 路径，仅所有者可用的内部 `shutdown` 仍保留。请求必须访问回环 bridge 地址。

公开 `primitive_typed` 请求中的 `header.payload_length_bytes` 由浏览器给出，表示紧凑 UTF-8 载荷长度，必须为 1–16,384 字节的正整数。bridge 解析有界公开 JSON，要求该字段和载荷均存在，拒绝声明长度或解析后长度超出 1–16,384，再把私有请求头的长度改写为解析载荷经 `serde_json` 紧凑序列化后的字节数，随后才通过 Unix IPC 发送。公开声明是跨序列化器的有界提示，不是精确字节证明；私有请求头才是权威长度。私有 runtime 仍要求该长度与自身解析载荷的序列化长度精确一致，并在 Dispatcher 前拒绝不合法类型化命令。JavaScript 和 Rust 对某些有限 JSON 数字的表示不同，例如 `0.000001` 与 `1e-6`，因此浏览器不能由墙上时间或字符串字符数推断私有字节。公开长度缺失、非整数、越界或载荷缺失时，在读取授权前返回 HTTP 400 和 `{"ok":false,"error":"invalid typed request"}`。bridge 不改动类型化载荷值、图绑定、目标、修订、命令 ID、截止时间或授权校验。

<a id="typed-browser-request"></a><a id="doc-interfaces-server-eos-typed-browser-request"></a>

### 类型化浏览器请求

| 发送字段 | JSON 类型／单位 | 用途、默认值与校验 |
| --- | --- | --- |
| `op` | 固定值 `primitive_typed`／— | 必填且严格匹配；无默认值。 |
| `header.data_type_id`、`data_type_version`、`codec` | 字符串／注册身份 | 此 base 部分必须分别为 `base_movement`、`1.0`、`json_v1`；无默认值。 |
| `header.primitive_name`、`primitive_version` | 字符串／原语身份 | 必须与活动绑定完全一致；本部分支持 `base.velocity@1.0.0`。 |
| `header.source_path`、`target_path` | 字符串／规范图节点路径 | 必须分别为活动绑定及其唯一图连线 base 目标；不能从可编辑目标输入获取。 |
| `header.active_revision` | 字符串／保存图 SHA-256 | 必须为当前 IsOS 保存及活动修订，64 位小写十六进制；无默认值。 |
| `header.command_id` | 字符串／命令身份 | 每次调用新生成，UTF-8 长度 1–128 字节且满足 EOS Dispatcher 语法；超时后仍保留。 |
| `header.sequence` | 无符号整数／命令顺序 | 在当前运行内为所选绑定生成的正安全整数；无默认值。 |
| `header.deadline_monotonic_ns` | 无符号整数／纳秒 | EOS `time` 响应加上有界期限，绝不使用浏览器墙钟；发送前拒绝不安全 JSON 整数或溢出。 |
| `header.payload_length_bytes` | 无符号整数／UTF-8 字节 | 解析后的载荷紧凑 JSON 序列化精确长度，范围 1–16,384；不能以 JavaScript 字符串长度代替多字节长度。 |
| `payload` | 类型化对象／SI 单位 | 严格为 `body_velocity`，有限的 `x_m_s`、`y_m_s`、`yaw_rad_s` 不超过活动硬件限制，正整数 `valid_for_ms` 不超过租约上限。 |

公开发送请求恰好包含 `op`、`header`、`payload`；桥接层完成公开校验后添加私有授权。收到匹配的 EOS `{"ok":true,"result":...}` 响应时，使用与结果读取方相同的六状态解码。ID 缺失／不符、未知状态或损坏响应属于协议错误；传输故障表示提交结果不可用。浏览器不能重试可能已被接受的运动。运动目标须为模拟设备或通过 EOS 停止边界验证的设备；逐绑定控件覆盖受支持的底盘与机械臂绑定。

浏览器在公开请求中用 `TextEncoder(JSON.stringify(payload))` 计算 `payload_length_bytes`。EOS 桥接层验证所声明长度及解析后载荷的界限，再为私有 `serde_json` 运行时封装规范化长度。这使 JavaScript 与 Rust 紧凑数字写法不同的有效小 SI 数值仍可使用。

<a id="control--r07-managed-browser-submission"></a><a id="control_cn--r07-受管理浏览器提交"></a>

### 受管理浏览器提交

对经过授权的受管理 `primitive_typed` 请求，只有 Dispatcher 已持久化预留该精确命令且取得一个有界执行槽位后，EOS 才能返回带关联命令 ID 的 `InProgress` `DispatchResult`。不增加公开字段或操作。bridge 现有的两秒私有 I/O 界限及浏览器四秒超时约束这次确认，而不约束后续物理调用。若校验、准入或执行在回复前结束，EOS 也可返回精确终态，浏览器必须照实显示。传输超时或确认丢失表示**提交结果不可用**，绝不允许重新发送运动命令。浏览器保留已生成的 ID，仅能在同一当前 IsOS 运行和活动修订下发起经授权的只读 `result` 查询。`InProgress` 确认只证明持久化预留，不证明已下发到执行器或物理完成。

EOS 最多接纳八个可能返回或已返回 `InProgress` 的受管理浏览器运动提交；等待释放闸门和正在调用适配器的工作线程都计入。此上限与私有 socket 客户端数及安全停止容量分离，繁忙的运动通道不能占用安全路径。对于新 ID，EOS 在预留前检查精确活动绑定、目标、类型化载荷限制、授权、运行、修订和当前截止时间，取得槽位并持久化写入 `Prepared`，随后才可确认 `InProgress`。Dispatcher 在最终释放闸门再次检查实时准入，在唯一一次适配器调用前持久化 `Releasing`，并在释放槽位前持久化一个终态 `Completed`、`Failed`、`Cancelled`、`Rejected` 或 `OutcomeUnknown`。八个槽位都被占用时，EOS 对合法新 ID **以一次原子 journal 插入**记录包含完整命令签名、受管理身份、`phase:Terminal` 和 `accepted:false` 的终态 `Rejected`；没有中间 `Prepared` 记录、工作线程或适配器调用。Dispatcher 已将这一独立的崩溃安全转换实现为 `Journal::insert_terminal_rejection`，与 `Prepared` 插入分离。若连拒绝也无法持久化，则返回 `{"ok":false,"error":"movement capacity unavailable"}`，既不确认也不下发命令。截止时间过期或准入不合法必须在物理释放前拒绝。异步路径仍进入同一个 Dispatcher；不建立第二条执行器路线，也不改变 gRPC 运动语义。

若排队的工作线程在进入 `Releasing` **之前**判定截止时间过期、健康失败或已进入 `Closing`，但终态写入失败，持久化记录仍为 `Prepared`。EOS 对该 ID 封锁 `Releasing` 及所有适配器调用，在当前代际锁存运动禁用，保留槽位直到持久化封闭或代际退出；经授权结果查询及完全相同的重复提交返回 `{"ok":false,"error":"result unavailable"}`，不能返回过期的 `InProgress`，重复提交也不能启动线程。EOS 在 journal 锁下重试持久化终态：截止时间或健康拒绝为 `Rejected`，Stop 为 `Cancelled`；若发生竞争，Stop 的 `Cancelled` 优先。成功封闭后释放槽位，授权查询可读取该终态。若代际退出前仍无法封闭，正常 journal 恢复须在就绪前将持久化 `Prepared` 转为终态 `Cancelled`，且不下发；恢复持久化失败则启动失败。

<a id="control--r07-authorized-browser-result"></a><a id="control_cn--r07-浏览器授权结果后续查询"></a><a id="doc-interfaces-server-eos-authorized-browser-result"></a>

### 浏览器授权结果后续查询

| 客户端字段 | JSON 类型／单位 | 用途、默认值与校验 |
| --- | --- | --- |
| `op` | 固定值 `result`／— | 必填且严格匹配；无默认值。 |
| `command_id` | 字符串／命令身份 | 必须与提交的 `primitive_typed` 命令头及 EOS 首次响应关联，UTF-8 长度为 1–128 字节；无默认值。 |
| `active_revision` | 字符串／保存图 SHA-256 | 必填 64 位小写十六进制，取自当前 IsOS 活动修订；每次读取时须与保存图修订相等；无默认值。 |
| `result.command_id` | 字符串／命令身份 | 必须等于本地跟踪的命令 ID；不符属于协议错误，不是命令结果。 |
| `result.status` | 枚举／— | 必须严格为 `Completed`、`Failed`、`Cancelled`、`Rejected`、`InProgress` 或 `OutcomeUnknown`；未知状态属于协议错误。 |
| `result.reason` | 字符串或 null／UTF-8 文本 | EOS 报告的解释，最多 512 UTF-8 字节；只当文本显示，不渲染 HTML，也不用于控制决策。 |

```json
{
  "op": "result",
  "command_id": "move-1",
  "active_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

```json
{
  "ok": true,
  "result": {
    "command_id": "move-1",
    "status": "InProgress",
    "reason": null
  }
}
```

公开结果路径对畸形或额外公开键返回 HTTP `400` 和 `{"ok":false,"error":"invalid result request"}`；对伪造的 `authority_grant`、无效 Host 或禁止 Origin 返回 HTTP `403` 和现有 bridge 错误。bridge 授权缺失或不可读取时，在 IPC 前返回 HTTP `503` 和 `{"ok":false,"error":"operator control unavailable"}`。EOS 拒绝私有授权时返回 HTTP `200` 和 `{"ok":false,"error":"operator control grant required"}`；过期修订返回 HTTP `200` 和 `{"ok":false,"error":"stale active revision"}`；不透明 ID 返回 HTTP `200` 和 `{"ok":false,"error":"unknown command ID"}`。私有 IPC 传输失败时，bridge 返回 HTTP `502` 和 `{"ok":false,"error":"runtime unavailable"}`。这些结果路径错误均是有界固定字符串，不回显私有授权或 journal 数据。

<a id="events_cn"></a><a id="events_cn--eos-本地-jsonl-日志契约"></a><a id="doc-interfaces-server-eos-eos-local-jsonl-log-contract"></a>

## EOS 本地 JSONL 日志契约

[English][doc:interfaces.server.eos.eos-local-jsonl-log-contract:en] · [EOS 接口][doc:nodes.eos] · [所有者生命周期](eos_cn.md#owner_health_cn)

EOS 按[共享启动日志布局][doc:design.isos.logger]写入可读及结构化诊断文件对。IsOS 向持久 owner 提供具体绝对 `ISOS_LOG_DIR`、实例专属 `EOS_LOG_STEM` 及已解析策略，并读取运行状态日志页更新面板。日志不通过所有者的 Run、Status、激活或 Stop 回复传递。当前图启动所有者和一个机械臂工作进程；工作进程将已准入的绝对关节位置目标应用到模拟机械臂。

每行 UTF-8 文本是一个 JSON 对象，包含以下必需字段：

| 字段 | 值 |
| --- | --- |
| `timestamp` | UTC RFC 3339 时间戳 |
| `level` | 小写的 `debug`、`info`、`warn` 或 `error` |
| `source` | 节点使用 `eos.<层>.<组>.<节点>@aether-v0.2.3`；系统进程使用 `eos.<源文件>@aether-v0.2.3` |
| `message` | 人可读的诊断文本；换行必须经过 JSON 转义 |

属于一次运行的记录包含 `run_id`。模拟来源是 `eos.hardware.mock.arm@aether-v0.2.3`。所有者和工作进程的系统来源分别是 `eos.aether_profile.owner@aether-v0.2.3` 与 `eos.aether_runtime.worker@aether-v0.2.3`。Run 或 Stop 失败时，`message` 包含所有者错误码。健康或状态首次观察到工作进程丢失时，所有者写入一条错误。日志用于诊断；就绪、命令结果和 Stop 确认由所有者生命周期与激活回复决定。

保留的 bridge/config 程序通过 `LocalCoreLog` 将有界诊断写入同一个文件。它们不写第二个 `events.jsonl` 文件。当前图不启动这些程序。

<a id="grpc_cn"></a><a id="grpc_cn--eos-grpc-与所有者-ipc"></a><a id="doc-interfaces-server-eos-eos-grpc-and-owner-ipc"></a>

## EOS gRPC 与所有者 IPC

[English][doc:interfaces.server.eos.eos-grpc-and-owner-ipc:en] · [EOS 接口][doc:nodes.eos]

当前所有者交换使用私有 Unix 套接字。设置、Run、Status 和 Stop 参见[所有者生命周期](eos_cn.md#owner_health_cn)；当前数据路线参见[机械臂控制](eos_cn.md#arm_control_cn)和[机械臂监测](eos_cn.md#arm_monitor_cn)。

<a id="doc-interfaces-server-eos-grpc-r02-frozen-rust-subset"></a><a id="grpc_cn--r02-冻结的-rust-子集"></a><a id="doc-interfaces-server-eos-grpc-r03-governed-actuator-admission-target-contract"></a><a id="grpc_cn--r03-执行器受治理准入目标契约"></a>

当前 EOS 运行时不提供公开 gRPC 网关。

<a id="node_contributions_cn"></a><a id="node_contributions_cn--eos-软件包节点贡献"></a><a id="doc-interfaces-server-eos-eos-package-node-contributions"></a>

## EOS 软件包节点贡献

> 保存图 `0.2.1` 在 EOS 设置和 Run 时使用此注册表；EOS 接收 `0.2.1` 格式的所有者局部投影。内置演示关节位置技能及贡献原生节点使用下述 Linux ABI；模拟机械臂执行器仍由 EOS 适配器实现。

[English][doc:interfaces.server.eos.eos-package-node-contributions:en] · [统一硬件 profile][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] · [历史变更][doc:versions.retired-dispatcher-docs]

原生回调、工作进程表及保留命令确认由 [SDK 原生工作进程契约][doc:sdk.eos.native-callbacks-and-worker-interface] 定义。

软件包 schema `0.2.0`、`0.2.1` 和 `0.2.2` 的 `node_contributions.libraries` 将软件包内相对 `.so` 路径绑定至 SHA-256 摘要。EOS 在已验证的软件包载荷内解析该路径（包括已验证的本地链接），检查路径边界和文件内容，并拒绝重复的类型或库标识。原生 EOS 节点类型声明 `native_plugin`、[EOS 支持的 ABI][doc:sdk.native]和已声明的库；外部类型使用带接口、版本 `1` 和生命周期适配器的 `external` 实现。所有者设置使用 schema `3`，目录会发布已接受的 `port_routes` 与 `bridge_adapters`。

Run 时，IsOS 按精确图节点路径提供 `endpoints.package_services`。每项包含精确软件包 `{id,version}`、`service_instance`、绝对私有 `socket_path`、非空 `service_generation` 和 SHA-256 `config_digest`。EOS 先核对已保存节点的软件包固定版本和服务实例，再将端点注入工作进程实例。图作者写入的端点或代次会被拒绝。仅供所有者使用的 `POST /v1/command` 接受 `{schema_version:1,core:"eos",op:"command",run_id,revision,node,port,dispatcher,part_port,command_id,payload}`，处理已声明的执行器端口，包括内置模拟器。`dispatcher` 为规范路径 `eos/dispatcher/parts/<id>`，`part_port` 必须匹配该端口声明的所有者。`command_id` 是运行范围内的 1–128 字符标识，使用字母、数字、`.`、`_` 与 `-`；重复标识去重，冲突载荷拒绝。带运行身份围栏的交换复用 Run 已准入的精确类型目录；命令调用方无需重新发送包路径。它校验类型化载荷、核对底盘坐标系与机械臂关节维度，再通过该运行的 Dispatcher 转发。

调试服务调用通过本地归属方的 `POST /v1/debug-endpoint` 进入同一 Dispatcher 命令路径。EOS 从当前已应用实例的端点、硬件输入和部件绑定解析目标，在物理释放前检查本机单调时限。响应的 `result` 字段包含 Dispatcher 的[命令回执][doc:types.hardware.command-receipt]。外层 `status` 为 `succeeded`、`failed` 或 `outcome_unknown`。结果不确定时，内层回执为 `outcome:"unknown"`。外层 `ok:true` 表示服务返回了回执，命令是否成功由 `result.ok` 表示。部署 Stop 关闭调用准入。

所有者通过 `/v1/input` 接收带 `source_node`、`source_port`、`node`、`port` 和 `payload` 的输入，校验图中精确的输入连接和类型化载荷，并且只接受已声明的 EI 或 IsOS 来源节点；EOS 本地工作进程连线由所有者管理。对于已声明的 EOS→EI 边，所有者以相同的运行 ID 和修订版、源和目标路径将输出转发至 EI 所有者的 `/v1/input`。

设置验证与 Run 使用同一执行准入检查。EOS 从已校验的投影和已注册的 `port_routes` 编译路线计划：每条可执行的 EOS 本地连线保留精确的来源节点、输出、目标节点、输入和数据类型。仅声明的连线不进入可执行路线计划。包含接口 → 技能 → Dispatcher → 硬件命令链、零输入观测源及独立状态池的六节点模拟机械臂投影的模拟节点由模拟工作进程承载，贡献的原生节点与服务适配器由原生工作进程承载，`camera_flow` 由所有者桥接。只有演示链完整且每条新增可执行本地连线均有已注册路线时，混合图才通过准入。模拟工作进程只向其他宿主提供 `arm_observer/observation`，没有接收原生节点或所有者桥接输入的通用入口。未注册路线、固定演示 Dispatcher 链以外的命令连线、不支持的跨宿主传输或演示链输入或输出、不完整演示链、缺少实现，或尚未集成 Dispatcher 的贡献执行器，会在 Apply 或 Run 前收到 `unsupported_execution` 诊断。软件包服务节点是原生工作进程的依赖，并非独立的图路由宿主。

所有者以同一运行身份启动两个工作进程、要求二者就绪，并沿精确准入连线将模拟观察者的类型化输出交付给原生工作进程。当前 v2 服务 ABI 支持观察与命令回调，但没有类型化输入回调，因此 v2 服务可以向 v1 软件消费者提供观察，不能自行消费类型化软件输入。现有按节点索引的 v2 软件包服务交接与旧版 EOS 单进程交接仍各自独立。

IsOS 安装或链接 Aether 软件包并管理已应用的图。软件包发布版本可以贡献已注册的节点类型和节点集；IsOS 验证发布版本，为 EOS 写出派生的只读节点类型侧文件。EOS 读取图与侧文件，不修改它们。本 JSON 接口是 EOS 专用的节点 IDL，描述身份、位置、设置和类型化端口；硬件采样与命令在 EOS 内仍使用 Rust 类型。下方示例使用当前已注册节点身份和类型化端口。

节点类型、设置、端口及 sidecar 定义见[节点贡献][doc:sdk.eos]。

<a id="owner_health_cn"></a><a id="owner_health_cn--eos-所有者生命周期"></a><a id="doc-interfaces-server-eos-eos-owner-lifecycle"></a>

## EOS 所有者生命周期

Linux 上 Run 打开同级 `<owner-socket>.bridge`，通过持久 CPU socket／SHM 帧提供相同的所有者输入准入。[共享基础设施契约][doc:sdk.infra]定义精确传输与 Stop 边界。生命周期控制仍使用现有 socket，传输接受不授予 Dispatcher 权限。

[English][doc:interfaces.server.eos.eos-owner-lifecycle:en] · [EOS 接口][doc:nodes.eos] · [机械臂控制](eos_cn.md#arm_control_cn)

持久运行的 `aether-profile owner --socket <absolute-path>` 进程负责 EOS 设置及其直接子进程 `aether-runtime`。IsOS 通过私有 Unix socket 连接。IsOS 进程退出后所有者可继续运行。所有者与工作进程都在给定的绝对路径 `ISOS_LOG_DIR` 下写入本地 JSONL 记录；所有者发现工作进程丢失时写入一条错误记录。IsOS 首先读取简短的 `GET /v1/health` 响应并核对运行身份，然后才请求设置目录或其他内部配置。

[共用归属方契约][doc:interfaces.server.isos.owner-session]定义会话隔离、设置身份与启动清单。

<a id="owner_health_cn--设置和图投影"></a>

### 设置和图投影

所有者传输使用模式版本 `1`。设置请求通过 `POST /v1/identity`、`/v1/catalog`、`/v1/options`、`/v1/validate` 和 `/v1/render` 发送，包含 `core:"eos"` 及匹配的 `op`；设置响应使用模式版本 `3`。图投影格式为 `0.2.1`，只含一个 `cores.eos` 条目。目录包含[机械臂控制](eos_cn.md#arm_control_cn)所述的六个实时演示节点及其已注册载荷类型。已移除的健康封装节点与 `topology_link` 因类型未知而被拒绝。

<a id="owner_health_cn--runstatus-和-stop"></a>

### Run、Status 和 Stop

`POST /v1/run` 要求 `{schema_version:1,core:"eos",op:"run",run_id,revision,graph,launch}`。`run_id` 是有界 ASCII 标识符，`revision` 是 64 字符十六进制摘要。启动 SHA-256 必须与同目录的 `aether-runtime` 可执行文件一致；参数和环境对象为空。所有者启动 `aether-runtime --serve <private-socket> --run-id <id> --revision <digest> --joint-limit <rad> --source-node <path> --joint-names <csv> --sample-interval-ms <ms> --freshness-timeout-ms <ms>` 并等待就绪。运行身份冲突时拒绝。

对于已准入、同时包含完整模拟机械臂链和原生或软件包节点的图，Run 在同一运行 ID 和修订版下启动原生图工作进程与独立的模拟机械臂工作进程。两个工作进程均报告就绪后 Run 才成功。激活、结果查询和监控发往模拟工作进程；原生输入、观测、视觉和软件包适配器调用发往原生工作进程。所有者每 20 毫秒通过带运行隔离的 `observe_output` 轮询模拟观测源，并仅沿已准入的精确观测边向原生工作进程传送最新的类型化样本。Monitor 和显式观测读取也可能触发交付；重复的样本序号会被跳过。这是最新样本交付，并非无损流：模拟样本序号跳跃时，Status 与健康检查的 `observation_samples_skipped` 统计漏过的样本数，所有者会对首次漏样和每增加 100 个漏样写入带运行身份的警告日志。调用方不能通过 `/v1/input` 向这些由所有者管理的边注入载荷。跨工作进程交付最多产生 256 个输出；原生图路由还分别将累计排队字节数和输出字节数限制在 24 MiB。过时的响应、无效载荷或交付失败会将运行标记为失败，直至 Stop。

`POST /v1/status`、`POST /v1/monitor` 和 `POST /v1/stop` 需要相同的身份字段。Monitor 不驱动执行器，仅返回最新的运行隔离观测；见[机械臂监控](eos_cn.md#arm_monitor_cn)。Status 和 GET health 保留工作进程实际的 `ready`、`degraded` 或 `stale` 状态；子进程丢失后 Status 报告 `mock_hardware:"failed"`。降级或过期的工作进程仍可供只读监控，而运动准入保持关闭。Stop 关闭准入、请求子进程退出、等待并回收。若无法确认退出或 socket 清理，Stop 返回 `ok:false` 并保留运行身份以供重试。所有者崩溃时，子进程收到父进程死亡信号。超过 1 MiB 的请求、无效 HTTP 和不支持的操作均被拒绝。

一个独立接收线程最多缓存 16 个尚未收全的 HTTP 请求，以及 16 个等待串行生命周期处理器执行的完整请求。生命周期操作执行期间接收仍会继续，等待分发不消耗接收期限。每个未收全的请求使用两秒单调时钟接收期限、8 KiB 请求头上限及原有 1 MiB 正文上限；未完成或缓慢分片发送的客户端不会拖延完整的 health 或 Stop 请求。容量用尽时关闭新连接且不执行请求。接收超时且对端能够接收小型错误时，返回 HTTP 408 和 `request_timeout`。每个直接响应也使用一个两秒写入期限，缓慢读取的客户端不能无限续期。只有帧结构完整且有效的 HTTP 请求才能进入所有者分发；原有运行、修订及 Dispatcher 检查仍然生效。

对于已保存的 `eos.dispatcher.parts.control_event@v0.2`、`eos.dispatcher.parts.control@v0.2` 或 `eos.dispatcher.parts.part@v0.2` 节点，IsOS 向所选 EOS 所有者发送 `{schema_version:1,core:"eos",op:"stop_dispatcher",run_id,revision,dispatcher:"eos/dispatcher/parts/<id>"}`。路径是该所有者的本地路径；IsOS 先验证对应的五段已保存节点路径。所有者关闭该 Dispatcher 的准入子进程，并向共用原生工作进程发送 `stop_parts`，仅停止绑定该 Dispatcher 的硬件节点。响应包含 `schema_version:1`、`core:"eos"`、`ok`、`state`（`stopped` 或 `stop_uncertain`）、`run_id`、`revision`、本地 `dispatcher` 路径，以及 `stopped_parts`（本地硬件节点路径）。关闭准入或部件 Stop 失败时，`ok:false` 且 `state:"stop_uncertain"`；其他 Dispatcher 保持运行。Dispatcher 身份缺失或无效时返回 `dispatcher_path_required` 或 `dispatcher_path_invalid`；Dispatcher 不可用时返回 `dispatcher_unavailable`。

面向 EOS 所有者的明确部件命令包含 `op:"command"`、准确的 `run_id` 和 `revision`、本地硬件 `node` 和命令输入 `port`、类型化 `payload`、`command_id`、本地 `dispatcher:"eos/dispatcher/parts/<id>"`，以及具名 `part_port`。所有者验证该 Dispatcher 拥有对应硬件节点，且 `part_port` 是选定硬件输入派生出的 Dispatcher 端口。明确身份缺失或不匹配时返回 `ok:false,error:"dispatcher_part_identity_mismatch"`，不释放命令。结果回显 `schema_version:1`、`core:"eos"`、`ok`、`run_id`、`revision`、`dispatcher`、`part_port`、`command_id`、`outcome` 和 `error`。每个 Dispatcher 使用独立的准入子进程及持久日志；同一 EOS 所有者内的原生硬件适配器工作进程仍共用，因此其丢失可能影响该实例的所有 Dispatcher。

单部件节点的 `part_port` 固定为 `command`，`node` 与 `port` 仍指向所选硬件输入。请求载荷遵循部件节点配置的输入表示（包括 delta 模式），并非始终使用硬件输出表示。参见[部件节点设置][doc:nodes.eos.dispatcher]与[关节增量载荷][doc:types.hardware.jointdeltacommandv02]。重复身份检查使用转换前的原始载荷，相同增量不会执行两次。不支持的模式与硬件组合在设置阶段拒绝。现有多部件节点请求保留原有载荷语义。

`GET /v1/health` 不需要运行请求体，返回 `schema_version:1`、`core:"eos"`、`setup_schema_version:3`、`state`，以及可为 null 的 `run_id` 和 `revision`。空闲时两个身份字段均为 null；选定运行后，即使工作进程退出或健康状态下降，仍保留精确身份。`run_id` 是有界 ASCII 标识符，`revision` 是已应用图的小写 64 位十六进制摘要。只有两个非空值都与 IsOS 保留的运行回执匹配，IsOS 才能重新附着；意外身份属于冲突，不能据此替换或停止该运行。Health 只是快速的所有者及身份快照；工作进程细节和 Stop 证明仍需带身份约束的 Status 和 Stop。

<a id="owner_health_cn--所有者诊断分页"></a>

### 所有者诊断分页

IsOS 在健康探测之后及运行期间，通过同一个私有套接字读取 `GET /v1/logs?after=<十进制字节偏移>`。响应为 `{schema_version:1,core:"eos",next_cursor,entries}`。`next_cursor` 是所有者追加写入的 `eos.jsonl` 中的非负字节偏移，`entries` 包含原始 JSONL 对象。每次最多读取 64 KiB 源字节，游标仅越过完整且以换行结尾的记录。文件不存在时返回游标为 `0` 的空页；偏移超过当前文件长度时从 `0` 重新开始。无效偏移返回 HTTP 400 和 `invalid_log_cursor`，文件不可读返回 HTTP 503 和 `owner_logs_unavailable`。

页面包含全部警告和错误，以及选定的所有者、Run 与健康工作进程概况信息；常规低层信息不进入页面。IsOS 保存有界、持久的副本，供后来连接的工作台读取；IsOS 重新附着后仍可从所有者文件重放。日志页是诊断数据，不能代替带身份约束的 Status 或 Stop 证明。

混合运行中的 Status 和健康检查要求两个工作子进程都可连接，并通过 `mock_hardware` 报告模拟工作进程状态；任一工作进程丢失均将运行报告为失败。Stop 先关闭 Dispatcher 准入，再取得模拟机械臂 Stop 证明和原生工作进程 Stop 证明，之后才停止选定的软件包服务子进程。缺失证明时返回 `stop_uncertain`，并保留运行隔离状态以供重试。

由原生图工作进程承载的软件包节点之间的精确类型化边在该工作进程内执行。所有者保留 IsOS 选定的软件包固定版本和服务交接；软件包适配器不能通过图边打开新的执行器路由。

对于每个已选 v2 服务节点，Run 根据运行 ID、修订版、软件包固定版本和服务实例推导预期服务代次，然后向已验证交接 socket 上所选 `device_id` 发送 IsOS 分帧 `health` 请求。就绪要求响应接受该请求、重复该代次并声明 `strict-socket-v1` 特性。socket 缺失或响应过期时，Run 返回 `service_not_ready` 或 `service_generation_mismatch`。Status 和 GET health 在合计 500 毫秒期限内重复探测，并对共用同一服务设备的节点去重；服务丢失或原生观测路线失败会将运行锁定为 `failed`，直至 Stop。该检查适用于每个已选服务节点，包括带服务交接的软件节点。

<a id="package_observer_cn"></a><a id="package_observer_cn--软件包观测运行时"></a><a id="doc-interfaces-server-eos-package-observer-runtime"></a>

## 软件包观测运行时

[English][doc:interfaces.server.eos.package-observer-runtime:en] · [EOS 接口][doc:nodes.eos] · [通用硬件][doc:sdk.eos.hardware.general-eos-hardware-declarations]

本页定义较早的 v1 仅观测软件包进程路径。当前 v2 服务命令和 Stop 边界见[节点贡献](eos_cn.md#node_contributions_cn)及[通用硬件][doc:sdk.eos.hardware.general-eos-hardware-declarations]。EOS 可以把已验证、仅用于观测的软件包进程作为直接子进程运行。IsOS 提供一个精确的进程交接和选中的适配器共享库。EOS 再次核对摘要，绑定私有 Unix socket，仅展开声明的参数占位符，并在把适配器载入原生节点工作进程前启动该进程。图必须包含选中的进程节点和使用同一适配器族的相机节点。在这一 v1 路径中，底盘和机械臂软件包运动不可用；v2 服务路径有独立的 Dispatcher 与 Stop 证明。

私有所有者路由 `POST /v1/observe` 接受 schema 1、核心 `eos`、操作 `observe`、当前运行 ID 与修订，以及已声明的相机节点路径。原生适配器收到 `{"op":"observe"}`。EOS 仅接受已声明端口且符合注册数据 schema 的输出，并转发已声明的 EOS 到 EI 边。未知节点、过期运行、文件变化、无效端口或载荷均关闭准入。`aether-runtime --probe-adapter <绝对路径 .so>` 在独立进程中检查 `isos_node_v1` 表和必需回调；它不会启动硬件。

EOS 将进程、适配器族和相机节点绑定到相同的精确软件包 ID 与版本。Run 时再次按安装回执核对每个选中 sidecar。工作进程就绪检查失败时回滚两个子进程；清理结果不确定则返回 `stop_uncertain`。图像载荷使用默认建议值，除非明确准入更大的有限上限；原生输入／输出工作区及所有者聚合回复／解码限制遵循编译输出计划。完整内存预留必须满足 EOS 配置预算。其他注册载荷类型保留精确描述符上限。见[图像载荷][doc:types.hardware]及[池资源大小][doc:sdk.eos.pools]。

Stop 首先要求所有原生适配器的 `stop()` 成功且工作进程退出，然后终止并回收直接软件包子进程组。任一证明失败时 EOS 报告 `stop_uncertain`。仅观测适配器的 `stop()` 证明采样已经静止；执行器软件包在获准运行前还需要独立的所有者专属实体 Stop 回执。

内置相机类型允许 `rgb8` 和 `jpeg` 能力。软件包实例声明其实际发出的编码；EOS 在所有者边界检查 `image_frame@v0.2` 载荷 schema。

<a id="package_process_cn"></a><a id="package_process_cn--所有者软件包进程交接"></a><a id="doc-interfaces-server-eos-owner-package-process-handoff"></a>

## 所有者软件包进程交接

[English][doc:interfaces.server.eos.owner-package-process-handoff:en] · [接口目录][doc:nodes.eos] · [IsOS 进程契约][doc:sdk.package.generic-process-contribution:en] · [JSONL 事件](eos_cn.md#events_cn)

软件包进程是位于同一核心 `process` 层的注册 `<core>.process.<group>.<node>@v0.2` 类型。实例选择精确 `node.package` 锁定。IsOS 在生成绑定运行的 `isos.package-process@v1` 交接之前，验证发行包、包内可执行文件、资源描述符与选中资源 ID。选中的所有者须声明并实现所命名的生命周期适配器。仅有可执行文件不授予启动权限。

交接包含所属核心、节点路径与类型、精确软件包锁定、已验证入口与资源路径、生命周期适配器、运行 ID、保存的图修订，以及发行包和载荷摘要。所有者重新验证输入，监管自己的直接子进程，且只在实时健康得到证明后报告就绪。未知字段、变化的字节、不支持的适配器与跨所有者位置在启动前被拒绝。通用通信形状由 [IsOS 交接契约][doc:interfaces.server.isos.bound-package-process-handoff:en]定义。

EOS 在终止 EOS 自有子进程前关闭执行器准入并取得 Stop 证明。IsOS 只在选中所有者的证明与直接子进程退出一致时接受确认 Stop。缺失或不确定的证明保持未知终态。软件包子进程标准输出与错误输出仅供诊断；有界的所有者事件承载权威运行身份。

<a id="reader_features_cn"></a><a id="reader_features_cn--eos-读取器身份"></a><a id="doc-interfaces-server-eos-eos-reader-identity"></a>

## EOS 读取器身份

[English][doc:interfaces.server.eos.eos-reader-identity:en] · [设置](eos_cn.md#setup_v1_cn) · [所有者生命周期](eos_cn.md#owner_health_cn)

IsOS 在 Apply 前探测选定的 EOS 可执行文件。`aether-profile --capabilities` 报告源码包版本 `0.2.3`、所有者投影图格式 `0.2.1` 及节点类型版本 `0.2`。当前四节点演示控制链使用：

- `eos.interface.ingress.trigger@v0.2`
- `eos.skill.demo.joint_position@v0.2`
- `eos.dispatcher.parts.control_event@v0.2` 和 `eos.dispatcher.parts.control@v0.2`（多部件控制；原模拟机械臂专用增量 Dispatcher 已不再注册）
- `eos.hardware.mock.arm@v0.2`

`binary` 为 `aether-profile`；功能列表为 `catalog`、`setup-v3`、`arm-activation-owner` 和 `validate-file`。目录还提供 `button_activation@v0.2` 与 `joint_position_command@v0.2` 数据类型。实时健康状态和激活结果来自[所有者生命周期](eos_cn.md#owner_health_cn)及[机械臂控制](eos_cn.md#arm_control_cn)。

`aether-profile validate --file <graph> [--node-types <已验证侧文件>]...` 读取仅包含 EOS 核心的 `0.2.1` JSON 图投影（不超过 1 MiB），依据合并后的注册表验证，并执行与设置及 Run 相同的可执行模式准入检查。只有图可以执行时才无输出地成功退出。解析、类型、拓扑或运行时不可用错误会在 stderr 给出诊断并以失败状态退出；此命令不启动工作进程。需要侧文件时，IsOS 传入可重复的已验证侧文件路径。

<a id="setup_v1_cn"></a><a id="setup_v1_cn--eos-设置交换"></a><a id="doc-interfaces-server-eos-eos-setup-exchange"></a>

## EOS 设置交换

[English][doc:interfaces.server.eos.eos-setup-exchange:en] · [所有者生命周期](eos_cn.md#owner_health_cn) · [EOS 接口][doc:nodes.eos]

IsOS 通过仅供所有者使用的 Unix 套接字调用持久的 EOS 所有者。传输信封使用 `schema_version: 1`、`core: "eos"` 和与 `POST /v1/<op>` 匹配的 `op`。设置响应使用模式版本 `3`；传输、设置、图和节点类型版本相互独立。一次性的 `aether-profile setup --json` 以模式版本 `3` 接受相同的设置内容。

<a id="setup_v1_cn--操作"></a>

### 操作

`catalog.direct_only_types` 列出有直接测试处理器但尚无图工作进程集成的 EOS 类型。这些类型不列于 `identity.supported_node_types`。图选中其中之一时，`validate` 返回 `unsupported_execution`，原因以 `isolated_node_graph_runtime_unavailable` 开头。[隔离节点库契约][doc:sdk.eos.library.isolated-eos-node-library]定义直接 Rust API，以及接入运行时仍需的所有者服务。

`identity` 返回产品及支持的图和节点类型版本。`catalog` 返回内置演示类型和选定的软件包贡献。`options` 读取尚未完成的 EOS 草稿，并为每个已注册硬件节点返回一个图范围内的 `adapter.type` 选项组，包括软件包贡献的节点。每个选项必须匹配节点准确的软件包版本固定值和设备类别；只有 EOS 实现已编译或其经过验证的库可加载时，选项才可用。尚未选择适配器时 `selected` 为 null；选项结果不会使草稿可以运行。`validate` 检查仅含 EOS 的图投影并返回诊断，不生成文件。`render` 还返回已验证的 `eos/graph.json` 文件，供 IsOS 再次检查保存的修订后原子发布。一次性命令与持久所有者均只载入请求中精确的 IsOS 已验证 `packages` 引用所命名的侧文件，然后才准入节点类型；身份、载荷根目录或贡献不匹配会使设置失败。设置不会启动工作进程。

```json
{
  "schema_version": 1,
  "core": "eos",
  "op": "validate",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "graph": {
    "version": "0.2.1",
    "robot": {
      "id": "robot",
      "name": "Robot"
    },
    "cores": {
      "eos": {
        "layers": {
          "interface": {
            "groups": {
              "ingress": {
                "nodes": {}
              }
            }
          }
        }
      }
    }
  },
  "endpoints": {},
  "packages": []
}
```

示例说明信封结构；有效图要求每个出现的分组至少有一个注册的 EOS 节点。投影只包含 `cores.eos`；其声明的跨 core 输入可引用经 IsOS 准入的 EI 来源。无效图版本、缺少 EOS 层、未知类型、错误设置和不兼容的本地连接返回 `ok:false`、有界诊断且不生成文件。请求和响应大小分别限制为 1 MiB 和 4 MiB。[所有者生命周期契约](eos_cn.md#owner_health_cn)定义 Run、Status、Stop 和健康状态。

有效 `validate` 请求返回空文件列表。请求格式错误时，诊断指出被拒绝的字段和代码；EOS 不会渲染部分图。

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
  "diagnostics": [{"path": "request", "code": "invalid_json", "message": "setup request is not JSON"}],
  "files": []
}
```

缺少已注册的必需输入由 IsOS 报告为警告。EOS 仍会验证已连接的边，并在 Run 前要求受支持的模拟机械臂可执行拓扑。输入断开时，模拟工作进程仍可运行，但所有者会在声明的命令链完整连接前拒绝激活，监控读取则通过单独配置的观测源和状态池提供。缺少连接不会产生隐式执行器路由。

<a id="pool_read_cn"></a>

## 私有资源读取

EOS 归属服务／工作进程私有交换接受 `pool_read`，读取选定 EOS 节点已声明的资源。调用者是通过私有归属服务／工作进程 Unix socket 访问的可信节点宿主；这不是外部核心或浏览器池端点。外部消费者使用获准的[类型化导出节点][doc:sdk.eos.pools]及图传输。发布使用归属服务控制的生产者句柄，客户端不能创建池或选择原始内存地址。

请求携带现有 `run_id` 和 `revision` 栅栏、`node`（已声明消费者本地路径）、`resource`（绑定名称）及 `method`（`latest`、`newer` 或 `history`，默认 `latest`）。`newer` 要求 `after` 游标。`history` 还要求正数 `max_samples` 和 `max_bytes`，受保留和消费者容量限制。`after` 必须保留先前读取返回的完整精确身份，不能从传感器序列号重建，不能跨 EOS 实例、生产者代次或运行复用。绑定 `selection` 选择自动调度行为；私有明确读取可在相同资源授权、新鲜度、历史和配额范围内使用三种方法。

成功最新／更新响应包含 `ok: true`、活动 `run_id` 和 `revision`，以及含 `payload`、`cursor`、`type_id`、`source_node` 和 `source_port` 的 `sample`。历史响应将相同形状的有序项放在 `sample.samples`。领域载荷保持原样，并按精确注册模式验证。私有响应使用自有 JSON 副本，不能发送映射、描述符或借用句柄；宿主操作期间持续记账这些副本。

<a id="doc-interfaces-server-eos-pool-origin"></a>

每个样本条目还携带 `origin`。其中的 `run_id`、`robot`、`eos`、`node`、`port`、`pool`、`generation`、`epoch` 和 `sequence` 标识首次保留的发布。代理每次启动都会为 `generation` 分配新的 Foundation ID，因此同一运行内重启且纪元和序号重置时，样本引用仍然不同。在同一个代理内，即使各目标池分配独立游标，别名仍保留此来源。若源时钟域和源时间可用，`source_clock` 和 `source_time_ns` 保留这些值。后续读取使用目标池的 `cursor`。

私有 `newer` 读取为非阻塞轮询，不阻塞串行归属服务／工作进程控制通道；无新发布时返回 `pool_NoNewSample`。代理独立任务 API 支持带绝对截止时间的真正可取消等待。未知资源、外来运行／修订／游标、无效方法／边界、无历史、过期或无效数据、生产者失联、取消及配额耗尽均返回有界错误，不伪造样本。Stop 拒绝读取并唤醒独立等待者。借用准入、到期、隔离及隔离工作进程恢复见[核心池运行时][doc:design.eos.pools]。

`vision_subscribe` 归属票据还标识已准入的 `source_port`，旧值缺失时为 `frame`。IsOS 中继将精确值转交原生工作进程，因此类型化池导出的 `data` 输出可以进入现有 Vision 流。消费者降级本身不使其他已声明视觉来源失效；读取仍需已知活动运行／修订及存活获准来源。停止或被替换的运行拒绝。

池游标字段为字符串 `robot`、`eos`、`revision`、`run_id`、`pool`、`generation` 和非负整数 `epoch`、`sequence`。调用方应保留返回的完整游标。即使仍处于同一运行，代理重启也会更换 `generation`。代理重启后或从缺少 `generation` 的游标升级时，使用 `latest` 获取新游标。

<a id="arm_control_cn"></a><a id="arm_control_cn--eos-演示机械臂激活"></a><a id="doc-interfaces-server-eos-eos-demo-arm-activation"></a>

## EOS 演示机械臂激活

[English][doc:interfaces.server.eos.eos-demo-arm-activation:en] · [EOS 接口][doc:nodes.eos] · [硬件设计][doc:design.eos.hardware]

<a id="arm_control_cn--概览"></a>
**概览：**

EI 通过私有 Unix socket 调用 EOS 所有者的 `POST /v1/activate`。所有者检查当前运行，请求其直接子进程准备技能目标，再通过选定 Dispatcher 提交该目标。配置 Dispatcher 准入令牌的工作进程会在预留命令或加入队列之前，以 `dispatcher_admission_required` 拒绝直接 `activate` 请求。EOS 接口节点把激活传给内置演示技能；技能产生标准绝对关节位置目标，Dispatcher 准入后交给模拟机械臂适配器。浏览器和后端包不能直接调用适配器。

<a id="arm_control_cn--认证"></a>
**认证：**

所有者 socket 仅本地可用，权限为 `0600`。IsOS 控制启动、运行 ID、修订版本及 EI 到 EOS 的连接。EOS 所有者要求与当前运行完全一致的运行 ID 和修订版本。工作进程 socket 同样只在本地使用，权限为 `0600`。Stop 在子进程退出之前关闭准入。

<a id="arm_control_cn--接口"></a>
**接口：**

激活载荷由[按钮节点][doc:nodes.isos.ui.input]定义。演示技能根据当前关节状态计算小幅目标，并在 `command` 输出上发送[标准关节位置命令][doc:types.hardware.jointpositioncommandv02]。起始单部件节点 direct 模式下的 `command` 输入与输出、模拟机械臂的 `command` 输入以及软件包机械臂使用相同的 `joint_position_command@v0.2` 契约。控制载荷包含关节名和绝对位置，不包含 `joint_deltas_rad`。模拟适配器检查六关节顺序与图中位置限值，最大不超过 3.14 rad。采样、命令身份去重与 Stop 准入独立于按钮来源。

起始节点为 `eos.interface.ingress.trigger@v0.2`、`eos.skill.demo.joint_position@v0.2`、`eos.dispatcher.parts.part@v0.2` 与 `eos.hardware.mock.arm@v0.2`。端口、字段和示例由各[节点契约][doc:nodes.eos.dispatcher]定义。本 API 页仅定义 owner 交换；直接标准命令使用 `/v1/command`，按钮只提供演示入口。

<a id="arm_control_cn--路由"></a>
**路由：**

<a id="arm_control_cn--post-v1activate"></a>

### POST /v1/activate

EI 发送 JSON 正文，字段必须恰好为 `schema_version`（`1`）、`core`（`eos`）、`op`（`activate`）、`run_id`、`revision`（64 个小写十六进制字符）、`source_node`（`isos/ui/button/<id>`，ID 为 1–48 个 ASCII 字符）、`event_id` 和 `kind`（`activate`）。EOS 信任 EI 已根据完整图准入该来源，并检查其仍为规范的 IsOS 按钮路径。未知或无效字段会被拒绝。每个事件 ID 在运行期日志中同步保留后才返回 `accepted`；单执行器工作线程随后处理运动。同一次运行中重复的 ID 返回同一接收回执，不再次移动。成功返回 HTTP 200，拒绝返回 422。传输结果不确定时报告 `outcome_unknown`，不得使用新的事件 ID 自动重试。

```json
{
  "schema_version": 1,
  "core": "eos",
  "op": "activate",
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "source_node": "isos/ui/button/trigger",
  "event_id": "click-1",
  "kind": "activate"
}
```

```json
{
  "schema_version": 1,
  "core": "eos",
  "ok": true,
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1",
  "command_id": "arm-click-1",
  "status": "accepted"
}
```

例如，旧运行的请求会被拒绝，且不产生命令：

```json
{
  "schema_version": 1,
  "core": "eos",
  "ok": false,
  "error": "stale_or_missing_run"
}
```

拒绝的请求包含 `ok:false` 和 `error` 代码：`invalid_run_identity`、`stale_or_missing_run`、`invalid_activation`、`worker_unavailable`、`outcome_unknown`、`joint_limit` 或 `event_capacity`。拒绝响应不包含关节数组。工作进程每次运行最多保留 4096 个已保留事件 ID；达到上限后仍接受已知的重复 ID，但拒绝新 ID 且不会运动。工作进程不可用或结果不确定时返回 `503`，未知路由返回 `404`，正文超过 1 MiB 返回 `413`；工作进程把转发消息限制为 4 KiB。v1 路由和节点、数据的 `@v0.2` 标识分别独立演进。

<a id="arm_control_cn--post-v1result"></a>

### POST /v1/result

```json
{
  "schema_version": 1,
  "core": "eos",
  "op": "result",
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1"
}
```

执行完成后的成功结果示例（运行中的初始关节位置全为零）：

```json
{
  "schema_version": 1,
  "core": "eos",
  "ok": true,
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "event_id": "click-1",
  "command_id": "arm-click-1",
  "status": "succeeded",
  "joint_positions_rad": [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
}
```

EI 用恰好包含 `schema_version`（`1`）、`core`（`eos`）、`op`（`result`）、当前 `run_id`、`revision` 和 `event_id` 的正文读取相关结果。成功响应包含相同运行标识、`command_id` 和 `status`，状态为 `accepted`、`running`、`succeeded`、`failed`、`cancelled` 或 `outcome_unknown`；仅成功状态包含 `joint_positions_rad`。未知 ID 返回 `event_not_found`，停止或旧运行返回 `stale_or_missing_run`。EOS 监控采样独立于结果读取，慢读取者只取得最新观测。

工作进程退出后，所有者从运行日志读取 `/v1/result`。仅有保留或运行记录、没有终态记录时返回 `outcome_unknown`。使用同一运行日志重启时，工作进程恢复终态记录及位置，将中断命令标记为不确定，并在存在不确定结果时禁止进一步运动。执行队列受每次运行 4096 个事件的上限约束；重复 ID 不再入队。

<a id="arm_monitor_cn"></a><a id="arm_monitor_cn--eos-模拟机械臂观测"></a><a id="doc-interfaces-server-eos-eos-mock-arm-observation"></a>

## EOS 模拟机械臂观测

[English][doc:interfaces.server.eos.eos-mock-arm-observation:en] · [EOS 接口][doc:nodes.eos] · [机械臂控制](#arm_control_cn)

已应用的 EOS 投影声明零图输入观测源 `eos.hardware.mock.arm_observer@v0.2` 和只读 `eos.hardware.status.pool@v0.2` 节点。状态池通过设置选择观测源的 `observation` 端口，保存最新且经过验证的 `arm_monitor_state@v0.2` 样本。消费者独立于图回传边和命令结果读取状态池。[状态池节点契约][doc:nodes.eos.hardware]定义端口、设置和新鲜度行为。

观测源是 EOS 硬件层中的只读软件节点，没有图输入或执行器绑定；它读取唯一模拟机械臂适配器的周期样本，采样序号独立于激活事件递增。模拟机械臂仍是唯一执行器。

采样频率、设置默认值及观测有效性见[模拟节点][doc:nodes.eos.hardware]。

精确的 `arm_monitor_state@v0.2` 字段及示例见[共享机械臂类型][doc:types.hardware]。

<a id="arm_monitor_cn--私有所有者读取"></a>

### 私有所有者读取

IsOS 在权限为 `0600` 的 EOS 实例所有者 Unix socket 上调用 `POST /v1/status_snapshot`。请求为 `{ "schema_version":1, "core":"eos", "op":"status_snapshot", "run_id":"run_1", "revision":"<64 位小写十六进制>", "node":"eos/hardware/status/arm", "port":"observation" }`。EOS 核对运行、修订、已声明的状态池节点及端口，返回 `{ "schema_version":1, "core":"eos", "ok":true, "run_id":"run_1", "revision":"<revision>", "node":"eos/hardware/status/arm", "port":"observation", "observation":{...} }`。读取不影响执行器；独立的安全采样仍为 100 Hz。样本缺失返回 `status_unavailable`，过期返回 `status_stale`，节点或端口未声明返回 `status_route_unsupported`；运行过期返回 `stale_or_missing_run`。Stop 使读取隔离失效。

<a id="arm_monitor_cn--私有模拟工作进程输出"></a>

### 私有模拟工作进程输出

EOS 所有者通过权限为 `0600` 的工作进程 Unix socket，使用 `{"schema_version":1,"core":"eos","op":"observe_output","run_id":"run_1","revision":"<64 位小写十六进制>","node":"eos/hardware/mock/arm_observer","port":"observation"}` 读取已声明的观测源输出。七个字段均为必填，多余字段不予准入。`node` 必须等于该工作进程绑定的图观测源路径，`port` 必须为 `observation`；此操作没有执行器输入。成功响应为 `{"schema_version":1,"core":"eos","ok":true,"run_id":"run_1","revision":"<revision>","node":"eos/hardware/mock/arm_observer","port":"observation","payload":{...}}`，其中 `payload` 为上文定义的完整 `arm_monitor_state@v0.2` 观测源样本。所有者在存储快照前核对外层和载荷的身份。运行、修订或请求格式过期或无效时返回 `observation_fence_stale`；节点或端口未声明时返回 `observation_route_unsupported`；Stop 时返回 `worker_stopping`；样本不可用时返回 `observation_unavailable`。每种错误响应都含 `schema_version:1`、`core:"eos"`、`ok:false` 和 `error`，不含载荷。此操作只读最新样本，不改变机械臂或命令日志。

<a id="external_http_cn"></a><a id="external_http_cn--eos-回环-http-bridge"></a><a id="doc-interfaces-server-eos-eos-loopback-http-bridge"></a>

## EOS 回环 HTTP bridge

[English][doc:interfaces.server.eos.eos-loopback-http-bridge:en] · [控制准入](eos_cn.md#control_cn) · [视觉][doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]

`aether-server` 是面向客户端控制和设置目录的 Rust 进程。它使用两个回环监听器：`--listen` 提供运行时控制，`--catalog-listen` 提供只读设置路由，`--profile` 选择图快照。目录监听器完成校验和绑定后才报告运行时就绪。仅设置模式只传入 `--profile` 与 `--catalog-listen`，不需要运行时 socket。保存的图仍声明 `bridge` 与 `config` 进程节点；IsOS 在启动时把两者的设置合并为一个 `bridge` 子进程。它绑定回环地址，校验 Host 与 Origin，限制请求体和私有 IPC，并只将已准入的公开操作转发到选定的 `aether-runtime` Unix 套接字。它不直接释放执行器。IsOS 在已应用部署中选择并监督 bridge。

<a id="external_http_cn--控制路由"></a>

## 控制路由

`POST /api/eos/v2/control` 接收有界 JSON，用于已准入的 `primitive_typed`、授权结果查询及只读状态、观察与健康。[控制契约](eos_cn.md#control_cn)通过易读的 JSON 请求、成功和错误示例说明字段、授权、期限、错误与 Dispatcher 预留。浏览器调用方不能提供私有所有者授权，也不能调用原始调度或关闭操作。

<a id="external_http_cn--故障与-stop"></a>

## 故障与 Stop

无效 Host 或 Origin、畸形 JSON、过大载荷、缺少授权、过期修订、运行时不可用及所有者证明失败，都产生有界错误且不泄露私有路径或令牌。IsOS 负责部署 Stop。EOS 在终止其直接运行的选定服务子进程前关闭命令准入并停止已准入执行器。

<a id="foundation-control"></a><a id="doc-interfaces-server-eos-startup-and-local-control-fields"></a>

## 启动和本地控制字段

| 字段 | 类型 | 用途与规则 |
| --- | --- | --- |
| `--profile` | UTF-8 文件路径 | 提供一份有大小上限的统一节点 profile；根字段 `version` 必须为 `"1.0.0"`。 |
| `--journal-dir` | 目录路径 | 保存持久化命令预留和结果；单一进程持有独占锁。重启测试应使用持久存储。 |
| `--socket` | Unix socket 路径 | 本地控制端点；绑定失败则不报告就绪。应通过文件系统权限限制访问。 |
| READY `version` | 字符串 | 标识进程协议版本 `"1.0.0"`。 |
| READY `status` | 字符串 | 仅在 profile、适配器、日志和 socket 全部准入后为 `"ready"`。 |
| READY `socket` | 字符串 | 已绑定的控制 socket 路径。 |
| READY `hardware_nodes` | 无符号整数 | 已注册分发的 EOS 硬件节点数；软件节点保留在 profile 中，但没有适配器。 |
| 请求 `op` | 字符串 | 选择 `discover`、`health`、`time`、`dispatch`、`result`、`stop` 或 `shutdown`。 |
| 请求 `node_path` | 字符串，`health`、`dispatch` 和 `stop` 必填 | 完整的 `cores/.../node/...` 路径。短 ID 和软件节点路径不能控制硬件。 |
| 请求 `command_id` | 字符串，`dispatch` 和 `result` 必填 | 持久化幂等键；重放相同请求可取得此前结果。 |
| 请求 `deadline_monotonic_ns` | 无符号 64 位整数，`dispatch` 必填 | 进程本地的绝对截止时间。先通过 `time` 获取当前值，在到期前提交；重启后重放时仍使用原始值。 |
| 请求 `movement` | 带类型标签的对象，`dispatch` 必填 | `body_velocity`、`relative_pose`、`joint_positions` 或 `end_effector_pose`，字段见[硬件类型接口][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]。节点 profile 必须准许该模式与限值。 |
| 响应 `ok` | 布尔值 | 表示操作是否完成。 |
| 响应 `nodes` | 数组，`discover` 成功时 | 从已准入 profile 派生的硬件节点描述。 |
| 响应 `health` | 对象，`health` 成功时 | 包含 Rust 侧观测故障的实际适配器健康信息。 |
| 响应 `monotonic_ns` | 无符号 64 位整数，`time` 成功时 | 用于计算命令截止时间的进程本地时间，不得与其他进程时钟比较。 |
| 响应 `result` | 对象，`dispatch` 或 `result` 成功时 | 持久化命令 ID、结果状态和可选原因。被拒绝的命令仍是已记录的分发结果。 |
| 响应 `error` | 字符串，失败时 | 人类可读的校验或操作错误，不作为稳定错误码解析。 |

socket 每连接处理一条有界的逐行 JSON 请求并返回一条响应。每条请求上限为 64 KiB。此接口用于本地集成和生命周期测试。`dispatch` 沿用分发器的完整路径、类型化运动、截止时间和持久化日志。重放时语义字段（包括绝对截止时间）必须相同；日志确保重启后不再次下发执行器命令。

<a id="runtime-service-invocation"></a><a id="doc-interfaces-server-eos-runtime-service-invocation"></a>

## 运行时服务调用

| 可执行文件 | 调用 | 职责 |
| --- | --- | --- |
| `aether-profile` | `validate --file <graph>` | 准入前验证图和已注册节点类型。 |
| `aether-server` | `--socket <path> --listen <控制回环地址:端口> --profile <graph> --catalog-listen <目录回环地址:端口>` | 在一个进程的两个回环监听器上提供有界控制、健康、视觉和只读图目录路由。 |

`aether-system::io::control` 提供服务器使用的有界私有客户端。控制请求上限为 64 KiB、响应上限为 16 MiB。连接、发送请求和接收完整响应共用一个两秒单调时钟期限，分片读取不会续期。Unix 监听队列已满时立即失败，失败的交换不会自动重放。`capture` 以 `rgb8_base64` 返回 RGB8，以可选的 `depth_u16_le_base64` 返回深度；`observe` 返回类型化底盘或机械臂数据。bridge 在转发前验证请求大小和身份。Dispatcher 始终是唯一执行器准入与释放路线。

### 跨 owner 来源身份

按实例运行 EOS 时，管理器生成的每个 `eos_to_ei_edges` 项保留 owner 本地 `source` 用于 EOS 图查找，并另带包含 EOS 实例的完整编排来源路径 `source_identity`。EOS 在准入前校验其与所选实例一致，再将其作为二进制和 HTTP EI 数据通道中的 `source_node`。未提供 `source_identity` 的旧单 owner 项保留原有本地身份。EI 只准入精确编排来源与端口，不接受有歧义的本地路径别名。

管理器准备 `ei_to_eos_edges` 和 `eos_to_ei_edges` 时保留每个已准入的跨 owner 来源，包括[包装形式的输入引用][doc:sdk.node.node-declaration-rules]以及声明为 `many` 的输入上的多个来源。每份 EOS 交接只包含该实例的路由。Run 前的图准入仍要求注册端口、基数及受支持的 owner 路由全部匹配。

只读池观测返回 `pool_snapshot_warming_up`、`pool_Stale`、`pool_Empty` 或 `pool_NoNewSample` 时，这是携带当前运行／修订栅栏的可恢复可用性结果，不会永久破坏硬件观测路由。池已停止、栅栏无效、节点禁用和 worker／传输故障仍走失败路径。

## Virtual camera owner service

私有 `POST /v1/camera_control` 使用 schema 1、core `eos`、op `camera_control`、当前运行和修订，以及已准入的 `transfer_path` 和 `source_path`。它沿已绑定的相机观察通路解析经过验证的服务 handoff，并验证该设备 health 回复的 `virtual-camera-control-v1` 功能。`describe` 只返回控制描述；其他字段与 [IsOS 相机控制][doc:interfaces.server.isos.post-apiisosv1visioncontrol] 一致。停止或运行身份不匹配时拒绝，不进入 Dispatcher 或执行器通路。

选定软件服务使用已有严格套接字帧（两个小端 u32 元数据/载荷长度，载荷为空）。请求固定 `version:2.0.0`、`id:eos-camera-control`、已选 `node`、`generation_id`，以及 `op:camera_control` 和控制字段。回复必须匹配 id 和代次、`ok:true` 并包含有效姿态；元数据上限 16384 字节，每次交换截止 500 毫秒。health 功能按设备提供，不能给机器人传感器授予虚拟相机权限。

<a id="camera-frame-subscription"></a><a id="doc-interfaces-server-eos-camera-frame-subscription"></a>

## 相机画面订阅

EOS 所有者只对活动运行、修订和精确的传输到相机路线准入 `vision_subscribe`，并返回该运行的工作进程套接字、独立的 64 位十六进制准入令牌及所选来源端口已准入的编码 `max_payload_bytes`。IsOS 在该套接字上发送 `{op:"vision_subscribe",run_id,revision,node,vision_token}`。原生工作进程对每次新采集推送 `[u32 大端 JSON 头部长度][JSON 头部][u32 大端 JPEG 长度][JPEG 字节]`。头部包含运行、修订、来源路径、输出序列、样本、尺寸和 `encoding:"jpeg"`。头部上限为 4096 字节；工作进程 JPEG 上限遵循获准编码图像上限及无符号 32 位数据包封装。[IsOS 浏览器转发][doc:interfaces.server.isos.vision-bindings-and-websocket-frames]从受栅栏保护的所有者凭据派生相同有限 JPEG 上限；工作进程最多允许四个订阅者，部分写入超过 150 ms 时断开慢速订阅者。Stop 关闭工作进程及订阅；推送画面时控制套接字仍可用。

## 归属方节点调试

EOS 使用[共享归属方调试契约][doc:interfaces.servers.owner-node-debugging]，`core` 为 `eos`。IsOS 将 EOS 五段节点路径转换为四段归属方本地路径。

<!-- doc-navigation:start -->
<details>
<summary>目录：api/server</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EI 服务端接口](ei_cn.md)
  - [IsOS 服务端接口](isos_cn.md)
  - [已验证软件包准入](package-admission_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../../specs/core/eos_cn.md>
[doc:design.eos.hardware]: <../../specs/core/eos/hardware_cn.md>
[doc:design.eos.pools]: <../../specs/core/eos/pools_cn.md>
[doc:design.isos.logger]: <../../specs/core/isos/logs_cn.md>
[doc:interfaces.server.eos.camera-frame-subscription]: <eos_cn.md#doc-interfaces-server-eos-camera-frame-subscription>
[doc:interfaces.server.eos.eos-configuration-projection]: <eos_cn.md#doc-interfaces-server-eos-eos-configuration-projection>
[doc:interfaces.server.eos.eos-configuration-projection:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-configuration-projection>
[doc:interfaces.server.eos.eos-control-admission]: <eos_cn.md#doc-interfaces-server-eos-eos-control-admission>
[doc:interfaces.server.eos.eos-control-admission:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-control-admission>
[doc:interfaces.server.eos.eos-demo-arm-activation:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-grpc-and-owner-ipc:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-grpc-and-owner-ipc>
[doc:interfaces.server.eos.eos-local-jsonl-log-contract:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-local-jsonl-log-contract>
[doc:interfaces.server.eos.eos-loopback-http-bridge]: <eos_cn.md#doc-interfaces-server-eos-eos-loopback-http-bridge>
[doc:interfaces.server.eos.eos-loopback-http-bridge:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-loopback-http-bridge>
[doc:interfaces.server.eos.eos-mock-arm-observation:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:interfaces.server.eos.eos-owner-lifecycle]: <eos_cn.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.eos-owner-lifecycle:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.eos-package-node-contributions]: <eos_cn.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.eos.eos-package-node-contributions:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.eos.eos-reader-identity:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-reader-identity>
[doc:interfaces.server.eos.eos-setup-exchange:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-eos-setup-exchange>
[doc:interfaces.server.eos.owner-package-process-handoff:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-owner-package-process-handoff>
[doc:interfaces.server.eos.package-observer-runtime:en]: <../../../docs/api/server/eos.md#doc-interfaces-server-eos-package-observer-runtime>
[doc:interfaces.server.eos.pool-origin]: <eos_cn.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.server.isos.bound-package-process-handoff:en]: <../../../docs/api/server/isos.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:interfaces.server.isos.owner-session]: <isos_cn.md#doc-interfaces-server-isos-owner-session>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:interfaces.server.isos.vision-bindings-and-websocket-frames]: <isos_cn.md#doc-interfaces-server-isos-vision-bindings-and-websocket-frames>
[doc:interfaces.servers.owner-node-debugging]: <isos_cn.md#doc-interfaces-servers-owner-node-debugging>
[doc:nodes.eos]: <../../specs_cn.md#doc-specs-nodes-eos>
[doc:nodes.eos.dispatcher]: <../../specs/node/eos/dispatcher_cn.md>
[doc:nodes.eos.hardware]: <../../specs/node/eos/hardware_cn.md>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../specs/node/eos/hardware/mock_cn.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]: <../../specs/node/eos/interface/egress_cn.md#doc-nodes-eos-interface-eosinterfaceegresscameraflowv02>
[doc:nodes.isos.ui.input]: <../../specs/node/isos/ui/button_cn.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk_cn.md>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters_cn.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../specs/core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:sdk.eos.native-callbacks-and-worker-interface]: <../../specs/core/eos/node-sdk_cn.md#doc-sdk-eos-native-callbacks-and-worker-interface>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk_cn.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../../specs/core/eos/node-sdk_cn.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.infra]: <../node/infra_cn.md>
[doc:sdk.native]: <../node/native_cn.md>
[doc:sdk.node.node-declaration-rules]: <../node/declaration_cn.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.saved-node-instance]: <../node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.package.generic-process-contribution:en]: <../../../docs/api/package/contributions.md#doc-sdk-package-generic-process-contribution>
[doc:types.hardware]: <../type/hardware_cn.md>
[doc:types.hardware.command-receipt]: <../type/hardware_cn.md#doc-types-hardware-command-receipt>
[doc:types.hardware.jointdeltacommandv02]: <../type/hardware/manipulator_cn.md#doc-types-hardware-jointdeltacommandv02>
[doc:types.hardware.jointpositioncommandv02]: <../type/hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
[doc:versions.retired-dispatcher-docs]: <../../changelog_cn.md#doc-versions-retired-dispatcher-docs>
<!-- doc-links:end -->
