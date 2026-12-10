<a id="eos-演示技能"></a>

# 根据模拟机械臂激活事件生成关节目标

[English][doc:nodes.eos.skill:en] | [系统架构][doc:system.overview] > 根据模拟机械臂激活事件生成关节目标

演示技能为每次激活生成一个模拟机械臂目标。它读取当前六关节快照，叠加固定偏移，再将绝对关节目标交给 Dispatcher 准入。

## 本节节点

**[演示技能节点][doc:node.eos-skill.demo]。** 将一次已准入的激活和当前关节状态转换为一个目标。

<!-- doc-links:start -->
[doc:node.eos-skill.demo]: <skill/demo_cn.md>
[doc:nodes.eos.skill:en]: <../../../../docs/specs/node/eos/skill.md>
[doc:system.overview]: <../../../architecture_cn.md>
<!-- doc-links:end -->
