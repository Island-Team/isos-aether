# EOS 直连输入

[English][doc:node.eos-interface.ingress:en] | [接收命令并导出 EOS 观测][doc:nodes.eos.interface]

EI 将激活发送给已准入的演示技能，并将类型化意图发送给远程 Dispatcher 的请求端口。Dispatcher 校验执行器命令和作用域内的 Stop。连线不授予执行器权限。参见[演示激活][doc:interfaces.server.eos.eos-demo-arm-activation]。

Workbench 自由相机节点可将可选的 `control` 输出连接到独立的 MuJoCo 相机控制节点。控制节点使用已验证的相机服务，既不发布也不消费图像帧。Workbench 图像端口未连接时，控制路线仍可独立准入。EOS 校验准确的来源、运行、修订、相机服务能力、租约和会话顺序。Stop 关闭准入并清除租约。参见[相机控制 API][doc:interfaces.server.isos.post-apiisosv1visioncontrol]。

<a id="interface_ingress_cn"></a><a id="interface_ingress_cn--interfaceingress-分组"></a><a id="interfaceingress-分组"></a><a id="interface_ingress_cn--trigger"></a><a id="trigger"></a><a id="interface_ingress_cn--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a><a id="interface_ingress_cn--节点作用"></a><a id="节点作用"></a><a id="interface_ingress_cn--所有者与生命周期"></a><a id="所有者与生命周期"></a><a id="schema设置及时序"></a><a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a><a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos_cn.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.eos-interface.ingress:en]: <../../../../../docs/specs/node/eos/interface/ingress.md>
[doc:nodes.eos.interface]: <../interface_cn.md>
<!-- doc-links:end -->
