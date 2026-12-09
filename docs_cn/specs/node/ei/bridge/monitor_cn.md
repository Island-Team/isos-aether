# EI Bridge 监控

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

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [接收与转发 EI 观测和事件][doc:nodes.ei.bridge]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/ei/bridge</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [转换模型答案并提交机器人命令](command_cn.md)
  - [EI Bridge 输入](input_cn.md)
  - [EI 网关链路](link_cn.md)
  - [EI Bridge 输出](output_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge_cn.md>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
