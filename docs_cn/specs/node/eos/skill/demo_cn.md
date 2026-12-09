# 演示技能节点

<a id="skill_demo_cn"></a><a id="skill_demo_cn--skilldemo-分组"></a><a id="skilldemo-分组"></a><a id="skill_demo_cn--joint-position"></a><a id="joint-position"></a><a id="skill_demo_cn--eosskilldemojointpositionv02"></a><a id="eosskilldemojoint_positionv02"></a>

## eos.skill.demo.joint_position@v0.2

<a id="skill_demo_cn--节点作用-1"></a><a id="节点作用"></a>
**节点作用：** 将激活事件与当前关节状态转换为标准绝对位置目标。

**输入：** `activation`：`button_activation@v0.2`，进程内。

**输出：** `command`：`joint_position_command@v0.2`，进程内。

<a id="设置及时序"></a>
**设置及时序：** 本节点不声明图设置或周期频率。两个端口均使用 `in_process`；激活属于事件数据，绝对目标属于命令数据。一次已准入激活根据当前快照准备一个目标；不生成周期运动或默认目标。关节名称、当前状态和配置限制来自已准入硬件上下文。

<a id="激活与目标示例"></a>
**激活与目标：** 激活输入遵循[激活事件契约][doc:types.button-activation]。

宿主从硬件状态源读取当前关节快照，放入技能调用上下文 `context.joint_state`；它不是激活载荷的额外字段或控制端口。演示技能在六关节快照上加上 `[0.05, -0.04, 0.03, -0.02, 0.01, -0.01]` 弧度，输出绝对目标。零位置快照产生[标准命令示例][doc:types.hardware.jointpositioncommandv02]。状态缺失或无效时，在 Dispatcher 准入前拒绝准备。

<a id="skill_demo_cn--所有者与生命周期-1"></a><a id="所有者与生命周期"></a>
**所有者与生命周期：** 按照共享机械臂契约产生 `joint_names` 和绝对 `position_rad`；移动前由 Dispatcher 负责准入。

[机械臂控制接口][doc:interfaces.server.eos.eos-demo-arm-activation]说明 EOS 如何接纳激活事件；[机械臂类型][doc:types.hardware]定义命令字段和校验规则。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [根据模拟机械臂激活事件生成关节目标][doc:nodes.eos.skill]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/eos/skill</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:nodes.eos.skill]: <../skill_cn.md>
[doc:project]: <../../../../../README_cn.md>
[doc:types.button-activation]: <../../../../api/type/catalog_cn.md#doc-types-button-activation>
[doc:types.hardware]: <../../../../api/type/hardware_cn.md>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
