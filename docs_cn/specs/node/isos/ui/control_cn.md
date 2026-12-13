# 相机控制节点

[English][doc:node.isos-ui.control:en] | [IsOS UI 节点][doc:node.isos-ui] > 相机控制节点

**节点声明** [`camera`](../../../../../crates/isos-builtin-nodes/ui/control/camera.rs)

<a id="相机控制源"></a><a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

工作台 Monitor 通过 `isos.ui.control.camera@v0.2` 发布自由相机控制意图。该节点没有设置。唯一可选的 `control` 输出使用 IsOS 所有的 `0.1` 契约，在 `unix_socket` 上传输 `camera_control@v0.1` JSON 事件。规范模式定义获取、绝对位姿和释放事件。

将 `control` 连接到 `eos.interface.ingress.camera_control@v0.2.control`，再将该载体的 `control` 输出连接到软件包自由相机的可选 `control` 输入。只有该链指向当前显示相机且 EOS 确认虚拟相机能力时，Monitor 才启用控制。演示图包含这两个节点。图像仍通过独立的相机流出口和 Monitor 输入传输。

控制事件最多 25 Hz。Stop、运行替换及失焦释放会话；重新连接后需要再次获取控制。操作见[客户端设计][doc:design.isos.ui.webui]。此源不提供执行器权限。

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.control:en]: <../../../../../docs/specs/node/isos/ui/control.md>
<!-- doc-links:end -->
