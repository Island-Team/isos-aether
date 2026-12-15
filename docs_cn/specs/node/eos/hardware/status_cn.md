# 硬件状态

[English][doc:node.eos-hardware.status:en] | [控制与观测模拟机械臂][doc:nodes.eos.hardware] | [pool](../../../../../crates/eos-builtin-nodes/hardware/status/pool.rs)

内置节点 `eos.hardware.status.pool@v0.2` 按需读取同一 EOS 实例及当前运行保留的模拟机械臂观测。

<a id="hardware_status_cn"></a><a id="硬件状态池"></a><a id="doc-nodes-eos-hardware-hardware-status-pool"></a><a id="eoshardwarestatuspoolv02"></a>

## 端口

节点没有图输入。状态读取通过进程内事件契约 `eos/arm-monitor-local/1` 返回结果，无需回连图边或触发采样。

**`observation`**，输出，无需图连接，`arm_monitor_state@v0.2`\
返回最新的已验证不可变快照，保留来源与新鲜度。

## 类型

以下 protobuf 文本记法用于展示字段，线上格式由各载荷的 JSON v1 契约定义。 显式的 `null` 对应 JSON 必填的可空字段。

**`observation`**，EOS 硬件类型。 [机械臂监视状态][doc:types.hardware.armmonitorstatev02]

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

<a id="时序"></a>

## 限制与安全

状态池只读。Start 清除旧运行状态，Stop 封锁已结束运行的发布与读取。

**`observation`**。读取返回当前运行中精确匹配节点、端口和类型的样本，否则明确报告不可用或过期。生产者决定采样频率，多个读者共享快照，读取不推进源序号。

| 设置 | 要求 |
| --- | --- |
| `source_node` | 必填。同一 EOS 实例中的硬件生产者精确路径。 |
| `source_port` | 必填。该生产者声明的观测输出。 |
| `max_age_ms` | 可选整数，1–5000 ms，默认 50 ms。 |

## 链接与验证

核对服务端读取封套及拒绝行为。 [机械臂监视 API][doc:interfaces.server.eos.eos-mock-arm-observation]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:node.eos-hardware.status:en]: <../../../../../docs/specs/node/eos/hardware/status.md>
[doc:nodes.eos.hardware]: <../hardware_cn.md>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
