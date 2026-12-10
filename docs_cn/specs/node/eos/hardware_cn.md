<a id="eos-内置硬件"></a>

# 控制与观测模拟机械臂

模拟机械臂接收关节绝对位置目标，并独立采样、发布观测。observer 节点可独立读取同一采样器，状态池节点可按需公开已准入的资源。

## 本节节点

**[Mock 硬件节点][doc:node.eos-hardware.mock]。** 提供六关节适配器及其独立观测节点。 **[硬件状态节点][doc:node.eos-hardware.status]。** 读取保留的硬件观测。



<!-- doc-links:start -->
[doc:node.eos-hardware.mock]: <hardware/mock_cn.md>
[doc:node.eos-hardware.status]: <hardware/status_cn.md>
<!-- doc-links:end -->
