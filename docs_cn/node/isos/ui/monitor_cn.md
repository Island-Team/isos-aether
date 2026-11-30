# IsOS 监视与相机控制

<a id="isos-monitor-相机"></a>

## IsOS Monitor 相机

`isos.ui.monitor.camera@v0.2` 是 `isos/ui/monitor/<id>` 路径下由 IsOS 拥有的相机监视节点。必需的 `frame` 输入类型为 `image_frame@v0.2`，经 `eos.interface.egress.camera_flow@v0.2` 连接兼容的 EOS 相机。相机负责来源选择；EOS 接口节点传输画面。Apply 和 Run 拒绝不完整或未声明路线的路径。

[相机节点接口][doc:types.hardware.imageframev02]定义 `image_frame@v0.2` 的模式与示例。

[Monitor 设计][doc:design.isos.ui.webui]说明相机画布与浮动数据面板。对于归属方确认的虚拟自由相机，既有准入绑定也选择有界[相机控制服务][doc:interfaces.server.isos.post-apiisosv1visioncontrol]。固定相机保持只读，该服务不授予执行器权限。

订阅绑定一个活动监控路径、运行 ID、保存修订、传输路径及来源路径。Stop 或任何绑定变化使流失效。[IsOS 服务端契约][doc:interfaces.server.isos]定义文本订阅与二进制 JPEG 画面封套。

<a id="vision"></a><a id="vision--视觉分组接口"></a><a id="视觉分组接口"></a><a id="端口简要模式与默认值"></a>
**端口与默认值：**

| 方向／端口 | 数据类型 | 载体／传递 | 基数 | 时序／默认值 |
| --- | --- | --- | --- | --- |
| 输入 `frame` | `image_frame@v0.2` | `unix_socket` / `stream` | `one`，必需 | 无官方声明速率；跟随所选相机及用户下游速率上限。 |

简要载荷是包含来源身份、采样时间／序列、尺寸、编码与所选帧表示的图像帧信封；[相机模式][doc:types.hardware.imageframev02]定义精确字段和字节约束。没有输出端口或节点设置，默认设置对象为空。协议 `eos/camera-flow-to-isos/1` 的数据类为 `image`。省略输入速率请求不增加上限；存在时，下游较低 `desired_rate_hz.max` 限制传递，不调度采集。[节点源码](../../../../crates/isos-node/ui/monitor/camera.rs)声明端口。

工作台生命周期为内部管理（`isos.ui.node.v1`，适配器 `isos-workbench`）。只读消费者不能授权执行器命令。二进制 JPEG 传输分帧和订阅截止时间归[服务契约][doc:interfaces.server.isos]。

<a id="相机控制源"></a><a id="doc-nodes-isos-ui-monitor-camera-control-source"></a>

## 相机控制源

`isos.ui.control.camera@v0.2` 发布 Monitor 自由相机控制意图。唯一可选输出 `control` 通过 `unix_socket` 传输 `camera_control@v0.1` JSON 事件，使用 IsOS 所有的 `0.1` 版本契约。规范载荷定义获取、绝对位姿和释放事件。节点没有设置。

将 `control` 连接到 `eos.interface.ingress.camera_control@v0.2.control`，再将该载体的 `control` 输出连接到软件包自由相机的可选 `control` 输入。只有该链指向当前显示相机且 EOS 确认虚拟相机能力时，Monitor 才启用控制。演示图包含这两个节点。图像仍通过独立的相机流出口和 Monitor 输入传输。

控制事件最多 25 Hz。Stop、运行替换及失焦释放会话；重新连接后需要再次获取控制。操作见[客户端设计][doc:design.isos.ui.webui]。此源不提供执行器权限。

<a id="isos-模型监视器"></a>

## IsOS 模型监视器

[English][doc:nodes.isos.ui.monitor:en]

`isos.ui.model.monitor@v0.2` 是位于 `isos/ui/model/<id>` 的 IsOS 只读监视节点。两个必需输入 `result` 和 `info` 均通过 Unix socket 事件传递 `model_result@v0.2`。两者必须连接同一个 `ei.bridge.output.model_monitor@v0.2` 转发节点的同名输出；转发节点必须连接同一个 `ei.cognition.model.infer@v0.2` 或 `ei.cognition.model.llama@v0.2` 实例的同名输出。监视器不授予推理请求或执行器权限。

result 包含推理快照和生成文本。info 包含相同的请求与运行标识，以及可用的状态、模型、完成原因、令牌统计、耗时毫秒、错误码和 HTTP 状态，不包含生成文本。缺失指标保持缺失；耗时采用 EI 单调时钟。通过请求 ID、运行 ID 和 revision 关联两部分。

活动运行的投影与读取准入见[IsOS 服务端契约][doc:interfaces.server.isos]。Stop 封锁后续读取与发布。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 内置节点][doc:nodes.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：node/isos/ui</summary>

浏览本目录的文档及下级目录。

- [上级目录](../README_cn.md)
- 同级文档：
  - [IsOS 操作输入](input_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../core/isos/ui/webui_cn.md>
[doc:interfaces.server.isos]: <../../../api/server/isos_cn.md>
[doc:interfaces.server.isos.post-apiisosv1visioncontrol]: <../../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1visioncontrol>
[doc:nodes.isos]: <../README_cn.md>
[doc:nodes.isos.ui.monitor:en]: <../../../../docs/node/isos/ui/monitor.md>
[doc:project]: <../../../../README_cn.md>
[doc:types.hardware.imageframev02]: <../../../api/type/hardware_cn.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
