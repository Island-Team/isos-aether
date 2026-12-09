# EI Bridge 输入

<a id="bridge_input_cn"></a><a id="bridge_input_cn--bridge--input"></a><a id="bridge--input"></a><a id="bridge_input_cn--arm-status"></a><a id="arm-status"></a><a id="bridge_input_cn--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a>

## ei.bridge.input.arm_status@v0.2

接收来自 EOS 的机械臂监控观测。

<a id="目录端口与默认设置"></a>
**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | 可选; `one` |

观测携带运行与修订、来源、序列、时间、六个关节名称与位置或 null，以及状态和原因；精确模式见[机械臂类型][doc:types.hardware.armmonitorstatev02]。只处理显式输入，不轮询 EOS；未连接时不产生观测。

<a id="bridge_input_cn--trigger"></a><a id="trigger"></a><a id="bridge_input_cn--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

## ei.bridge.input.trigger@v0.2

在 EI 所有者边界接收激活事件。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | 必需; `one` |
| 输出 | `activation` | `button_activation@v0.2` | `in_process` / `event` | 可选; `one` |

传入事件标识一次点击，载荷遵循[激活事件契约][doc:types.button-activation]。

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
  - [EI 网关链路](link_cn.md)
  - [EI Bridge 监控](monitor_cn.md)
  - [EI Bridge 输出](output_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge_cn.md>
[doc:project]: <../../../../../README_cn.md>
[doc:types.button-activation]: <../../../../api/type/catalog_cn.md#doc-types-button-activation>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
