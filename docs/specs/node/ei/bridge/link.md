# EI gateway link

<a id="bridge_link"></a><a id="bridge_link--bridge--link"></a><a id="bridge--link"></a><a id="bridge_link--gateway"></a><a id="gateway"></a><a id="bridge_link--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

## ei.bridge.link.gateway@v0.2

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

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Receive and forward EI observations and events][doc:nodes.ei.bridge]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/ei/bridge</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Translate model answers and submit robot commands](command.md)
  - [EI bridge inputs](input.md)
  - [EI bridge monitors](monitor.md)
  - [EI bridge outputs](output.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge.md>
[doc:project]: <../../../../../README.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
