# EI 网关链路

EI 网关链路通过 Bridge 本地接口传递显式提供的 EOS 记录。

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



<!-- doc-links:start -->
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker_cn.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
