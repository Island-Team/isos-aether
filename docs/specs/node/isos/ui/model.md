# Model monitor node

[中文][doc:node.isos-ui.model:zh] | [IsOS UI nodes][doc:node.isos-ui] > Model monitor node

**Node declarations** [`monitor`](../../../../../crates/isos-builtin-nodes/ui/model/monitor.rs)

<a id="isos-model-monitor"></a>

The read-only node `isos.ui.model.monitor@v0.2` displays retained model output at `isos/ui/model/<id>`. Its required `result` and `info` inputs carry `model_result@v0.2` as Unix socket events. Connect both inputs to matching outputs of the same `ei.system.transfer.model_monitor@v0.2` transfer. That transfer receives the corresponding outputs from one `ei.cognition.model.infer@v0.2` or `ei.cognition.model.llama@v0.2` instance. The monitor grants only read access.

The node has no settings. It updates on events and declares no periodic sampling rate.

In `demo-mujoco`, the llama node sends `info` directly to the transfer and `result` through [Speak][doc:node.ei-bridge.output]. Speak forwards the complete result unchanged and publishes the chat text separately. A graph without chat can connect both model outputs directly to the transfer.

The result contains the inference snapshot and generated text. Info contains the same request/run identity and available status, model, finish reason, token usage, elapsed milliseconds, error code and HTTP status, without generated text. Missing metrics remain absent; elapsed time uses EI's monotonic clock. Correlate the two inputs by request ID, run ID and revision.

The node declares no settings. The registered `model_result@v0.2` payload bounds apply independently to both inputs.

The [IsOS server contract][doc:interfaces.server.isos] owns the active-run projection and read admission. Stop fences subsequent reads and publications.

<!-- doc-links:start -->
[doc:interfaces.server.isos]: <../../../../api/server/isos.md>
[doc:node.ei-bridge.output]: <../../ei/cognition/output.md>
[doc:node.isos-ui]: <../ui.md>
[doc:node.isos-ui.model:zh]: <../../../../../docs_cn/specs/node/isos/ui/model_cn.md>
<!-- doc-links:end -->
