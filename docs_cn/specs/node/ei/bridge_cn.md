<a id="ei-bridge-节点"></a>

# 接收与转发 EI 观测和事件

Bridge 节点接收操作事件与 EOS 观测，将已准入的激活事件转发到 EOS，并提供只读健康状态或模型结果。选择输入或输出时，先确定数据要跨越哪个归属方边界。

## 本节节点

**[EI Bridge 输入][doc:node.ei-bridge.input]。** 接纳机械臂观测和操作员激活事件。 **[EI 网关链路][doc:node.ei-bridge.link]。** 传递显式提供的 EOS 资源、健康和结果记录。 **[EI Bridge 监控][doc:node.ei-bridge.monitor]。** 提供只读机械臂观测和健康状态。 **[EI Bridge 输出][doc:node.ei-bridge.output]。** 转发激活事件并传递保留的模型结果。

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [EI 认知节点](cognition_cn.md)
  - [按优先级选择待处理任务](mission_cn.md)
- 下级目录：
  - [bridge/](bridge/)
  - [cognition/](cognition/)
  - [mission/](mission/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <bridge/input_cn.md>
[doc:node.ei-bridge.link]: <bridge/link_cn.md>
[doc:node.ei-bridge.monitor]: <bridge/monitor_cn.md>
[doc:node.ei-bridge.output]: <bridge/output_cn.md>
<!-- doc-links:end -->
