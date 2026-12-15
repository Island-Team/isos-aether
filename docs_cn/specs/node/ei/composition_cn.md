<a id="ei-bridge-节点"></a>

# 接收与转发 EI 观测和事件

[English][doc:nodes.ei.bridge:en] | [系统架构][doc:system.overview] > 接收与转发 EI 观测和事件

Bridge 节点连接 EI 与操作员事件、EOS 观测和只读消费者。输入节点准入数据和事件，输出节点转发已准入的激活或保留模型结果，监控节点提供健康状态和观测。

## 本节节点

**[EI Bridge 输入][doc:node.ei-bridge.input]。** 接纳机械臂观测和操作员激活事件。

**[EI 网关链路][doc:node.ei-bridge.link]。** 传递显式提供的 EOS 资源、健康和结果记录。

**[EI Bridge 监控][doc:node.ei-bridge.monitor]。** 提供只读机械臂观测和健康状态。

**[EI Bridge 输出][doc:node.ei-bridge.output]。** 转发激活事件并传递保留的模型结果。

继续阅读 [转换模型答案并提交机器人命令][doc:nodes.ei.bridge.command]。

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <mission/input_cn.md>
[doc:node.ei-bridge.link]: <cognition/link_cn.md>
[doc:node.ei-bridge.monitor]: <cognition/monitor_cn.md>
[doc:node.ei-bridge.output]: <cognition/output_cn.md>
[doc:nodes.ei.bridge.command]: <mission/command_cn.md>
[doc:nodes.ei.bridge:en]: <../../../../docs/specs/node/ei/composition.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
