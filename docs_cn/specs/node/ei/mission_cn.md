# EI Mission

<a id="ei-mission-节点"></a>

[English][doc:nodes.ei.mission:en] | [系统架构][doc:system.overview] > EI Mission

Mission 持续追求部署中实时 `config/mission.md` 的目标。文件为空时，模型根据当前上下文选择有用的任务。启用 Mission 的图在 Memory 就绪并收到首个新鲜 EOS 观测后即可行动。操作员可通过 Workbench Chat 为后续轮次提供指令。

| 层级 | 职责 |
| --- | --- |
| Mission | 由 Memory 维护、持续追求的 Markdown 目标。 |
| Plan | 有序任务集合，首个任务为当前任务。 |
| Step | 一批完整动作，分别面向同一选定 Dispatcher 上不同的硬件目标。 |
| Action | 由已应用机器人配置档中的可调用函数生成的一条带类型命令。 |

[Environment][doc:nodes.ei.cognition.context] 从 Memory、EOS 池观测和已应用的硬件参考构建模型请求。[Mission][doc:node.ei-mission.decision] 运行模型的 Python 单元，发布拟议编辑、输出和错误。[Plan][doc:node.ei-mission.queue] 应用编辑并发布下一步骤。[Execute][doc:nodes.ei.bridge.command] 依据已应用配置档及当前观测验证步骤，然后提交给 [EOS Dispatcher][doc:nodes.eos.dispatcher]。

主平面节点发布当前记录。[System Transfer Pin][doc:node.ei-system.transfer] 将记录转发给 [Memory][doc:node.ei-mission.memory]，由后者构建历史并向后续轮次提供上下文。Plan 与 Execute 通过步骤结果协调唯一的当前步骤。模型可在下一轮根据编辑拒绝、Python 错误或执行结果调整行为。

<!-- doc-links:start -->
[doc:node.ei-mission.decision]: <mission/decision_cn.md>
[doc:node.ei-mission.memory]: <mission/memory_cn.md>
[doc:node.ei-mission.queue]: <mission/queue_cn.md>
[doc:node.ei-system.transfer]: <system/transfer_cn.md>
[doc:nodes.ei.bridge.command]: <mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <cognition/context_cn.md>
[doc:nodes.ei.mission:en]: <../../../../docs/specs/node/ei/mission.md>
[doc:nodes.eos.dispatcher]: <../eos/dispatcher/parts_cn.md#doc-nodes-eos-dispatcher>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
