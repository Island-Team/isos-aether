# 相机控制节点

<a id="相机控制源"></a><a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

`isos.ui.control.camera@v0.2` 发布 Monitor 自由相机控制意图。唯一可选输出 `control` 通过 `unix_socket` 传输 `camera_control@v0.1` JSON 事件，使用 IsOS 所有的 `0.1` 版本契约。规范载荷定义获取、绝对位姿和释放事件。节点没有设置。

将 `control` 连接到 `eos.interface.ingress.camera_control@v0.2.control`，再将该载体的 `control` 输出连接到软件包自由相机的可选 `control` 输入。只有该链指向当前显示相机且 EOS 确认虚拟相机能力时，Monitor 才启用控制。演示图包含这两个节点。图像仍通过独立的相机流出口和 Monitor 输入传输。

控制事件最多 25 Hz。Stop、运行替换及失焦释放会话；重新连接后需要再次获取控制。操作见[客户端设计][doc:design.isos.ui.webui]。此源不提供执行器权限。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS UI 节点][doc:node.isos-ui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/isos/ui</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [提交操作员激活事件和文本目标](button_cn.md)
  - [模型监控节点](model_cn.md)
  - [在 IsOS 中监看相机画面与模型结果](monitor_cn.md)
  - [文本输入节点](text_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench_cn.md>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
