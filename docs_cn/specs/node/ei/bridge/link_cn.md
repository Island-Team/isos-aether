# EI 网关链路

<a id="bridge_link_cn"></a><a id="bridge_link_cn--bridge--link"></a><a id="bridge--link"></a><a id="bridge_link_cn--gateway"></a><a id="gateway"></a><a id="bridge_link_cn--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

## ei.bridge.link.gateway@v0.2

Gateway 转发显式提供的 EOS 资源、健康与操作结果，不主动轮询 EOS 或创建新图路由。

**端口：**

| 方向 | 端口 | 数据类型 | 载体 / 交付 | 连接约束 |
| --- | --- | --- | --- | --- |
| 输入 | `gateway` | `gateway_endpoint@v0.2` | `in_process` / `event` | 可选; `one` |
| 输入 | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `discovery` | `discovery_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `resource` | `resource_bundle@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `result` | `operation_result@v0.2` | `in_process` / `event` | 可选; `one` |
| 输出 | `health` | `health_update@v0.2` | `in_process` / `event` | 可选; `one` |

简要模式：`health_update@v0.2`, `resource_bundle@v0.2` 当前只要求 JSON object，`json_v1` / `application/json`，上限 65,536 字节。

Stop 关闭输入。直接调用契约见 [SDK][doc:sdk.ei.worker.direct-stage-calls]。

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
  - [EI Bridge 监控](monitor_cn.md)
  - [EI Bridge 输出](output_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge_cn.md>
[doc:project]: <../../../../../README_cn.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
