# 演示

[English][doc:node.eos-skill.demo:en] | [系统架构][doc:system.overview] | [`joint_position`](../../../../../crates/eos-builtin-nodes/skill/demo/joint_position.rs)

内置原生节点 `eos.skill.demo.joint_position@v0.2` 为捆绑的模拟机械臂根据每次已准入的激活事件生成六关节位置目标。

## 端口

<a id="doc-nodes-eos-skill"></a><a id="eos-演示技能"></a><a id="skill_demo_cn"></a><a id="skill_demo_cn--skilldemo-分组"></a><a id="skilldemo-分组"></a><a id="skill_demo_cn--joint-position"></a><a id="joint-position"></a><a id="skill_demo_cn--eosskilldemojointpositionv02"></a><a id="eosskilldemojoint_positionv02"></a><a id="skill_demo_cn--节点作用-1"></a><a id="节点作用"></a><a id="设置及时序"></a><a id="激活与目标示例"></a><a id="skill_demo_cn--所有者与生命周期-1"></a><a id="所有者与生命周期"></a>

激活事件通过声明的 EI `unix_socket` 路由抵达。EOS 宿主在 `context.joint_state` 中提供当前硬件快照，技能为该次激活发出一个 `in_process` 命令事件。

**`activation`**，输入，必需连接，`button_activation@v0.2`\
接收已准入的 EI 触发事件。

**`command`**，输出，必需连接，`joint_position_command@v0.2`\
向 Dispatcher 发送绝对关节位置目标以进行准入。

## 类型

所链接的契约定义 JSON v1 编码。示例使用 protobuf 文本记法展示取值。

**`activation`**，`button_activation@v0.2`，共享[激活事件契约][doc:types.button-activation]

```textproto
event_id: "event-001"
kind: "activate"
```

**`command`**，`joint_position_command@v0.2`，共享[关节位置契约][doc:types.hardware.jointpositioncommandv02]

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

## 限制与安全

EOS 准入激活事件，Dispatcher 准入运动命令。确认部署 Stop 后，命令准入已关闭，模拟工作进程已退出并回收。

**`activation`**。载荷必须包含 `kind: "activate"` 和有效事件 ID。硬件状态缺失或无效时拒绝准备命令。所有者路由检查过期标识和重复事件 ID。

**`command`**。目标在六关节快照上加 `[0.05, -0.04, 0.03, -0.02, 0.01, -0.01]` rad。示例使用零位置快照。移动前，Dispatcher 和选定适配器检查关节顺序、健康状态和位置限制。

技能没有设置或周期频率，使用原生 ABI `isos_node_v1`。

## 链接与验证

在节点声明中核对偏移，并通过 [EOS 演示激活][doc:interfaces.server.eos.eos-demo-arm-activation]核对路由准入和结果处理。

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:node.eos-skill.demo:en]: <../../../../../docs/specs/node/eos/skill/demo.md>
[doc:system.overview]: <../../../../architecture_cn.md>
[doc:types.button-activation]: <../../../../api/type/descriptors_cn.md#doc-types-button-activation>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator_cn.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
