<a id="eos-演示技能"></a>

# 根据模拟机械臂激活事件生成关节目标

一次激活为模拟机械臂准备一个目标。演示技能读取六个关节的当前快照，加上固定偏移量，将所得的绝对关节位置提交给 Dispatcher 准入。

## 本节节点

**[演示技能节点][doc:node.eos-skill.demo]。** 将一次已准入的激活和当前关节状态转换为一个目标。



<!-- doc-links:start -->
[doc:node.eos-skill.demo]: <skill/demo_cn.md>
<!-- doc-links:end -->
