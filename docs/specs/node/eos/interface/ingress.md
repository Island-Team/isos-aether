# Direct EOS inputs

[中文][doc:node.eos-interface.ingress:zh] | [Receive commands and export EOS observations][doc:nodes.eos.interface]

EI sends activations directly to the admitted demo skill and typed intents to the remote Dispatcher request port. Dispatcher validates actuator commands and scoped Stop. The connection does not grant actuator authority. See [demo activation][doc:interfaces.server.eos.eos-demo-arm-activation].

The Workbench free-camera node can connect its optional `control` output to the dedicated MuJoCo Camera Control node. The controller uses the verified camera service and does not publish or consume frames. Its route can be admitted with the Workbench frame input unwired. The EOS owner validates the source, run, revision, camera service capability, lease and session ordering. Stop closes admission and clears leases. See the [camera control API][doc:interfaces.server.isos.post-apiisosv1visioncontrol].

<a id="interface_ingress"></a><a id="interface_ingress--interfaceingress-group"></a><a id="interfaceingress-group"></a><a id="interface_ingress--trigger"></a><a id="trigger"></a><a id="interface_ingress--eosinterfaceingresstriggerv02"></a><a id="eosinterfaceingresstriggerv02"></a><a id="interface_ingress--node-behavior"></a><a id="node-behavior"></a><a id="interface_ingress--owner-and-lifecycle"></a><a id="owner-and-lifecycle"></a><a id="schema-settings-and-timing"></a><a id="command"></a><a id="eosinterfaceingresscommandv02"></a><a id="doc-nodes-eos-interface-eosinterfaceingresscommandv02"></a><a id="camera_control"></a><a id="eosinterfaceingresscamera_controlv02"></a>

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.eos-interface.ingress:zh]: <../../../../../docs_cn/specs/node/eos/interface/ingress_cn.md>
[doc:nodes.eos.interface]: <../interface.md>
<!-- doc-links:end -->
