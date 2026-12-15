<a id="eos-内置硬件"></a>

# 控制与观测模拟机械臂

[English][doc:nodes.eos.hardware:en] | [系统架构][doc:system.overview] > 控制与观测模拟机械臂

EOS 硬件层接收已准入的设备命令并生成类型化观测。对于模拟机械臂，Dispatcher 将绝对关节目标交给机械臂适配器。机械臂独立采样自身状态，机械臂观测节点将测量结果提供给观测链路。[模拟硬件][doc:node.eos-hardware.mock]、[Dispatcher 部件][doc:nodes.eos.dispatcher]

## 节点如何协作

硬件状态读取节点读取所选来源的最新已准入样本。池写入和导出节点可继续将观测交给其他节点及所有者。各读取方共享保留的样本，采集由生产者驱动。直接调用的模拟相机为库调用方提供独立的图像来源。[硬件状态][doc:node.eos-hardware.status]、[EOS 池][doc:nodes.eos.pool]

EOS Speak 经所有者接口将模型回复文本转发给 Workbench。该节点无执行器输入。[对话输出][doc:node.ei-bridge.output]

<!-- doc-links:start -->
[doc:node.ei-bridge.output]: <hardware/speech_cn.md>
[doc:node.eos-hardware.mock]: <hardware/mock_cn.md>
[doc:node.eos-hardware.status]: <hardware/status_cn.md>
[doc:nodes.eos.dispatcher]: <dispatcher/parts_cn.md#doc-nodes-eos-dispatcher>
[doc:nodes.eos.hardware:en]: <../../../../docs/specs/node/eos/hardware.md>
[doc:nodes.eos.pool]: <pool_cn.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
