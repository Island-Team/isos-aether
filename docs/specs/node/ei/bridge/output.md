# EI bridge outputs

[中文][doc:node.ei-bridge.output:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] > EI bridge outputs

**Node declarations** [`forwarder`](../../../../../ei/node/bridge/output/forwarder.py), [`model_monitor`](../../../../../ei/node/bridge/output/model_monitor.py)

Bridge outputs serve two destinations. The forwarder delivers admitted activations to EOS, and the model monitor output retains model data for the IsOS monitor.

<a id="bridge_output"></a><a id="bridge_output--cognition--intent"></a><a id="bridge--output"></a><a id="bridge_output--forwarder"></a><a id="forwarder"></a><a id="bridge_output--eibridgeoutputforwarderv02"></a><a id="eibridgeoutputforwarderv02"></a>

## ei.bridge.output.forwarder@v0.2

Forwards the activation event through the EI owner’s built-in Python `ForwarderStage`.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `activation` | `button_activation@v0.2` | `in_process` / `event` | required; `one` |
| Output | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | optional; `one` |

Its output uses `{owner:ei,id:activation-to-eos,version:1}` and connects directly to EOS ingress. The owner checks the selected run, revision, worker liveness, path and EOS endpoint before transport. Stop closes activation admission.

<a id="eibridgeoutputmodel_monitorv02"></a>

## ei.bridge.output.model_monitor@v0.2

This explicit read-only carrier accepts required `result` and `info` inputs from the matching ports of one EI infer node. Both use `model_result@v0.2` in-process events and publish matching Unix socket event outputs with contracts `ei/model-result-to-isos/1` and `ei/model-info-to-isos/1`. The destination is `isos.ui.model.monitor@v0.2`. It retains one latest payload per port under the canonical payload byte bound; it neither submits nor polls inference. IsOS reads the retained outputs through the run-fenced owner operation. Stop closes that operation and SDK publications. See the [monitor contract][doc:nodes.isos.ui.monitor].

## Configuration reference

**`ei.bridge.output.forwarder@v0.2`**

<!-- ei-node:ei.bridge.output.forwarder@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.output.forwarder@v0.2:settings:end -->

**`ei.bridge.output.model_monitor@v0.2`**

<!-- ei-node:ei.bridge.output.model_monitor@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.output.model_monitor@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.output:zh]: <../../../../../docs_cn/specs/node/ei/bridge/output_cn.md>
[doc:nodes.ei.bridge]: <../bridge.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
