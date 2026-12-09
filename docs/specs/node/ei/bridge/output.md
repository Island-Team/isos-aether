# EI bridge outputs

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
  - [EI gateway link](link.md)
  - [EI bridge monitors](monitor.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge.md>
[doc:nodes.isos.ui.monitor]: <../../isos/ui/monitor.md>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
