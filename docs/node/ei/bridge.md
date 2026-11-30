# EI Bridge nodes

<a id="bridge_input"></a><a id="bridge_input--bridge--input"></a><a id="bridge--input"></a>

## Bridge / input

<a id="bridge_input--arm-status"></a><a id="arm-status"></a><a id="bridge_input--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a>

### ei.bridge.input.arm_status@v0.2

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | required; `one` |
| Output | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | optional; `one` |

Observation carries run and revision, source, sequence, time, six joint names and positions or null, state, and reason; see the [manipulator type][doc:types.hardware.armmonitorstatev02] for the exact schema. It processes explicit input, without polling EOS; a disconnected node produces no observation.

Receives the arm monitor observation from EOS.

<a id="bridge_input--trigger"></a><a id="trigger"></a><a id="bridge_input--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

### ei.bridge.input.trigger@v0.2

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | required; `one` |
| Output | `activation` | `button_activation@v0.2` | `in_process` / `event` | optional; `one` |

Activation is `{event_id:string,kind:"activate"}`, without motion arguments; the exact shared schema is defined by the [button type][doc:nodes.isos.ui.input].

Receives the activation event at the EI owner boundary.

<a id="bridge_link"></a><a id="bridge_link--bridge--link"></a><a id="bridge--link"></a>

## Bridge / link

<a id="bridge_link--gateway"></a><a id="gateway"></a><a id="bridge_link--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

### ei.bridge.link.gateway@v0.2

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `gateway` | `gateway_endpoint@v0.2` | `in_process` / `event` | optional; `one` |
| Input | `proposal` | `primitive_proposal@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `discovery` | `discovery_result@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `resource` | `resource_bundle@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `result` | `operation_result@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `health` | `health_update@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `health_update@v0.2`, `resource_bundle@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

Gateway forwards explicitly supplied EOS resource, health and operation-result records. It does not poll EOS or create another graph route. Stop closes input. Direct-call validation belongs to the [SDK][doc:sdk.ei.worker.direct-stage-calls].

<a id="bridge_monitor"></a><a id="bridge_monitor--bridge--monitor"></a><a id="bridge--monitor"></a>

## Bridge / monitor

<a id="bridge_monitor--arm-status"></a><a id="bridge_monitor--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a>

### ei.bridge.monitor.arm_status@v0.2

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | required; `one` |
| Output | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | optional; `one` |

Forwards explicitly supplied arm observations within EI; it neither polls EOS nor provides an EI→IsOS UI route.

<a id="bridge_monitor--health"></a><a id="health"></a><a id="bridge_monitor--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

### ei.bridge.monitor.health@v0.2

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `health` | `health_update@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `status` | `health_status@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `health_update@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

Turns health updates into read-only status.

<a id="bridge_output"></a><a id="bridge_output--cognition--intent"></a><a id="bridge--output"></a>

## Bridge / output

<a id="bridge_output--forwarder"></a><a id="forwarder"></a><a id="bridge_output--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a>

### ei.bridge.output.forwarder@v0.2

**Ports and defaults:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `activation` | `button_activation@v0.2` | `in_process` / `event` | required; `one` |
| Output | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | optional; `one` |

Forwards the activation event through the EI owner’s built-in Python `ForwarderStage`.

Its output uses `{owner:ei,id:activation-to-eos,version:1}` and connects directly to EOS ingress. The owner checks the selected run, revision, worker liveness, path and EOS endpoint before transport. Stop closes activation admission.

<a id="eibridgeoutputmodel_monitorv02"></a>

### ei.bridge.output.model_monitor@v0.2

This explicit read-only carrier accepts required `result` and `info` inputs from the matching ports of one EI infer node. Both use `model_result@v0.2` in-process events and publish matching Unix socket event outputs with contracts `ei/model-result-to-isos/1` and `ei/model-info-to-isos/1`. The destination is `isos.ui.model.monitor@v0.2`. It retains one latest payload per port under the canonical payload byte bound; it neither submits nor polls inference. IsOS reads the retained outputs through the run-fenced owner operation. Stop closes that operation and SDK publications. See the [monitor contract][doc:nodes.isos.ui.monitor].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EI built-in nodes][doc:nodes.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EI built-in nodes](README.md)
  - [EI Mission nodes](mission.md)
- Subfolders:
  - [bridge/](bridge/)
  - [cognition/](cognition/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei]: <README.md>
[doc:nodes.isos.ui.input]: <../isos/ui/input.md>
[doc:nodes.isos.ui.monitor]: <../isos/ui/monitor.md>
[doc:project]: <../../../README.md>
[doc:sdk.ei.worker.direct-stage-calls]: <../../api/sdk/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
[doc:types.hardware.armmonitorstatev02]: <../../api/type/hardware.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
