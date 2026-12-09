# EI Bridge 输出

<a id="bridge_output_cn"></a><a id="bridge_output_cn--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output_cn--forwarder"></a><a id="forwarder"></a><a id="bridge_output_cn--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a>

## ei.bridge.output.forwarder@v0.2

通过 EI 所有者内置的 Python `ForwarderStage` 转发激活事件。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `activation` | `button_activation@v0.2` | `in_process` / `event` | 必需; `one` |
| 输出 | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | 可选; `one` |

输出使用 `{owner:ei,id:activation-to-eos,version:1}`，直接连接 EOS 入口。所有者在传输前检查选定运行、修订、工作进程存活、路径及 EOS 端点；Stop 关闭激活准入。

<a id="eibridgeoutputmodel_monitorv02"></a>

## ei.bridge.output.model_monitor@v0.2

此显式只读转发节点的必需 `result`、`info` 输入连接同一个 EI infer 节点的同名输出。两者采用 `model_result@v0.2` 进程内事件，并发布同名 Unix socket 事件输出，契约分别为 `ei/model-result-to-isos/1`、`ei/model-info-to-isos/1`。目标为 `isos.ui.model.monitor@v0.2`。每个端口在规范载荷字节上限内保留一个最新值；节点不提交或轮询推理。IsOS 通过运行标识隔离的 owner 操作读取保留值。Stop 关闭该操作和 SDK 发布。参见[监视器契约][doc:nodes.isos.ui.monitor]。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [接收与转发 EI 观测和事件][doc:nodes.ei.bridge]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：specs/node/ei/bridge</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [转换模型答案并提交机器人命令](command_cn.md)
  - [EI Bridge 输入](input_cn.md)
  - [EI 网关链路](link_cn.md)
  - [EI Bridge 监控](monitor_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge_cn.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor_cn.md>
[doc:project]: <../../../../../README_cn.md>
<!-- doc-links:end -->
