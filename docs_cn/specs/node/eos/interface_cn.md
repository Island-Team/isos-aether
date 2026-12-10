<a id="eos-接口节点"></a>

# 接收命令并导出 EOS 观测

[English][doc:nodes.eos.interface:en] | [系统架构][doc:system.overview] > 接收命令并导出 EOS 观测

EOS 输入节点沿声明的路由接收激活、命令和虚拟相机控制事件。输出节点向选定的消费者提供观测。例如，相机监控器通过 `camera_flow` 接收帧，EI 通过 `image_snapshot` 读取推理所需的图像。

## 本节节点

**[EOS 入口节点][doc:node.eos-interface.ingress]。** 接收激活事件、命令和虚拟相机控制。

**[EOS 出口节点][doc:node.eos-interface.egress]。** 导出相机帧和保留的观测。

<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress_cn.md>
[doc:node.eos-interface.ingress]: <interface/ingress_cn.md>
[doc:nodes.eos.interface:en]: <../../../../docs/specs/node/eos/interface.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
