<a id="eos-接口节点"></a>

# 接收命令并导出 EOS 观测

[English][doc:nodes.eos.interface:en] | [系统架构][doc:system.overview] > 接收命令并导出 EOS 观测

EOS 接口在所有者之间连接已准入的生产者和消费者。每条路由都终止在拥有接收端口的节点。

在入口侧，EI Trigger 将激活事件发给演示技能，EI Execute 将整个步骤发给远程 Dispatcher。技能可生成命令，两条链路的执行器投递均由 Dispatcher 准入。Workbench 相机控制通过独立路由送往选定的仿真相机服务。[入口][doc:node.eos-interface.ingress]

在出口侧，已准入的相机源或视觉导出为 Workbench 提供画面。视觉快照导出也可向 EI Observations 提供图像，状态快照导出则将具名机器人观测发送给 EI Observations 和 Execute。命令与观测链路可以使用同一机器人状态，各自遵循所属的准入检查。[出口][doc:node.eos-interface.egress]、[EOS 池][doc:nodes.eos.pool]

<!-- doc-links:start -->
[doc:node.eos-interface.egress]: <interface/egress_cn.md>
[doc:node.eos-interface.ingress]: <interface/ingress_cn.md>
[doc:nodes.eos.interface:en]: <../../../../docs/specs/node/eos/interface.md>
[doc:nodes.eos.pool]: <pool_cn.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
