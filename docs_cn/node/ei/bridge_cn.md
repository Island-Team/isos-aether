# EI Bridge 节点

<a id="bridge_input_cn"></a><a id="bridge_input_cn--bridge--input"></a><a id="bridge--input"></a>

## Bridge / input

<a id="bridge_input_cn--arm-status"></a><a id="arm-status"></a><a id="bridge_input_cn--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a>

### ei.bridge.input.arm_status@v0.2

<a id="目录端口与默认设置"></a>
**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 可选; `one` |

观测携带运行与修订、来源、序列、时间、六个关节名称与位置或 null，以及状态和原因；精确模式见[机械臂类型][doc:types.hardware.armmonitorstatev02]。只处理显式输入，不轮询 EOS；未连接时不产生观测。

接收来自 EOS 的机械臂监控观测。

<a id="bridge_input_cn--trigger"></a><a id="trigger"></a><a id="bridge_input_cn--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

### ei.bridge.input.trigger@v0.2

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | 必需; `one` |
| 输出 | `activation` | `button_activation@v0.2` | `in_process` / `event` | 可选; `one` |

激活简要模式为 `{event_id:string,kind:"activate"}`，无运动参数；精确共享模式见[按钮类型][doc:nodes.isos.ui.input]。

在 EI 所有者边界接收激活事件。

<a id="bridge_link_cn"></a><a id="bridge_link_cn--bridge--link"></a><a id="bridge--link"></a>

## Bridge / link

<a id="bridge_link_cn--gateway"></a><a id="gateway"></a><a id="bridge_link_cn--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

### ei.bridge.link.gateway@v0.2

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `gateway` | `gateway_endpoint@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `discovery` | `discovery_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `resource` | `resource_bundle@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `result` | `operation_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `health` | `health_update@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`health_update@v0.2`, `resource_bundle@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

Gateway 转发显式提供的 EOS 资源、健康与操作结果，不主动轮询 EOS 或创建新图路由。Stop 关闭输入。直接调用契约见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

<a id="bridge_monitor_cn"></a><a id="bridge_monitor_cn--bridge--monitor"></a><a id="bridge--monitor"></a>

## Bridge / monitor

<a id="bridge_monitor_cn--arm-status"></a><a id="bridge_monitor_cn--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a>

### ei.bridge.monitor.arm_status@v0.2

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 可选; `one` |

在 EI 内部转发显式提供的机械臂观测；不轮询 EOS，也不提供 EI→IsOS UI 路由。

<a id="bridge_monitor_cn--health"></a><a id="health"></a><a id="bridge_monitor_cn--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

### ei.bridge.monitor.health@v0.2

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `health` | `health_update@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `status` | `health_status@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`health_update@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

将健康更新转换为只读状态。

<a id="bridge_output_cn"></a><a id="bridge_output_cn--cognition--intent"></a><a id="bridge--output"></a>

## Bridge / output

<a id="bridge_output_cn--forwarder"></a><a id="forwarder"></a><a id="bridge_output_cn--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a>

### ei.bridge.output.forwarder@v0.2

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `activation` | `button_activation@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | 可选; `one` |

通过 EI 所有者内置的 Python `ForwarderStage` 转发激活事件。

输出使用 `{owner:ei,id:activation-to-eos,version:1}`，直接连接 EOS 入口。所有者在传输前检查选定运行、修订、工作进程存活、路径及 EOS 端点；Stop 关闭激活准入。

<a id="eibridgeoutputmodel_monitorv02"></a>

### ei.bridge.output.model_monitor@v0.2

此显式只读转发节点的必需 `result`、`info` 输入连接同一个 EI infer 节点的同名输出。两者采用 `model_result@v0.2` 进程内事件，并发布同名 Unix socket 事件输出，契约分别为 `ei/model-result-to-isos/1`、`ei/model-info-to-isos/1`。目标为 `isos.ui.model.monitor@v0.2`。每个端口在规范载荷字节上限内保留一个最新值；节点不提交或轮询推理。IsOS 通过运行标识隔离的 owner 操作读取保留值。Stop 关闭该操作和 SDK 发布。参见[监视器契约][doc:nodes.isos.ui.monitor]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EI 内置节点][doc:nodes.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EI 内置节点](README_cn.md)
  - [EI Mission 节点](mission_cn.md)
- 下级目录：
  - [bridge/](bridge/)
  - [cognition/](cognition/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei]: <README_cn.md>
[doc:nodes.isos.ui.input]: <../isos/ui/input_cn.md>
[doc:nodes.isos.ui.monitor]: <../isos/ui/monitor_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../api/sdk/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
[doc:types.hardware.armmonitorstatev02]: <../../api/type/hardware_cn.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
