# EI 内置节点

<a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI 的 Cognition 准备上下文并执行推理，Mission 管理任务与计划，Bridge 处理观测、外部交换和确定性命令翻译。IsOS 准入整图，EOS Dispatcher 准入执行器命令。

| 功能 | 参考 |
| --- | --- |
| 激活、观测与输出转发 | [Bridge][doc:nodes.ei.bridge] |
| 语义动作翻译 | [命令][doc:nodes.ei.bridge.command] |
| 部件上下文与编译 | [上下文][doc:nodes.ei.cognition.context] |
| 有界模型推理 | [模型][doc:nodes.ei.cognition.model] |
| 优先级队列与规划声明 | [Mission][doc:nodes.ei.mission] |

**组合与可用性：** 图行为与可用性见[上下文][doc:nodes.ei.cognition.context]、[模型推理][doc:nodes.ei.cognition.model]及 [Mission][doc:nodes.ei.mission]。直接调用能力归 [SDK][doc:sdk.ei.library]。

**迁移：** 已移除节点 ID 不提供别名。替代类型与图迁移记录见[变更记录][doc:versions]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [内置节点][doc:nodes]

**深入阅读：**

- [EI Bridge 节点][doc:nodes.ei.bridge]
- [Bridge 命令转换][doc:nodes.ei.bridge.command]
- [认知 / 上下文][doc:nodes.ei.cognition.context]
- [Cognition 模型][doc:nodes.ei.cognition.model]
- [EI Mission 节点][doc:nodes.ei.mission]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/ei</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EI Bridge 节点](bridge_cn.md)
  - [EI Mission 节点](mission_cn.md)
- 下级目录：
  - [bridge/](bridge/)
  - [cognition/](cognition/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes]: <../README_cn.md>
[doc:nodes.ei.bridge]: <bridge_cn.md>
[doc:nodes.ei.bridge.command]: <bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <cognition/context_cn.md>
[doc:nodes.ei.cognition.model]: <cognition/model_cn.md>
[doc:nodes.ei.mission]: <mission_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.ei.library]: <../../api/sdk/ei/library_cn.md>
[doc:versions]: <../../changelog_cn.md>
<!-- doc-links:end -->
