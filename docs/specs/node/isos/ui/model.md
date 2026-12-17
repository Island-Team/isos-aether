# Model

[中文][doc:node.isos-ui.model:zh] | [IsOS UI nodes][doc:node.isos-ui] | [Monitor implementation](../../../../../crates/isos-builtin-nodes/ui/model/monitor.rs)

<a id="isos-model-monitor"></a>

The read-only Workbench node `isos.ui.model.monitor@v0.2` displays retained EI inference results and metrics at `isos/ui/model/<id>`. Set `view: context` to give that instance a separate window for the request preview. The MuJoCo demo connects **Model status** and **Model request context** to one transfer.

## Ports

Connect both inputs to matching outputs of one [`ei.system.transfer.model_monitor@v0.2`][doc:node.ei-system.transfer] instance. The transfer receives matching `result` and `info` outputs from one EI node through admitted in-process `model_result@v0.2` event routes. Both monitor inputs are events over `unix_socket`, with respective routing protocols `ei/model-result-to-isos/1` and `ei/model-info-to-isos/1`. Workbench reads the retained data for the active run.

On the Graph canvas, enable **Model request context** in **Window controls**. In graphs with only a standard monitor, open the context section inside **Model status**. The section shows whether a run is active and displays the ordered messages captured at the inference node once a request is available. Workbench renders the text as Markdown and marks attached images without loading their bytes. The preview is bounded and marks truncation. It excludes provider credentials and settings. The trace is available when the inference node retains that request for the current run.

**`result`**, input, required connection, `model_result@v0.2`\
Displays the inference snapshot and generated text when available.

**`info`**, input, required connection, `model_result@v0.2`\
Displays status and available metrics without generated text.

## Types

Correlate the values by request ID, run ID and revision. EI measures elapsed milliseconds with its monotonic clock. Missing metrics remain absent. The examples illustrate the fields in protobuf text notation. The shared datatype defines the JSON v1 encoding. [Model inference values][doc:types.cognition]

**`result`**, EI `model_result@v0.2`

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`**, EI `model_result@v0.2`

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
status: "completed"
model: "local-model"
finish_reason: "stop"
elapsed_ms: 42
```

## Limits and safety

Confirmed deployment Stop fences subsequent reads and publications for the ended run. The server owns active-run read admission.

**`result`**. Delivery requires the registered result route. Its independently encoded snapshot must fit the datatype byte bound.

**`info`**. Delivery requires the registered info route and independently uses the same datatype bound.

The node has no settings. Updates are event-driven.

## Links and verification

Compare the implementation's port contracts with the server's active-run projection and read admission. [IsOS server contract][doc:interfaces.server.isos]

In `demo-mujoco`, the llama node connects both outputs directly to the transfer and also connects `speech` to EOS Speak for chat. [Speak][doc:node.ei-bridge.output]

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos.md>
[doc:node.ei-bridge.output]: <../../eos/hardware/speech.md>
[doc:node.ei-system.transfer]: <../../ei/system/transfer.md>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.model:zh]: <../../../../../docs_cn/specs/node/isos/ui/model_cn.md>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
