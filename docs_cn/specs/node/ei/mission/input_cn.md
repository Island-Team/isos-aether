# EI 观测与激活输入

[English][doc:node.ei-bridge.input:en] | [接收与转发 EI 观测和事件][doc:nodes.ei.bridge] > EI 观测与激活输入

**节点声明** [`arm_status`](../../../../../ei/node/cognition/input/arm_status.py)、[`trigger`](../../../../../ei/node/mission/input/trigger/__init__.py)

EI 通过 Bridge 输入节点接收机械臂观测和操作员激活。各输入节点在其声明的路由上准入对应事件或观测。

<a id="bridge_input_cn"></a><a id="bridge_input_cn--bridge--input"></a><a id="bridge--input"></a><a id="bridge_input_cn--arm-status"></a><a id="arm-status"></a><a id="bridge_input_cn--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a>

## ei.cognition.input.arm_status@v0.2

接收来自 EOS 的机械臂监控观测。

<a id="目录端口与默认设置"></a>
**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 可选; `one` |

观测携带运行与修订、来源、序列、时间、六个关节名称与位置或 null，以及状态和原因；精确模式见[机械臂类型][doc:types.hardware.armmonitorstatev02]。只处理显式输入，不轮询 EOS；未连接时不产生观测。

<a id="bridge_input_cn--trigger"></a><a id="trigger"></a><a id="bridge_input_cn--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

## ei.mission.input.trigger@v0.2

在 EI 所有者边界接收激活事件。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | 必需; `one` |
| 输出 | `activation` | `button_activation@v0.2` | `in_process` / `event` | 可选; `one` |

传入事件标识一次点击，载荷遵循[激活事件契约][doc:types.button-activation]。

## 配置参考

**`ei.cognition.input.arm_status@v0.2`**

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:end -->

**`ei.mission.input.trigger@v0.2`**

<!-- ei-node:ei.mission.input.trigger@v0.2:settings:start -->

| 设置 | 类型 / 单位 | 默认值 | 必需 | 限制 |
| --- | --- | --- | --- | --- |
| `execution` | object | 见链接 | false | [队列、发布及 Stop 限制][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.input.trigger@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.input:en]: <../../../../../docs/specs/node/ei/mission/input.md>
[doc:nodes.ei.bridge]: <../composition_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk_cn.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.button-activation]: <../../../../api/type/descriptors_cn.md#doc-types-button-activation>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
