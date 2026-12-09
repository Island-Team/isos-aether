# 硬件状态节点

<a id="hardware_status_cn"></a><a id="硬件状态池"></a><a id="doc-nodes-eos-hardware-hardware-status-pool"></a><a id="eoshardwarestatuspoolv02"></a>

## `eos.hardware.status.pool@v0.2`

内置状态池读取节点位于 `eos/hardware/status/<id>`，只属于一个 EOS 实例、机器人和当前运行。它没有图输入。其 `observation` 输出为进程内的 `arm_monitor_state@v0.2`，遵循标准观测契约。输出描述直接状态读取返回的值，不要求图边。首个内置读取节点支持模拟机械臂观测。其他硬件观测类型必须有各自精确注册的输出契约；读取节点不会抹去类型、坐标系或设备身份。

| 设置 | 要求 | 含义 |
| --- | --- | --- |
| `source_node` | 必填字符串 | 同一 EOS 实例中产出数据的硬件节点精确路径。 |
| `source_port` | 必填字符串 | 该节点已声明的观测输出端口。 |
| `max_age_ms` | 可选整数，1–5000；默认 50 | 判定快照新鲜的最大年龄。 |

EOS 独立于读取者采样已声明的硬件生产者，按运行、节点、端口和类型保存最新的已验证观测。读取返回带来源身份和新鲜度的不可变快照，或者明确的不可用或过期结果。旧运行、未声明端口和过期值都不能伪装成新鲜值。多个读取者不会触发额外硬件采样、阻塞采样或争夺快照。Start 清除旧运行状态；Stop 封锁已结束运行的发布和读取。

状态池只读，不授予执行器能力。Dispatcher 准入和 Stop 继续使用其权威检查。自定义图仍可通过处理节点传递观测；硬件状态不依赖该路径。当前[机械臂监视 API][doc:interfaces.server.eos.eos-mock-arm-observation]定义读取封装和拒绝行为。

<a id="时序"></a>
**时序：** 按需读取；本节点没有周期采样器或默认输出频率。配置的生产者控制发布频率。`max_age_ms` 独立限制可接受年龄，读取不推进源序列。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [控制与观测模拟机械臂][doc:nodes.eos.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos/hardware</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [Mock 硬件节点](mock_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
