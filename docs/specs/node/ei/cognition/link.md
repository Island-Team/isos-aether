# EI gateway link

[中文][doc:node.ei-bridge.link:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] > EI gateway link

**Node declarations** [`gateway`](../../../../../ei/node/cognition/link/gateway.py)

The gateway link lets explicit callers exchange EOS records through EI’s local Bridge interface. The caller supplies the record to carry.

<a id="bridge_link"></a><a id="bridge_link--bridge--link"></a><a id="bridge--link"></a><a id="bridge_link--gateway"></a><a id="gateway"></a><a id="bridge_link--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

## ei.cognition.link.gateway@v0.2

Gateway forwards explicitly supplied EOS resource, health and operation-result records. It does not poll EOS or create another graph route.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `gateway` | `gateway_endpoint@v0.2` | `in_process` / `event` | optional; `one` |
| Input | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `discovery` | `discovery_result@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `resource` | `resource_bundle@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `result` | `operation_result@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `health` | `health_update@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `health_update@v0.2`, `resource_bundle@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

Stop closes input. Direct-call validation belongs to the [SDK][doc:sdk.ei.worker.direct-stage-calls].

## Configuration reference

**`ei.cognition.link.gateway@v0.2`**

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.link:zh]: <../../../../../docs_cn/specs/node/ei/cognition/link_cn.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
