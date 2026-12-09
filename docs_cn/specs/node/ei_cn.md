# 认知与任务执行

<a id="ei-内置节点"></a><a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI 托管接收观测与目标、准备模型上下文及处理任务的节点。下面的参考页沿用注册声明中的层名 Bridge、Cognition 和 Mission。

- 通过 Bridge 的输入、监视与输出节点[接收激活事件与机械臂状态、监测健康状况或转发结果][doc:nodes.ei.bridge]。
- 通过 Cognition 上下文节点[将观测和目标组装为模型上下文][doc:nodes.ei.cognition.context]。
- [运行模型推理并查看提供方的可用性][doc:nodes.ei.cognition.model]，包括 llama 和兼容 OpenAI 的节点。
- 在 Mission 中[按优先级选择待处理任务并查看规划器的可用性][doc:nodes.ei.mission]。
- 在 Bridge 中[将模型结果转换为命令提案][doc:nodes.ei.bridge.command]。执行器命令由 EOS Dispatcher 准入。

需要从代码直接调用时，请使用 [Cognition 与 Mission 库接口][doc:sdk.ei.library]。更新旧图时，请查阅[节点替换与迁移记录][doc:versions]；已移除的 ID 没有别名。

## 节点层

- [Bridge][doc:nodes.ei.bridge]
- [Cognition][doc:node.ei-cognition]
- [Mission][doc:nodes.ei.mission]

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [内置节点][doc:nodes]

**深入阅读：**

- [接收与转发 EI 观测和事件][doc:nodes.ei.bridge]
- [按优先级选择待处理任务][doc:nodes.ei.mission]
- [EI 认知节点][doc:node.ei-cognition]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [硬件、观测与命令分发](eos_cn.md)
  - [工作台控件与监视器](isos_cn.md)
- 下级目录：
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition]: <ei/cognition_cn.md>
[doc:nodes]: <../node_cn.md>
[doc:nodes.ei.bridge]: <ei/bridge_cn.md>
[doc:nodes.ei.bridge.command]: <ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <ei/cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <ei/cognition/model_cn.md>
[doc:nodes.ei.mission]: <ei/mission_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.library]: <../core/ei/library_cn.md>
[doc:versions]: <../../changelog_cn.md>
<!-- doc-links:end -->
