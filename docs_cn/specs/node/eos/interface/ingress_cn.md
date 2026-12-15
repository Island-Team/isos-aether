# 接入

[English][doc:node.eos-interface.ingress:en] | [接收命令并导出 EOS 观测][doc:nodes.eos.interface] | [joint_position](../../../../../crates/eos-builtin-nodes/skill/demo/joint_position.rs), [control_remote](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_remote.rs), [camera routing](../../../../../crates/isos-builtin-nodes/ui/monitor/camera/bindings.rs)

EOS 入口将 EI 激活事件送给演示技能，将 Mission 步骤送给远程 Dispatcher，并将 Workbench 视角请求送给已验证的 MuJoCo 相机控制服务。步骤和回执契约见 [Dispatcher 参考页][doc:node.eos-dispatcher.parts]。

<a id="interface_ingress_cn"></a><a id="interface_ingress_cn--interfaceingress-分组"></a><a id="interfaceingress-分组"></a><a id="interface_ingress_cn--trigger"></a><a id="trigger"></a><a id="interface_ingress_cn--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a><a id="interface_ingress_cn--节点作用"></a><a id="节点作用"></a><a id="interface_ingress_cn--所有者与生命周期"></a><a id="所有者与生命周期"></a><a id="schema设置及时序"></a><a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a><a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

## 端口

每条路线由其目标节点接收。执行器命令和作用域内的 Stop 仍经 Dispatcher 准入。相机控制路线独立于图像帧路线。

**`activation`**，输入，演示技能必须连接 EI 来源，`button_activation@v0.2`\
`eos.skill.demo.joint_position@v0.2` 通过 Unix 套接字接收 EI 激活事件。

**`request`**，输入，远程 Dispatcher 可选连接，`robot_command@v0.2`\
`eos.dispatcher.parts.control_remote@v0.2` 通过带运行与修订围栏的 Unix 数据会话接收类型化命令或 Stop。

**`control`**，输入，MuJoCo 相机控制需要连接 Workbench 来源，`camera_control@v0.1`\
`eos.hardware.camera.control@v0.2` 接收已验证相机服务的会话与视角请求。

**`step`**，输入，远程 Dispatcher 可选连接，`robot_step@v0.1`\
EI Execute 向此端口发布 Mission 步骤。步骤和回执契约见 [Dispatcher 参考][doc:node.eos-dispatcher.parts]。

## 类型

以下 protobuf 文本记法用于展示字段，线上格式由各载荷的 JSON v1 契约定义。

**`activation`**, [`button_activation@v0.2`][doc:types.button-activation].

```textproto
event_id: "click-1"
kind: "activate"
```

**`request`**, [robot_command@v0.2](../../../../../contract/foundation/schemas/node/robot_command.v0.2.schema.json).

```textproto
op: "stop"
event_id: "arm-1"
dispatcher: "eos/dispatcher/parts/control"
```

**`control`**, [camera_control@v0.1](../../../../../contract/foundation/schemas/node/camera_control.v0.1.schema.json).

```textproto
operation: "acquire"
session_id: "view-1"
sequence: 0
```

## 限制与安全

Stop 关闭当前运行的准入，相机控制租约随之清除。

**`activation`**。EOS 校验获准来源；激活本身不授予执行器权限。

**`request`**。Dispatcher 校验运行、修订、来源、目标及部件绑定。命令或 Stop 的结果从 Dispatcher 读取。

**`control`**。EOS 校验来源、运行、修订、相机服务能力、租约及会话顺序。Workbench 的图像输入可保持未接线。

## 链接与验证

按服务端契约核对路由与拒绝行为。 [演示激活][doc:interfaces.server.eos.eos-demo-arm-activation]，[相机控制][doc:interfaces.server.isos.post-apiisosv1visioncontrol]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.eos-dispatcher.parts]: <../dispatcher/parts_cn.md>
[doc:node.eos-interface.ingress:en]: <../../../../../docs/specs/node/eos/interface/ingress.md>
[doc:nodes.eos.interface]: <../interface_cn.md>
[doc:types.button-activation]: <../../../../api/type/descriptors_cn.md#doc-types-button-activation>
<!-- doc-links:end -->
