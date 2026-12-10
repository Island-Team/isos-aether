# EI Bridge 监控

Bridge 监控节点提供对机械臂观测和健康状态的只读访问。

<a id="bridge_monitor_cn"></a><a id="bridge_monitor_cn--bridge--monitor"></a><a id="bridge--monitor"></a><a id="bridge_monitor_cn--arm-status"></a><a id="bridge_monitor_cn--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a>

## ei.bridge.monitor.arm_status@v0.2

在 EI 内部转发显式提供的机械臂观测；不轮询 EOS，也不提供 EI→IsOS UI 路由。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 可选; `one` |

<a id="bridge_monitor_cn--health"></a><a id="health"></a><a id="bridge_monitor_cn--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

## ei.bridge.monitor.health@v0.2

将健康更新转换为只读状态。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `health` | `health_update@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `status` | `health_status@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`health_update@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。



<!-- doc-links:start -->

<!-- doc-links:end -->
