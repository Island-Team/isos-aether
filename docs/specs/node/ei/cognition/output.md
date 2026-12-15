# EI speech and model transfer

[中文][doc:node.ei-bridge.output:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] > EI speech and model transfer

**Node declarations** [`model_monitor`](../../../../../ei/node/system/transfer/model_monitor.py), [`speak`](../../../../../ei/node/cognition/output/speak.py)

Speak publishes model replies to IsOS. The System transfer retains model results for the IsOS monitor.

<a id="bridge_output"></a><a id="bridge_output--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output--forwarder"></a><a id="forwarder"></a><a id="bridge_output--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a><a id="eibridgeoutputmodel_monitorv02"></a>

## ei.system.transfer.model_monitor@v0.2

This read-only carrier requires `result` and `info` from one model. The MuJoCo demo wires both outputs directly from the model. Both use `model_result@v0.2` in-process events and publish matching Unix socket event outputs with contracts `ei/model-result-to-isos/1` and `ei/model-info-to-isos/1`. The destination is `isos.ui.model.monitor@v0.2`. It retains one latest payload per port under the canonical payload byte bound; it neither submits nor polls inference. IsOS reads the retained outputs through the run-fenced owner operation. Stop closes that operation and SDK publications. See the [monitor contract][doc:nodes.isos.ui.monitor].

## ei.cognition.output.speak@v0.2

Speak receives `result` from the model or from [Parse][doc:nodes.ei.bridge.command] in existing graphs. For a completed reply it sends a plain `string@v0.1` on `speak_text` to the [UI listener][doc:node.isos-ui.text]. It extracts `message` from a structured decision and preserves plain replies. Idle observations, failed or incomplete results and repeated retained request IDs produce no speech.

The text monitor reads up to `retained_messages` replies in arrival order without consuming them. Source, request ID, sequence and time belong to the monitor snapshot only. Stop clears retained messages and closes reads and publication.

<!-- ei-node:ei.cognition.output.speak@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `result` | `model_result@v0.2` | event | `in_process` / `event` | one / true |
| Output | `speak_text` | `string@v0.1` | event | `unix_socket` / `event` | many / false |

<!-- ei-node:ei.cognition.output.speak@v0.2:ports:end -->

## Configuration reference

**`ei.system.transfer.model_monitor@v0.2`**

<!-- ei-node:ei.system.transfer.model_monitor@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.system.transfer.model_monitor@v0.2:settings:end -->

**`ei.cognition.output.speak@v0.2`**

<!-- ei-node:ei.cognition.output.speak@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `retained_messages` | integer | `16` | false | 1..32 |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.output.speak@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.output:zh]: <../../../../../docs_cn/specs/node/ei/cognition/output_cn.md>
[doc:node.isos-ui.text]: <../../isos/ui/text.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:nodes.ei.bridge.command]: <../mission/command.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
