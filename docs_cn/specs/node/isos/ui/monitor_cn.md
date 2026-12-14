<a id="isos-监视与相机控制"></a>

# 在 IsOS 中监看相机画面与模型结果

[English][doc:nodes.isos.ui.monitor:en] | [IsOS UI 节点][doc:node.isos-ui] > 在 IsOS 中监看相机画面与模型结果

**节点声明** [`camera`](../../../../../crates/isos-builtin-nodes/ui/monitor/camera.rs)

相机和模型监控节点显示已应用图的输出。选定的虚拟相机通过控制准入后，相机控制源才发布视角变化。

仅需文本时，请使用[文本监控模式][doc:node.isos-ui.text]。

<a id="isos-monitor-相机"></a>

## IsOS Monitor 相机

`isos.ui.monitor.camera@v0.2` 是 `isos/ui/monitor/<id>` 路径下由 IsOS 拥有的相机监视节点。必需的 `frame` 输入类型为 `image_frame@v0.2`，经 `eos.interface.egress.standard_vision_flow@v0.2` 连接兼容的 EOS 相机或类型化 Vision 池导出。相机负责来源选择；EOS 接口节点传输画面。Apply 和 Run 拒绝不完整或未声明路线的路径。

<a id="vision"></a><a id="vision--视觉分组接口"></a><a id="视觉分组接口"></a><a id="端口简要模式与默认值"></a>
**端口与默认值：**

| 方向／端口 | 数据类型 | 载体／传递 | 基数 | 时序／默认值 |
| --- | --- | --- | --- | --- |
| 输入 `frame` | `image_frame@v0.2` | `unix_socket` / `stream` | `one`，必需 | 无官方声明速率；跟随所选相机及用户下游速率上限。 |

简要载荷是包含来源身份、采样时间／序列、尺寸、编码与所选帧表示的图像帧信封；[相机模式][doc:types.hardware.imageframev02]定义精确字段和字节约束。没有输出端口或节点设置，默认设置对象为空。协议 `eos/camera-flow-to-isos/1` 的数据类为 `image`。省略输入速率请求不增加上限；存在时，下游较低 `desired_rate_hz.max` 限制传递，不调度采集。[节点源码](../../../../../crates/isos-builtin-nodes/ui/monitor/camera.rs)声明端口。

相机节点接口定义 `image_frame@v0.2` 的模式与示例。

[Monitor 设计][doc:design.isos.ui.webui]说明相机画布与浮动数据面板。对于归属方确认的虚拟自由相机，既有准入绑定也选择有界[相机控制服务][doc:interfaces.server.isos.post-apiisosv1visioncontrol]。固定相机保持只读，该服务不授予执行器权限。

工作台生命周期为内部管理（`isos.ui.node.v1`，适配器 `isos-workbench`）。只读消费者不能授权执行器命令。二进制 JPEG 传输分帧和订阅截止时间归[服务契约][doc:interfaces.server.isos]。

订阅绑定一个活动监控路径、运行 ID、保存修订、传输路径及来源路径。Stop 或任何绑定变化使流失效。IsOS 服务端契约定义文本订阅与二进制 JPEG 画面封套。

## 本节节点

- [相机控制节点][doc:node.isos-ui.control]
- [模型监控节点][doc:node.isos-ui.model]

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/workbench_cn.md>
[doc:interfaces.server.isos]: <../../../../api/server/isos_cn.md>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:node.isos-ui]: <../ui_cn.md>
[doc:node.isos-ui.control]: <control_cn.md>
[doc:node.isos-ui.model]: <model_cn.md>
[doc:node.isos-ui.text]: <text_cn.md>
[doc:nodes.isos.ui.monitor:en]: <../../../../../docs/specs/node/isos/ui/monitor.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
