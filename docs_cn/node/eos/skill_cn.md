# EOS 演示技能

<a id="skill_demo_cn"></a><a id="skill_demo_cn--skilldemo-分组"></a><a id="skilldemo-分组"></a>

## skill/demo 分组

<a id="skill_demo_cn--joint-position"></a><a id="joint-position"></a><a id="skill_demo_cn--eosskilldemojointpositionv02"></a><a id="eosskilldemojoint_positionv02"></a>

### eos.skill.demo.joint_position@v0.2

<a id="skill_demo_cn--节点作用-1"></a><a id="节点作用"></a>
**节点作用：** 将激活事件与当前关节状态转换为标准绝对位置目标。

**输入：** `activation`：`button_activation@v0.2`，进程内。

**输出：** `command`：`joint_position_command@v0.2`，进程内。

<a id="skill_demo_cn--所有者与生命周期-1"></a><a id="所有者与生命周期"></a>
**所有者与生命周期：** 按照共享机械臂契约产生 `joint_names` 和绝对 `position_rad`；移动前由 Dispatcher 负责准入。

参见[机械臂控制][doc:interfaces.server.eos.eos-demo-arm-activation]。

[共享机械臂负载字段与验证][doc:types.hardware].

<a id="激活与目标示例"></a>
**激活与目标：** 激活输入遵循[按钮契约][doc:nodes.isos.ui.input]。

宿主从硬件状态源读取当前关节快照，放入技能调用上下文 `context.joint_state`；它不是激活载荷的额外字段或控制端口。演示技能在六关节快照上加上 `[0.05, -0.04, 0.03, -0.02, 0.01, -0.01]` 弧度，输出绝对目标。零位置快照产生[标准命令示例][doc:types.hardware.jointpositioncommandv02]。状态缺失或无效时，在 Dispatcher 准入前拒绝准备。

<a id="设置及时序"></a>
**设置及时序：** 本节点不声明图设置或周期频率。两个端口均使用 `in_process`；激活属于事件数据，绝对目标属于命令数据。一次已准入激活根据当前快照准备一个目标；不生成周期运动或默认目标。关节名称、当前状态和配置限制来自已准入硬件上下文。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [EOS 内置节点][doc:nodes.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/eos</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [EOS 内置节点](README_cn.md)
  - [EOS Dispatcher 节点](dispatcher_cn.md)
  - [EOS 内置硬件](hardware_cn.md)
  - [EOS 推理节点](inference_cn.md)
  - [EOS 接口节点](interface_cn.md)
  - [EOS 资源节点](pool_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:nodes.eos]: <README_cn.md>
[doc:nodes.isos.ui.input]: <../isos/ui/input_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:types.hardware]: <../../api/type/hardware_cn.md>
[doc:types.hardware.jointpositioncommandv02]: <../../api/type/hardware_cn.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
