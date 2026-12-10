<a id="eos-内置硬件"></a>

# 控制与观测模拟机械臂

[English][doc:nodes.eos.hardware:en] | [系统架构][doc:system.overview] > 控制与观测模拟机械臂

模拟机械臂接收绝对关节目标，并通过独立路径采样观测。观测节点读取采样器，状态池在读取者请求时提供已准入的资源。

## 本节节点

**[Mock 硬件节点][doc:node.eos-hardware.mock]。** 提供六关节适配器及其独立观测节点。

**[硬件状态节点][doc:node.eos-hardware.status]。** 读取保留的硬件观测。

<!-- doc-links:start -->
[doc:node.eos-hardware.mock]: <hardware/mock_cn.md>
[doc:node.eos-hardware.status]: <hardware/status_cn.md>
[doc:nodes.eos.hardware:en]: <../../../../docs/specs/node/eos/hardware.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
