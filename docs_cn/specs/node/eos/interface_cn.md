<a id="eos-接口节点"></a>

# 接收命令并导出 EOS 观测

入口节点沿已声明的路由将激活、命令或虚拟相机控制事件引入 EOS。出口节点向选定的消费者交付相机帧和只读快照。例如，监控界面经 `camera_flow` 接收画面，EI 则经 `image_snapshot` 读取推理用图像。

## 本节节点

**[EOS 入口节点][doc:node.eos-interface.ingress]。** 接收激活事件、命令和虚拟相机控制。 **[EOS 出口节点][doc:node.eos-interface.egress]。** 导出相机帧和保留的观测。



<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress_cn.md>
[doc:node.eos-interface.ingress]: <interface/ingress_cn.md>
<!-- doc-links:end -->
